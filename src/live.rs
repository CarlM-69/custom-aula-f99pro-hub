use std::hash::{BuildHasher, RandomState};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

use hidapi::HidApi;

use crate::RunOptions;
use crate::audio::{self, AudioStatus};
use crate::keyboard::{self, Connection};
use crate::league::League;
use crate::league_hud::Hud;
use crate::league_lobby::Lobby;
use crate::lighting::{self, Frame, GameLighting, LED_COUNT, Palette, Rgb};
use crate::lobby::LobbyLighting;
use crate::preview::{FRAME_INTERVAL, Preview};
use crate::valorant;
use crate::windows_instance::{LIGHTING_MUTEX, NamedHandle};

// Visual calibration against League's countdown on the 2.4 GHz receiver.
const WIRELESS_BEAT_ADVANCE: Duration = Duration::from_millis(300);

const SEARCHING: &str = "Looking for the AULA F99 Pro";

pub(crate) const MIN_CYCLE_SPEED: u16 = 25;
pub(crate) const DEFAULT_CYCLE_SPEED: u16 = 100;
pub(crate) const MAX_CYCLE_SPEED: u16 = 300;

#[derive(Clone, Copy)]
pub(crate) enum DesktopPalette {
    Fixed(Palette),
    Random(u16),
}

#[derive(Clone, Copy)]
struct ColorCycleClock {
    updated: Instant,
    position: f64,
    speed: u16,
}

impl ColorCycleClock {
    fn new(now: Instant) -> Self {
        Self {
            updated: now,
            position: 0.0,
            speed: DEFAULT_CYCLE_SPEED,
        }
    }

    fn position_at(&self, now: Instant) -> f64 {
        const BASE_FADE_SECONDS: f64 = 4.0;
        self.position
            + now.duration_since(self.updated).as_secs_f64() * f64::from(self.speed)
                / (f64::from(DEFAULT_CYCLE_SPEED) * BASE_FADE_SECONDS)
    }

    fn set_speed(&mut self, now: Instant, speed: u16) {
        let speed = speed.clamp(MIN_CYCLE_SPEED, MAX_CYCLE_SPEED);
        if self.speed != speed {
            self.position = self.position_at(now);
            self.updated = now;
            self.speed = speed;
        }
    }
}

struct AudioColorCycle {
    random: RandomState,
}

impl AudioColorCycle {
    fn palette(&self, position: f64) -> Palette {
        const WHEEL: [Rgb; 6] = [
            Rgb::hex(0xFF285C),
            Rgb::hex(0xFFAB19),
            Rgb::hex(0x75F421),
            Rgb::hex(0x17DCE3),
            Rgb::hex(0x456EFF),
            Rgb::hex(0xCE4DFF),
        ];

        let step = position as u64;
        let fraction = position.fract() as f32;
        let fade = fraction * fraction * (3.0 - 2.0 * fraction);
        let hue_at = |step| {
            let jitter = (self.random.hash_one(step) & 0xFFFF) as f32 / 65536.0;
            // Advance around the wheel with a random offset at each stop.
            ((step % 24) as f32 * 1.75 + jitter).rem_euclid(6.0)
        };
        let from = hue_at(step);
        let hue = from + (hue_at(step + 1) - from).rem_euclid(6.0) * fade;
        let color_at = |hue: f32| {
            let hue = hue.rem_euclid(6.0);
            let index = hue as usize;
            WHEEL[index].mix(WHEEL[(index + 1) % WHEEL.len()], hue.fract())
        };
        Palette(color_at(hue).dim(0.83), color_at(hue + 1.0))
    }
}

#[derive(Clone)]
pub(crate) struct DeviceStatus {
    pub connection: Connection,
    pub detail: String,
}

impl DeviceStatus {
    fn searching() -> Self {
        Self {
            connection: Connection::Absent,
            detail: SEARCHING.into(),
        }
    }

    pub fn connected(&self) -> bool {
        matches!(self.connection, Connection::Receiver | Connection::Wired)
    }
}

#[derive(Clone)]
pub(crate) struct LiveStatus {
    pub device: DeviceStatus,
    pub audio: String,
    pub scene: String,
    pub frame: Frame,
    pub error: Option<String>,
}

struct SharedEngine {
    stop: AtomicBool,
    desktop_colors: Mutex<DesktopColors>,
    audio_colors: AudioColorCycle,
    status: Mutex<LiveStatus>,
}

struct DesktopColors {
    palette: DesktopPalette,
    preview_speed: Option<u16>,
    clock: ColorCycleClock,
}

impl DesktopColors {
    fn new(palette: DesktopPalette, now: Instant) -> Self {
        let mut colors = Self {
            palette,
            preview_speed: None,
            clock: ColorCycleClock::new(now),
        };
        colors.update_speed(now);
        colors
    }

    fn set_palette(&mut self, palette: DesktopPalette, now: Instant) {
        self.palette = palette;
        self.set_preview_speed(None, now);
    }

    fn set_preview_speed(&mut self, speed: Option<u16>, now: Instant) {
        self.preview_speed = speed;
        self.update_speed(now);
    }

    fn effective_palette(&self) -> DesktopPalette {
        self.preview_speed
            .map_or(self.palette, DesktopPalette::Random)
    }

    fn update_speed(&mut self, now: Instant) {
        if let DesktopPalette::Random(speed) = self.effective_palette() {
            self.clock.set_speed(now, speed);
        }
    }
}

impl SharedEngine {
    fn new(palette: DesktopPalette) -> Self {
        Self {
            stop: AtomicBool::new(false),
            desktop_colors: Mutex::new(DesktopColors::new(palette, Instant::now())),
            audio_colors: AudioColorCycle {
                random: RandomState::new(),
            },
            status: Mutex::new(LiveStatus {
                device: DeviceStatus::searching(),
                audio: "Starting desktop audio".into(),
                scene: "Desktop audio".into(),
                frame: [Rgb::BLACK; LED_COUNT],
                error: None,
            }),
        }
    }
}

pub(crate) struct Engine {
    shared: Arc<SharedEngine>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Engine {
    pub fn start(palette: DesktopPalette) -> std::io::Result<Self> {
        let shared = Arc::new(SharedEngine::new(palette));
        let state = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("lighting engine".into())
            .spawn(move || {
                if let Err(error) = run_engine(RunOptions::default(), &state, false) {
                    state.status.lock().unwrap().error = Some(error.to_string());
                }
            })?;
        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }

    pub fn status(&self) -> LiveStatus {
        self.shared.status.lock().unwrap().clone()
    }

    pub fn set_audio_palette(&self, palette: DesktopPalette) {
        self.shared
            .desktop_colors
            .lock()
            .unwrap()
            .set_palette(palette, Instant::now());
    }

    pub fn preview_audio_cycle(&self, speed: u16) -> Palette {
        let mut colors = self.shared.desktop_colors.lock().unwrap();
        let now = Instant::now();
        colors.set_preview_speed(Some(speed), now);
        self.shared
            .audio_colors
            .palette(colors.clock.position_at(now))
    }

    pub fn stop_audio_preview(&self) {
        self.shared
            .desktop_colors
            .lock()
            .unwrap()
            .set_preview_speed(None, Instant::now());
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub fn run(options: RunOptions) -> Result<(), Box<dyn std::error::Error>> {
    let shared = Arc::new(SharedEngine::new(DesktopPalette::Fixed(Palette::AUDIO)));
    let interrupt = Arc::clone(&shared);
    ctrlc::set_handler(move || interrupt.stop.store(true, Ordering::Relaxed))?;
    run_engine(options, &shared, true)
}

fn run_engine(
    options: RunOptions,
    shared: &SharedEngine,
    terminal: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let _lease = if options.preview {
        None
    } else {
        Some(NamedHandle::mutex(LIGHTING_MUTEX)?.ok_or(
            "Another AULA Hub process is controlling lighting. Quit it, then reopen this app.",
        )?)
    };
    let stop = &shared.stop;
    let audio = Mutex::new(AudioStatus {
        name: "Starting desktop audio".into(),
        measured: None,
    });
    let game = Mutex::new(None);
    let league_lobby = Lobby::default();
    let device = Mutex::new(DeviceStatus::searching());
    let frame = Mutex::new(OutputFrame {
        colors: [Rgb::BLACK; LED_COUNT],
        lobby: None,
        desktop_audio: true,
    });

    thread::scope(|workers| {
        workers.spawn(|| audio::capture(stop, &audio));
        workers.spawn(|| follow_game(stop, &game, options.agent.as_ref()));
        workers.spawn(|| league_lobby.follow(stop));
        workers.spawn(|| league_lobby.resolve_palettes(stop));
        workers.spawn(|| drive_keyboard(stop, &device, &frame, options.preview));

        let result = (|| {
            let mut preview = options.preview.then(Preview::new).transpose()?;
            let mut last_device = String::new();
            let mut hud = Hud::new();
            let mut hud_keys = None;
            let cooldown_brightness = f32::from(options.cooldown_brightness.unwrap_or(35)) / 100.0;
            let mut last_title = String::new();
            let mut last_audio = String::new();
            let mut levels = [0.0; 4];
            let start = Instant::now();

            while !stop.load(Ordering::Relaxed)
                && options
                    .duration
                    .is_none_or(|duration| start.elapsed() < duration)
            {
                let (name, measured) = {
                    let audio = audio.lock().unwrap();
                    (audio.name.clone(), audio.measured)
                };
                let target = measured
                    .filter(|(time, _)| time.elapsed() < Duration::from_millis(170))
                    .map_or([0.0; 4], |(_, bands)| bands);
                for (level, target) in levels.iter_mut().zip(target) {
                    let weight = if target > *level { 0.72 } else { 0.25 };
                    *level += (target - *level) * weight;
                    if *level < 0.01 {
                        *level = 0.0;
                    }
                }

                let game = game.lock().unwrap().clone();
                let status = device.lock().unwrap().clone();
                let desktop = {
                    let colors = shared.desktop_colors.lock().unwrap();
                    match colors.effective_palette() {
                        DesktopPalette::Fixed(palette) => palette,
                        DesktopPalette::Random(_) => shared
                            .audio_colors
                            .palette(colors.clock.position_at(Instant::now())),
                    }
                };
                let mut composed =
                    lighting::compose_with_audio_palette(levels, game.as_ref(), desktop);
                let league_keys = game
                    .as_ref()
                    .map(|game| game.keys)
                    .filter(|keys| matches!(keys, lighting::GameKeys::League { .. }));
                if league_keys != hud_keys {
                    hud.reset();
                    hud_keys = league_keys;
                }
                let cooldowns = hud.poll(league_keys.is_some());
                if let Some(keys) = league_keys {
                    lighting::apply_league_cooldowns(
                        &mut composed,
                        keys,
                        cooldowns,
                        cooldown_brightness,
                    );
                }
                let now = Instant::now();
                let lobby = league_lobby
                    .snapshot()
                    .filter(|(lobby, _)| lobby.active(now, game.is_some()));
                let title = if let Some((lobby, palette)) = lobby {
                    composed = lobby.render(now, palette);
                    lobby.title(now)
                } else {
                    game.as_ref()
                        .map_or("Waiting for a game · audio only", |game| &game.title)
                };
                *frame.lock().unwrap() = OutputFrame {
                    colors: composed,
                    lobby,
                    desktop_audio: lobby.is_none() && game.is_none(),
                };

                if let Some(preview) = &mut preview {
                    if lobby.is_some() {
                        preview.draw_lobby(&status.detail, title, &composed)?;
                    } else {
                        preview.draw(&status.detail, &name, game.as_ref(), levels, &composed)?;
                    }
                } else if terminal {
                    if status.detail != last_device {
                        println!("{}", status.detail);
                        last_device = status.detail;
                    }
                    if name != last_audio {
                        println!("Audio · {name}");
                        last_audio = name;
                    }
                    if title != last_title {
                        println!("{title}");
                        last_title = title.to_owned();
                    }
                } else {
                    *shared.status.lock().unwrap() = LiveStatus {
                        device: status,
                        audio: name,
                        scene: if lobby.is_none() && game.is_none() {
                            "Desktop audio".into()
                        } else {
                            title.to_owned()
                        },
                        frame: composed,
                        error: None,
                    };
                }
                thread::sleep(FRAME_INTERVAL);
            }
            Ok::<_, std::io::Error>(())
        })();
        stop.store(true, Ordering::Relaxed);
        result.map_err(Into::into)
    })
}

#[derive(Clone, Copy)]
struct OutputFrame {
    colors: Frame,
    lobby: Option<(LobbyLighting, Option<(u32, Palette)>)>,
    desktop_audio: bool,
}

impl OutputFrame {
    fn for_wireless(self, now: Instant) -> (Frame, bool) {
        let latest = now + keyboard::WIRELESS_MAX_FRAME_TIME;
        let Some((lobby, palette)) = self.lobby.filter(|(state, _)| {
            state.countdown_beats_at(now)
                || state.countdown_beats_at(latest + WIRELESS_BEAT_ADVANCE)
        }) else {
            return (self.colors, false);
        };
        // The receiver draws the frame after its last fragment. Render for that
        // time so the packet transfer does not delay a pulse or a row reveal.
        let projected = lobby.render_countdown(latest, latest + WIRELESS_BEAT_ADVANCE, palette);
        let visible_at = now + keyboard::wireless_frame_time(&projected);
        (
            lobby.render_countdown(visible_at, visible_at + WIRELESS_BEAT_ADVANCE, palette),
            true,
        )
    }
}

fn drive_keyboard(
    stop: &AtomicBool,
    status: &Mutex<DeviceStatus>,
    frame: &Mutex<OutputFrame>,
    preview: bool,
) {
    let mut api = match HidApi::new() {
        Ok(api) => api,
        Err(error) => {
            status.lock().unwrap().detail = format!("Could not start HID discovery ({error})");
            return;
        }
    };

    let mut next_scan = Instant::now();
    let mut handle = None;
    let mut wireless = false;
    let mut wireless_audio = keyboard::WirelessAudioStream::default();
    let mut last_frame = None;
    let mut started_at = Instant::now();
    let mut sent_at = started_at;

    while !stop.load(Ordering::Relaxed) {
        let mut poll = FRAME_INTERVAL;
        if handle.is_none() && Instant::now() >= next_scan {
            match api.refresh_devices() {
                Ok(()) => {
                    let (connection, found) = keyboard::find(&api);
                    *status.lock().unwrap() = DeviceStatus {
                        connection,
                        detail: if preview {
                            format!("{connection} · preview")
                        } else {
                            connection.to_string()
                        },
                    };
                    if !preview {
                        wireless = connection == Connection::Receiver;
                        handle = found.filter(|device| {
                            if !wireless {
                                return true;
                            }
                            match keyboard::start_wireless_stream(device) {
                                Ok(()) => true,
                                Err(error) => {
                                    *status.lock().unwrap() = DeviceStatus {
                                        connection: Connection::ReceiverOnly,
                                        detail: format!(
                                            "Could not start 2.4 GHz lighting ({error})"
                                        ),
                                    };
                                    false
                                }
                            }
                        });
                    }
                }
                Err(error) => {
                    status.lock().unwrap().detail = format!("Waiting for HID discovery ({error})")
                }
            }
            next_scan = Instant::now() + Duration::from_secs(2);
        }

        if let Some(device) = &handle {
            let output = *frame.lock().unwrap();
            let now = Instant::now();
            let (frame, timed_countdown) = if wireless {
                output.for_wireless(now)
            } else {
                (output.colors, false)
            };
            if timed_countdown {
                poll = Duration::from_millis(5);
            }
            let elapsed = if timed_countdown {
                started_at.elapsed()
            } else {
                sent_at.elapsed()
            };
            let interval = if wireless {
                Duration::from_millis(70)
            } else {
                Duration::ZERO
            };
            if (last_frame != Some(frame) && (last_frame.is_none() || elapsed >= interval))
                || elapsed >= Duration::from_millis(550)
            {
                started_at = Instant::now();
                let result = if wireless && output.desktop_audio {
                    wireless_audio.display(device, &frame)
                } else if wireless {
                    wireless_audio = keyboard::WirelessAudioStream::default();
                    keyboard::display_wireless(device, &frame)
                } else {
                    keyboard::display(device, &frame)
                };
                match result {
                    Ok(()) => {
                        last_frame = Some(frame);
                        sent_at = Instant::now();
                    }
                    Err(error) => {
                        *status.lock().unwrap() = DeviceStatus {
                            connection: Connection::Absent,
                            detail: format!("Lost keyboard RGB connection ({error})"),
                        };
                        handle = None;
                        last_frame = None;
                        wireless_audio = keyboard::WirelessAudioStream::default();
                        next_scan = Instant::now() + Duration::from_millis(350);
                    }
                }
            }
        }
        thread::sleep(poll);
    }
}

fn follow_game(
    stop: &AtomicBool,
    current: &Mutex<Option<GameLighting>>,
    manual_agent: Option<&GameLighting>,
) {
    let mut league = League::new().ok();
    let mut valorant = valorant::LogWatch::new();
    let mut league_last_seen = None;

    while !stop.load(Ordering::Relaxed) {
        let pid = valorant::running_pid();
        let agent = valorant.as_mut().and_then(|watch| watch.poll(pid));
        let agent = pid.and_then(|_| manual_agent.cloned().or(agent));
        if agent.is_some() {
            *current.lock().unwrap() = agent;
            league_last_seen = None;
        } else if let Some(game) = league
            .as_mut()
            .and_then(|league| league.poll().ok().flatten())
        {
            *current.lock().unwrap() = Some(game);
            league_last_seen = Some(Instant::now());
        } else if league_last_seen.is_none_or(|seen| seen.elapsed() >= Duration::from_secs(3)) {
            *current.lock().unwrap() = None;
        }

        for _ in 0..10 {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lobby::Timer;

    #[test]
    fn random_audio_palette_fades_across_color_changes() {
        let start = Instant::now();
        let clock = ColorCycleClock::new(start);
        let cycle = AudioColorCycle {
            random: RandomState::new(),
        };
        let palette_at = |elapsed| cycle.palette(clock.position_at(start + elapsed));
        let initial = palette_at(Duration::ZERO);
        let halfway = palette_at(Duration::from_secs(2));
        let next = palette_at(Duration::from_secs(4));
        assert_ne!(initial, halfway);
        assert_ne!(halfway, next);
        assert_ne!(initial, next);

        let mut previous = initial;
        for frame in 1..=200 {
            let palette = palette_at(FRAME_INTERVAL * frame);
            for (Rgb(r, g, b), Rgb(next_r, next_g, next_b)) in
                [(previous.0, palette.0), (previous.1, palette.1)]
            {
                assert!(
                    r.abs_diff(next_r)
                        .max(g.abs_diff(next_g))
                        .max(b.abs_diff(next_b))
                        <= 12
                );
            }
            previous = palette;
        }
    }

    #[test]
    fn changing_fade_speed_preserves_the_current_color_position() {
        let start = Instant::now();
        let mut clock = ColorCycleClock::new(start);
        let change = start + Duration::from_secs(2);
        assert_eq!(clock.position_at(change), 0.5);
        clock.set_speed(change, 200);
        assert_eq!(clock.position_at(change), 0.5);
        assert_eq!(clock.position_at(change + Duration::from_secs(1)), 1.0);
    }

    #[test]
    fn live_audio_preview_can_be_discarded_or_saved() {
        let start = Instant::now();
        let mut colors = DesktopColors::new(DesktopPalette::Random(100), start);
        let preview = start + Duration::from_secs(2);
        colors.set_preview_speed(Some(200), preview);
        assert!(matches!(
            colors.effective_palette(),
            DesktopPalette::Random(200)
        ));

        let discard = preview + Duration::from_secs(1);
        colors.set_preview_speed(None, discard);
        assert!(matches!(
            colors.effective_palette(),
            DesktopPalette::Random(100)
        ));
        assert_eq!(colors.clock.position_at(discard), 1.0);
        assert_eq!(
            colors.clock.position_at(discard + Duration::from_secs(1)),
            1.25
        );

        colors.set_palette(DesktopPalette::Fixed(Palette::AUDIO), discard);
        colors.set_preview_speed(Some(150), discard);
        assert!(matches!(
            colors.effective_palette(),
            DesktopPalette::Random(150)
        ));
        colors.set_palette(DesktopPalette::Random(150), discard);
        assert!(colors.preview_speed.is_none());
        assert!(matches!(
            colors.effective_palette(),
            DesktopPalette::Random(150)
        ));
        assert_eq!(colors.clock.position_at(discard), 1.0);
    }

    #[test]
    fn wireless_finalization_sends_the_row_reveal_ahead_of_the_beat() {
        let start = Instant::now();
        let total = Duration::from_secs(10);
        let state = LobbyLighting::Select {
            timer: Timer::new(start, total, total),
            champion: Some(24),
            finalizing: true,
        };
        let palette = Some((24, Palette::hex(0x711DFF, 0xB530F5)));
        let beat = start;
        let reveal = state.render(beat, palette);
        let send_at = beat - WIRELESS_BEAT_ADVANCE - keyboard::wireless_frame_time(&reveal);
        let output = OutputFrame {
            colors: state.render(send_at, palette),
            lobby: Some((state, palette)),
            desktop_audio: false,
        };

        let (frame, timed) = output.for_wireless(send_at);
        assert!(timed);
        assert_eq!(frame, reveal);
        let (before, _) = output.for_wireless(send_at - Duration::from_millis(1));
        assert_eq!(before, [Rgb::BLACK; LED_COUNT]);
    }

    #[test]
    fn wireless_pick_pulse_starts_sending_a_frame_before_the_beat() {
        let start = Instant::now();
        let total = Duration::from_secs(20);
        let pick = LobbyLighting::Select {
            timer: Timer::new(start, total, total),
            champion: Some(24),
            finalizing: false,
        };
        let palette = Some((24, Palette::hex(0x711DFF, 0xB530F5)));
        let beat = start + Duration::from_secs(10);
        let full = pick.render(beat, palette);
        let transfer = keyboard::wireless_frame_time(&full);
        assert!(transfer > Duration::ZERO);
        let send_at = beat - WIRELESS_BEAT_ADVANCE - transfer;
        let output = OutputFrame {
            colors: pick.render(send_at, palette),
            lobby: Some((pick, palette)),
            desktop_audio: false,
        };

        let (frame, timed) = output.for_wireless(send_at);
        assert!(timed);
        assert_eq!(frame, full);
        let (earlier, _) = output.for_wireless(send_at - Duration::from_millis(1));
        assert_ne!(earlier, full);
    }
}
