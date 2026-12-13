use std::f32::consts::TAU;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

use crate::lighting::Bands;

const WINDOW: usize = 2048;
const HOP: usize = WINDOW / 2;
const BAND_EDGES: [f32; 5] = [45.0, 160.0, 520.0, 2000.0, 9500.0];
const SILENCE_DBFS: f32 = -54.0;
const FULL_HEIGHT_DBFS: f32 = -10.0;

pub struct AudioStatus {
    pub name: String,
    pub measured: Option<(Instant, Bands)>,
}

pub fn capture(stop: &AtomicBool, status: &Mutex<AudioStatus>) {
    if let Err(error) = wasapi::initialize_mta().ok() {
        status.lock().unwrap().name = format!("Windows audio unavailable ({error})");
        return;
    }

    while !stop.load(Ordering::Relaxed) {
        if let Err(error) = capture_endpoint(stop, status) {
            *status.lock().unwrap() = AudioStatus {
                name: format!("Waiting for Windows audio ({error})"),
                measured: None,
            };
            for _ in 0..10 {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
    // All WASAPI interfaces from capture_endpoint have been dropped.
    unsafe { wasapi::deinitialize() };
}

fn capture_endpoint(
    stop: &AtomicBool,
    status: &Mutex<AudioStatus>,
) -> Result<(), Box<dyn std::error::Error>> {
    let enumerator = DeviceEnumerator::new()?;
    let device = enumerator.get_default_device(Direction::Render)?;
    let device_id = device.get_id()?;
    let mut client = device.get_iaudioclient()?;
    let mix = client.get_mixformat()?;
    let rate = mix.get_samplespersec();
    let channels = usize::from(mix.get_nchannels());
    let format = WaveFormat::new(32, 32, SampleType::Float, rate as usize, channels, None);
    let stream_mode = StreamMode::PollingShared {
        autoconvert: true,
        buffer_duration_hns: 2_000_000,
    };
    client.initialize_client(&format, Direction::Capture, stream_mode, None)?;
    let capture_client = client.get_audiocaptureclient()?;
    let frame_size = channels * 4;
    let mut bytes = vec![0; client.get_buffer_size()? as usize * frame_size];
    let mut spectrum = Spectrum::new(rate);
    client.start_stream()?;
    *status.lock().unwrap() = AudioStatus {
        name: device.get_friendlyname()?,
        measured: None,
    };

    let mut next_device_check = Instant::now() + Duration::from_secs(1);
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= next_device_check {
            let current = enumerator.get_default_device(Direction::Render)?;
            if current.get_id()? != device_id {
                break;
            }
            next_device_check = Instant::now() + Duration::from_secs(1);
        }

        while capture_client.get_next_packet_size()?.unwrap_or(0) > 0 {
            let (frames, info) = capture_client.read_from_device(&mut bytes)?;
            if info.flags.data_discontinuity {
                spectrum.samples.clear();
            }
            for frame in bytes[..frames as usize * frame_size].chunks_exact(frame_size) {
                let sample = if info.flags.silent {
                    0.0
                } else {
                    frame
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|channel| {
                            let sample = f32::from_le_bytes(*channel);
                            if sample.is_finite() {
                                sample.clamp(-1.0, 1.0)
                            } else {
                                0.0
                            }
                        })
                        .sum::<f32>()
                        / channels as f32
                };
                if let Some(bands) = spectrum.push(sample) {
                    status.lock().unwrap().measured = Some((Instant::now(), bands));
                }
            }
        }
        thread::sleep(Duration::from_millis(9));
    }

    client.stop_stream()?;
    Ok(())
}

struct Spectrum {
    bins: [Complex32; WINDOW],
    fft: Arc<dyn Fft<f32>>,
    scratch: Vec<Complex32>,
    window: [f32; WINDOW],
    samples: Vec<f32>,
    rate: f32,
    power_to_mean_square: f32,
}

impl Spectrum {
    fn new(rate: u32) -> Self {
        let fft = FftPlanner::new().plan_fft_forward(WINDOW);
        let scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
        let window = std::array::from_fn(|index| {
            0.5 - 0.5 * (TAU * index as f32 / (WINDOW - 1) as f32).cos()
        });
        let window_power = window.iter().map(|weight| weight * weight).sum::<f32>();
        // Compensate for the Hann window and the omitted negative frequencies.
        let power_to_mean_square = 2.0 / (WINDOW as f32 * window_power);
        Self {
            bins: [Complex32::default(); WINDOW],
            fft,
            scratch,
            window,
            samples: Vec::with_capacity(WINDOW),
            rate: rate as f32,
            power_to_mean_square,
        }
    }

    fn push(&mut self, sample: f32) -> Option<Bands> {
        self.samples.push(sample);
        if self.samples.len() < WINDOW {
            return None;
        }

        for ((bin, &sample), &coefficient) in
            self.bins.iter_mut().zip(&self.samples).zip(&self.window)
        {
            *bin = Complex32::new(sample * coefficient, 0.0);
        }
        self.fft
            .process_with_scratch(&mut self.bins, &mut self.scratch);
        self.samples.copy_within(HOP.., 0);
        self.samples.truncate(WINDOW - HOP);

        let to_bin =
            |frequency| ((frequency / self.rate * WINDOW as f32) as usize).clamp(1, WINDOW / 2);
        let powers: Bands = std::array::from_fn(|band| {
            let low = to_bin(BAND_EDGES[band]);
            let high = to_bin(BAND_EDGES[band + 1]);
            self.bins[low..high].iter().map(|bin| bin.norm_sqr()).sum()
        });

        let mean_square = powers.iter().sum::<f32>() * self.power_to_mean_square;
        let loudness_dbfs = 10.0 * mean_square.log10();
        if loudness_dbfs <= SILENCE_DBFS {
            return Some([0.0; 4]);
        }

        let height = ((loudness_dbfs - SILENCE_DBFS) / (FULL_HEIGHT_DBFS - SILENCE_DBFS)).min(1.0);
        let peak = powers.iter().copied().fold(0.0, f32::max);
        // Total loudness sets the tallest bar. The spectrum sets each column's share.
        Some(powers.map(|power| height * (power / peak).powf(0.25)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_dark_and_a_tone_raises_only_its_bar() {
        let mut spectrum = Spectrum::new(48_000);
        let silence = (0..WINDOW)
            .filter_map(|_| spectrum.push(0.0))
            .last()
            .unwrap();
        assert_eq!(silence, [0.0; 4]);
        let bands = (0..WINDOW)
            .filter_map(|index| spectrum.push(0.2 * (TAU * 1000.0 * index as f32 / 48_000.0).sin()))
            .last()
            .unwrap();
        assert!(bands[2] > 0.7);
        assert!(bands[0] < 0.10 && bands[1] < 0.10 && bands[3] < 0.10);
    }

    #[test]
    fn the_same_tone_reaches_more_numpad_rows_as_it_gets_louder() {
        use crate::lighting::{NUMPAD, Rgb, compose};

        let lit_rows = |amplitude: f32| {
            let mut spectrum = Spectrum::new(48_000);
            let bands = (0..WINDOW)
                .filter_map(|index| {
                    spectrum.push(amplitude * (TAU * 1000.0 * index as f32 / 48_000.0).sin())
                })
                .last()
                .unwrap();
            let frame = compose(bands, None);
            NUMPAD
                .iter()
                .filter(|row| frame[row[2]] != Rgb::BLACK)
                .count()
        };

        assert_eq!(lit_rows(0.001), 0);
        assert_eq!(lit_rows(0.006), 1);
        assert_eq!(lit_rows(0.045), 3);
        assert_eq!(lit_rows(0.45), 5);
    }
}
