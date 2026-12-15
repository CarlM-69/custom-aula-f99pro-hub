use std::fmt;
use std::thread;
use std::time::{Duration, Instant};

use hidapi::{DeviceInfo, HidApi, HidDevice, HidResult};

#[cfg(any(windows, test))]
use crate::lighting::{Frame, LED_COUNT, Rgb};

const WIRED_REPORT_LEN: usize = 520;
const WIRELESS_REPORT_LEN: usize = 20;
#[cfg(any(windows, test))]
const WIRELESS_MAX_FRAGMENTS: usize = 14;
#[cfg(any(windows, test))]
const WIRELESS_AUDIO_FRAGMENTS: usize = 3;
#[cfg(windows)]
const WIRELESS_FRAGMENT_GAP: Duration = Duration::from_millis(10);
#[cfg(windows)]
const WIRELESS_AUDIO_FRAGMENT_GAP: Duration = Duration::from_millis(15);
#[cfg(windows)]
const WIRELESS_AUDIO_WAKE_GAP: Duration = Duration::from_millis(25);
#[cfg(windows)]
pub const WIRELESS_MAX_FRAME_TIME: Duration =
    WIRELESS_FRAGMENT_GAP.saturating_mul((WIRELESS_MAX_FRAGMENTS - 1) as u32);
const MODEL_F99_PRO: u8 = 0x58;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Connection {
    Wired,
    Receiver,
    ReceiverOnly,
    #[default]
    Absent,
}

impl fmt::Display for Connection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Wired => "AULA F99 Pro on wired USB",
            Self::Receiver => "AULA F99 Pro on 2.4 GHz",
            Self::ReceiverOnly => "2.4 GHz receiver present, waiting for the keyboard",
            Self::Absent => "Waiting for the AULA F99 Pro",
        })
    }
}

pub fn find(api: &HidApi) -> (Connection, Option<HidDevice>) {
    // The receiver answers only when the keyboard is on 2.4 GHz. Check it
    // first, because a charging cable can expose an inactive wired link.
    let mut receiver = Connection::Absent;
    for device in api.device_list().filter(|device| is_receiver(device)) {
        receiver = Connection::ReceiverOnly;
        if let Ok(handle) = device.open_device(api)
            && wireless_identity(&handle)
        {
            return (Connection::Receiver, Some(handle));
        }
    }

    for device in api.device_list().filter(|device| is_wired(device)) {
        if let Ok(handle) = device.open_device(api)
            && wired_identity(&handle)
        {
            return (Connection::Wired, Some(handle));
        }
    }

    (receiver, None)
}

fn signatures(device: &DeviceInfo) -> (u16, u16, u16, u16) {
    (
        device.vendor_id(),
        device.product_id(),
        device.usage_page(),
        device.usage(),
    )
}

fn is_wired(device: &DeviceInfo) -> bool {
    signatures(device) == (0x258A, 0x010C, 0xFF00, 0x0001)
}

fn is_receiver(device: &DeviceInfo) -> bool {
    signatures(device) == (0x3554, 0xFA09, 0xFF02, 0x0002)
}

fn wired_report(command: u8, parameter: u8, len: u16) -> [u8; WIRED_REPORT_LEN] {
    let mut report = [0; WIRED_REPORT_LEN];
    let [len_lo, len_hi] = len.to_le_bytes();
    report[..8].copy_from_slice(&[0x06, command, parameter, 0, 1, 0, len_lo, len_hi]);
    report
}

fn wired_identity(device: &HidDevice) -> bool {
    let mut response = [0; WIRED_REPORT_LEN];
    for _ in 0..2 {
        if device
            .send_feature_report(&wired_report(0x82, 1, 6))
            .is_err()
        {
            break;
        }
        thread::sleep(Duration::from_millis(50));
        response[0] = 0x06;
        if let Ok(size) = device.get_feature_report(&mut response)
            && size >= 14
            && response[..2] == [0x06, 0x82]
            && response[13] == MODEL_F99_PRO
        {
            return true;
        }
    }
    false
}

fn wireless_identity(device: &HidDevice) -> bool {
    let mut request = [0; WIRELESS_REPORT_LEN];
    request[..3].copy_from_slice(&[0x13, 0x05, 1]);
    request[19] = checksum(&request[..19]);
    if device.write(&request).is_err() {
        return false;
    }

    let mut response = [0; WIRELESS_REPORT_LEN];
    let deadline = Instant::now() + Duration::from_millis(400);
    while Instant::now() < deadline {
        match device.read_timeout(&mut response, 40) {
            Ok(WIRELESS_REPORT_LEN) if valid_receiver_identity(&response) => return true,
            Ok(_) => (),
            Err(_) => break,
        }
    }
    false
}

fn valid_receiver_identity(report: &[u8; WIRELESS_REPORT_LEN]) -> bool {
    report[..4] == [0x13, 0x05, 1, 0]
        && (6..=14).contains(&(report[4] & 0x0F))
        && report[10] == MODEL_F99_PRO
        && report[19] == checksum(&report[..19])
}

fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().copied().fold(0_u8, u8::wrapping_add)
}

#[cfg(any(windows, test))]
fn direct_report(frame: &Frame) -> [u8; WIRED_REPORT_LEN] {
    // SinoWealth direct streaming frames use interleaved RGB.
    let mut report = wired_report(0x08, 0, (LED_COUNT * 3) as u16);
    for (pixel, &Rgb(r, g, b)) in report[8..8 + LED_COUNT * 3]
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(frame)
    {
        pixel.copy_from_slice(&[r, g, b]);
    }
    report
}

#[cfg(windows)]
pub fn display(device: &HidDevice, frame: &Frame) -> HidResult<()> {
    device.send_feature_report(&direct_report(frame))
}

#[cfg(any(windows, test))]
fn wireless_probe_frame(colors: [(u8, Rgb); 2]) -> [u8; WIRELESS_REPORT_LEN] {
    let mut report = [0; WIRELESS_REPORT_LEN];
    report[..5].copy_from_slice(&[0x13, 0x88, 1, 0, 0x1A]);
    for (payload, (slot, Rgb(red, green, blue))) in
        report[5..15].as_chunks_mut::<5>().0.iter_mut().zip(colors)
    {
        *payload = [red, green, blue, 1, slot];
    }
    report[19] = checksum(&report[..19]);
    report
}

#[cfg(windows)]
pub fn start_wireless_stream(device: &HidDevice) -> HidResult<()> {
    let mut idle = [0; WIRELESS_REPORT_LEN];
    idle[..5].copy_from_slice(&[0x13, 0x88, 1, 0, 0x23]);
    idle[19] = checksum(&idle[..19]);
    for _ in 0..4 {
        device.write(&idle)?;
        thread::sleep(Duration::from_millis(12));
    }
    Ok(())
}

#[cfg(any(windows, test))]
fn wireless_live_reports(frame: &Frame) -> Vec<[u8; WIRELESS_REPORT_LEN]> {
    wireless_reports(frame, false)
}

#[cfg(any(windows, test))]
fn wireless_reports(frame: &Frame, audio_only: bool) -> Vec<[u8; WIRELESS_REPORT_LEN]> {
    use std::collections::BTreeMap;

    const FRAGMENT_BYTES: usize = 14;
    // RGB plus slot count takes four header bytes per group.
    const MAX_COLORS: usize = (FRAGMENT_BYTES * WIRELESS_MAX_FRAGMENTS - LED_COUNT) / 4;

    let mut groups = BTreeMap::<[u8; 3], Vec<u8>>::new();
    for (slot, &Rgb(r, g, b)) in frame.iter().enumerate() {
        if (r, g, b) != (0, 0, 0)
            && (!audio_only
                || crate::lighting::NUMPAD
                    .iter()
                    .flatten()
                    .any(|&key| key == slot))
        {
            groups.entry([r, g, b]).or_default().push(slot as u8);
        }
    }

    let mut groups: Vec<_> = groups.into_iter().collect();
    // Keep desktop audio bursts short even when several bars have different
    // partially lit tips. Merge close shades while retaining every lit LED.
    let max_colors = if audio_only {
        let led_count: usize = groups.iter().map(|(_, slots)| slots.len()).sum();
        (FRAGMENT_BYTES * WIRELESS_AUDIO_FRAGMENTS - led_count) / 4
    } else {
        MAX_COLORS
    };
    if groups.len() > max_colors {
        groups.sort_by_key(|(rgb, slots)| (std::cmp::Reverse(slots.len()), *rgb));
        let extra = groups.split_off(max_colors);
        for (color, slots) in extra {
            let nearest = groups
                .iter_mut()
                .min_by_key(|(candidate, _)| {
                    color
                        .into_iter()
                        .zip(*candidate)
                        .map(|(a, b)| i32::from(a.abs_diff(b)).pow(2))
                        .sum::<i32>()
                })
                .expect("at least one retained color");
            nearest.1.extend(slots);
        }
    }

    let payload: Vec<u8> = groups
        .into_iter()
        .flat_map(|(rgb, slots)| rgb.into_iter().chain([slots.len() as u8]).chain(slots))
        .collect();

    if payload.is_empty() {
        let mut idle = [0; WIRELESS_REPORT_LEN];
        idle[..5].copy_from_slice(&[0x13, 0x88, 1, 0, 0x23]);
        idle[19] = checksum(&idle[..19]);
        return vec![idle];
    }

    // The OEM stream splits the byte stream every 14 bytes, including inside groups.
    let count = payload.len().div_ceil(FRAGMENT_BYTES) as u8;
    payload
        .chunks(FRAGMENT_BYTES)
        .enumerate()
        .map(|(index, bytes)| {
            let mut report = [0; WIRELESS_REPORT_LEN];
            report[..5].copy_from_slice(&[
                0x13,
                0x88,
                count,
                index as u8,
                0x10 | bytes.len() as u8,
            ]);
            report[5..5 + bytes.len()].copy_from_slice(bytes);
            report[19] = checksum(&report[..19]);
            report
        })
        .collect()
}

#[cfg(windows)]
pub fn wireless_frame_time(frame: &Frame) -> Duration {
    WIRELESS_FRAGMENT_GAP * (wireless_live_reports(frame).len() - 1) as u32
}

#[cfg(windows)]
pub fn display_wireless(device: &HidDevice, frame: &Frame) -> HidResult<()> {
    write_wireless_reports(device, &wireless_live_reports(frame), WIRELESS_FRAGMENT_GAP)
}

#[cfg(any(windows, test))]
#[derive(Default)]
pub(crate) struct WirelessAudioStream {
    previous_fragments: usize,
}

#[cfg(any(windows, test))]
impl WirelessAudioStream {
    fn wake_report(&self, frame: &Frame, fragments: usize) -> Option<[u8; WIRELESS_REPORT_LEN]> {
        if self.previous_fragments > 1 || fragments <= 1 {
            return None;
        }

        // Start with one complete report before switching to a fragmented
        // frame, especially when the previous report was the idle command.
        // One RGB group can hold ten keys in the fourteen-byte payload.
        let numpad = crate::lighting::NUMPAD.iter().rev().flatten().copied();
        let color = numpad.clone().find_map(|slot| {
            let color = frame[slot];
            (color != Rgb::BLACK).then_some(color)
        })?;
        let mut wake = [Rgb::BLACK; LED_COUNT];
        let mut count = 0;
        for slot in numpad {
            if frame[slot] == color && wake[slot] == Rgb::BLACK {
                wake[slot] = color;
                count += 1;
                if count == 10 {
                    break;
                }
            }
        }
        Some(wireless_reports(&wake, true)[0])
    }

    #[cfg(windows)]
    pub fn display(&mut self, device: &HidDevice, frame: &Frame) -> HidResult<()> {
        let reports = wireless_reports(frame, true);
        if let Some(wake) = self.wake_report(frame, reports.len()) {
            device.write(&wake)?;
            thread::sleep(WIRELESS_AUDIO_WAKE_GAP);
        }
        write_wireless_reports(device, &reports, WIRELESS_AUDIO_FRAGMENT_GAP)?;
        self.previous_fragments = reports.len();
        Ok(())
    }
}

#[cfg(windows)]
fn write_wireless_reports(
    device: &HidDevice,
    reports: &[[u8; WIRELESS_REPORT_LEN]],
    fragment_gap: Duration,
) -> HidResult<()> {
    for (index, report) in reports.iter().enumerate() {
        if index != 0 {
            thread::sleep(fragment_gap);
        }
        device.write(report)?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn wireless_probe() -> Result<(), Box<dyn std::error::Error>> {
    let api = HidApi::new()?;
    let receiver = api
        .device_list()
        .filter(|device| is_receiver(device))
        .find_map(|device| {
            let handle = device.open_device(&api).ok()?;
            wireless_identity(&handle).then_some(handle)
        })
        .ok_or("No active F99 Pro on its 2.4 GHz receiver")?;

    let send = |report: &[u8; WIRELESS_REPORT_LEN]| -> Result<(), std::io::Error> {
        let written = receiver.write(report).map_err(std::io::Error::other)?;
        if written != report.len() {
            return Err(std::io::Error::other(format!(
                "HID write returned {written} of {} bytes",
                report.len()
            )));
        }
        Ok(())
    };

    start_wireless_stream(&receiver)?;

    let red = Rgb(255, 0, 0);
    let blue = Rgb(0, 0, 255);
    let f = crate::lighting::F as u8;
    let j = 45;
    let frames = [
        wireless_probe_frame([(f, red), (j, blue)]),
        wireless_probe_frame([(f, blue), (j, red)]),
    ];

    println!("Testing F and J over 2.4 GHz for 12 seconds. The colors swap every two seconds.");
    let start = Instant::now();
    let mut count = 0;
    while start.elapsed() < Duration::from_secs(12) {
        send(&frames[(start.elapsed().as_secs() / 2 % 2) as usize])?;
        count += 1;
        thread::sleep(Duration::from_millis(100));
    }
    println!("Windows accepted {count} live reports. Check F and J for the visible result.");
    Ok(())
}

pub fn detect() -> HidResult<()> {
    let api = HidApi::new()?;
    let (connection, _) = find(&api);
    println!("{connection}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_packet_contains_interleaved_colors_without_a_save_command() {
        let mut frame = [Rgb::BLACK; LED_COUNT];
        frame[0] = Rgb(1, 2, 3);
        frame[125] = Rgb(4, 5, 6);
        let report = direct_report(&frame);
        assert_eq!(report[..11], [6, 8, 0, 0, 1, 0, 0x7A, 1, 1, 2, 3]);
        assert_eq!(report[383..386], [4, 5, 6]);
        assert!(report[386..].iter().all(|&byte| byte == 0));
    }

    #[test]
    fn receiver_identity_checks_model_and_checksum() {
        let mut response = [0; 20];
        response[..11].copy_from_slice(&[0x13, 5, 1, 0, 0x16, 3, 0, 0, 0, 1, 0x58]);
        response[19] = checksum(&response[..19]);
        assert!(valid_receiver_identity(&response));
        response[10] = 0x59;
        response[19] = checksum(&response[..19]);
        assert!(!valid_receiver_identity(&response));
        response[10] = 0x58;
        assert!(!valid_receiver_identity(&response));
    }

    #[test]
    fn wireless_probe_uses_two_independent_colors_and_a_valid_checksum() {
        let report = wireless_probe_frame([(27, Rgb(255, 0, 0)), (45, Rgb(0, 0, 255))]);
        assert_eq!(
            report[..15],
            [0x13, 0x88, 1, 0, 0x1A, 255, 0, 0, 1, 27, 0, 0, 255, 1, 45]
        );
        assert_eq!(report[19], checksum(&report[..19]));
    }

    #[test]
    fn wireless_stream_encodes_every_slot_within_the_fragment_limit() {
        let frame = std::array::from_fn(|index| Rgb(index as u8 * 2 + 1, 0, index as u8));
        let reports = wireless_live_reports(&frame);
        assert!(!reports.is_empty() && reports.len() <= 14);
        let decoded = decode_wireless_colors(&reports);
        assert!(decoded.iter().all(|&color| color != Rgb::BLACK));
    }

    #[test]
    fn wireless_audio_peaks_keep_only_numpad_leds_in_short_reports() {
        use crate::lighting::{self, NUMPAD};

        for levels in [[1.0; 4], [0.99, 0.98, 0.97, 0.96]] {
            let mut frame = lighting::compose(levels, None);
            let expected = frame;
            frame[lighting::Q] = Rgb(255, 0, 0);

            let reports = wireless_reports(&frame, true);
            assert!(reports.len() <= WIRELESS_AUDIO_FRAGMENTS);
            let decoded = decode_wireless_colors(&reports);
            for (slot, color) in decoded.into_iter().enumerate() {
                assert_eq!(
                    color != Rgb::BLACK,
                    NUMPAD.iter().flatten().any(|&key| key == slot)
                );
            }
            if levels == [1.0; 4] {
                assert_eq!(decoded, expected);
            }
        }
    }

    #[test]
    fn wireless_audio_starts_a_peak_from_silence_with_a_complete_report() {
        use crate::lighting;

        let dark = [Rgb::BLACK; LED_COUNT];
        let mut peak = lighting::compose([1.0; 4], None);
        peak[lighting::Q] = Rgb(255, 0, 0);
        let fragments = wireless_reports(&peak, true).len();
        assert!(fragments > 1);

        let mut stream = WirelessAudioStream {
            previous_fragments: wireless_reports(&dark, true).len(),
        };
        let wake = stream.wake_report(&peak, fragments).unwrap();
        let decoded = decode_wireless_colors(&[wake]);
        assert_eq!(decoded[lighting::Q], Rgb::BLACK);
        assert!(decoded.iter().any(|color| *color != Rgb::BLACK));
        for (slot, color) in decoded.into_iter().enumerate() {
            if color != Rgb::BLACK {
                assert!(lighting::NUMPAD.iter().flatten().any(|&key| key == slot));
                assert_eq!(color, peak[slot]);
            }
        }

        assert!(stream.wake_report(&dark, 1).is_none());
        stream.previous_fragments = fragments;
        assert!(stream.wake_report(&peak, fragments).is_none());
    }

    #[test]
    fn wireless_stream_preserves_every_lobby_flash_color() {
        use crate::lighting::Palette;
        use crate::lobby::{LobbyLighting, Timer};
        use std::time::{Duration, Instant};

        let now = Instant::now();
        let lobby = LobbyLighting::Select {
            timer: Timer::new(now, Duration::from_secs(5), Duration::from_secs(30)),
            champion: Some(24),
            finalizing: false,
        };
        let palette = Some((24, Palette::hex(0x711DFF, 0xB530F5)));
        for at in [now, now + Duration::from_millis(350)] {
            let pulse = lobby.render(at, palette);
            let reports = wireless_live_reports(&pulse);
            assert!(reports.len() <= 14);
            assert_eq!(decode_wireless_colors(&reports), pulse);
        }

        let dark = lobby.render(now + Duration::from_millis(800), palette);
        assert_eq!(
            wireless_live_reports(&dark)[0][..5],
            [0x13, 0x88, 1, 0, 0x23]
        );
    }

    fn decode_wireless_colors(reports: &[[u8; WIRELESS_REPORT_LEN]]) -> Frame {
        let mut payload = Vec::new();
        for (index, report) in reports.iter().enumerate() {
            assert_eq!(report[..4], [0x13, 0x88, reports.len() as u8, index as u8]);
            assert_eq!(report[19], checksum(&report[..19]));
            payload.extend_from_slice(&report[5..5 + (report[4] & 0x0F) as usize]);
        }
        let mut frame = [Rgb::BLACK; LED_COUNT];
        let mut rest = payload.as_slice();
        while !rest.is_empty() {
            let count = rest[3] as usize;
            let color = Rgb(rest[0], rest[1], rest[2]);
            for &slot in &rest[4..4 + count] {
                assert_eq!(frame[usize::from(slot)], Rgb::BLACK);
                frame[usize::from(slot)] = color;
            }
            rest = &rest[4 + count..];
        }
        frame
    }

    #[test]
    fn wireless_stream_matches_oem_fragment_lengths_and_colors() {
        let captured = [
            [
                0x13, 0x88, 2, 0, 0x1e, 0x19, 0x19, 0, 6, 0x37, 0x3d, 0x32, 0x3e, 0x33, 0x39, 0,
                0xff, 0, 1, 0x43,
            ],
            [
                0x13, 0x88, 2, 1, 0x11, 0x38, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xe7,
            ],
        ];
        let frame = decode_wireless_colors(&captured);
        let reports = wireless_live_reports(&frame);
        assert_eq!(reports.len(), captured.len());
        for (report, original) in reports.iter().zip(captured) {
            assert_eq!(&report[..5], &original[..5]);
        }
        assert_eq!(decode_wireless_colors(&reports), frame);
    }
}
