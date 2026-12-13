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
use crate::lighting::{self, Frame, GameLighting, LED_COUNT, Rgb};
use crate::preview::{FRAME_INTERVAL, Preview};
use crate::valorant;

pub fn run(options: RunOptions) -> Result<(), Box<dyn std::error::Error>> {
    let stop = Arc::new(AtomicBool::new(false));
    let interrupt = Arc::clone(&stop);
    ctrlc::set_handler(move || interrupt.store(true, Ordering::Relaxed))?;

    let audio = Mutex::new(AudioStatus {
        name: "Starting desktop audio".into(),
        measured: None,
    });
    let game = Mutex::new(None);
    let device = Mutex::new(String::from("Looking for the AULA F99 Pro"));
    let frame = Mutex::new([Rgb::BLACK; LED_COUNT]);

    thread::scope(|workers| {
        workers.spawn(|| audio::capture(&stop, &audio));
        workers.spawn(|| follow_game(&stop, &game, options.agent.as_ref()));
        workers.spawn(|| drive_keyboard(&stop, &device, &frame, options.preview));

        let result = (|| {
            let mut preview = options.preview.then(Preview::new).transpose()?;
            let mut last_device = String::new();
            let mut hud = Hud::new();
            let mut hud_keys = None;
            let cooldown_brightness = f32::from(options.cooldown_brightness.unwrap_or(35)) / 100.0;
            let mut last_game = None;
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
                let mut composed = lighting::compose(levels, game.as_ref());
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
                *frame.lock().unwrap() = composed;

                if let Some(preview) = &mut preview {
                    preview.draw(&status, &name, game.as_ref(), levels, &composed)?;
                } else {
                    if status != last_device {
                        println!("{status}");
                        last_device = status;
                    }
                    if name != last_audio {
                        println!("Audio · {name}");
                        last_audio = name;
                    }
                    if game != last_game {
                        println!(
                            "{}",
                            game.as_ref()
                                .map_or("Waiting for a game · audio only", |game| &game.title)
                        );
                        last_game = game;
                    }
                }
                thread::sleep(FRAME_INTERVAL);
            }
            Ok::<_, std::io::Error>(())
        })();
        stop.store(true, Ordering::Relaxed);
        result.map_err(Into::into)
    })
}

fn drive_keyboard(stop: &AtomicBool, status: &Mutex<String>, frame: &Mutex<Frame>, preview: bool) {
    let mut api = match HidApi::new() {
        Ok(api) => api,
        Err(error) => {
            *status.lock().unwrap() = format!("Could not start HID discovery ({error})");
            return;
        }
    };

    let mut next_scan = Instant::now();
    let mut handle = None;
    let mut connection = Connection::Absent;
    let mut wireless = keyboard::WirelessSender::new();
    let mut next_wired_check = Instant::now() + Duration::from_secs(3);
    let mut last_frame = None;
    let mut sent_at = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        // The keyboard firmware uses one link at a time. Prefer wired when the
        // cable appears, and fall back to the receiver after it is unplugged.
        if connection == Connection::Receiver
            && handle.is_some()
            && Instant::now() >= next_wired_check
        {
            next_wired_check = Instant::now() + Duration::from_secs(3);
            if api.refresh_devices().is_ok() && keyboard::wired_present(&api) {
                handle = None;
                last_frame = None;
                next_scan = Instant::now();
            }
        }

        if handle.is_none() && Instant::now() >= next_scan {
            match api.refresh_devices() {
                Ok(()) => {
                    let (found_connection, found) = keyboard::find(&api);
                    connection = found_connection;
                    *status.lock().unwrap() = match (connection, preview) {
                        (_, true) => format!("{connection} · preview"),
                        _ => connection.to_string(),
                    };
                    if !preview {
                        handle = found;
                        wireless.reset();
                    }
                }
                Err(error) => {
                    *status.lock().unwrap() = format!("Waiting for HID discovery ({error})")
                }
            }
            next_scan = Instant::now() + Duration::from_secs(2);
        }

        if let Some(device) = &handle {
            let frame = *frame.lock().unwrap();
            let interval = if connection == Connection::Receiver {
                Duration::from_millis(40)
            } else {
                Duration::ZERO
            };
            if (last_frame != Some(frame) || sent_at.elapsed() >= Duration::from_millis(550))
                && sent_at.elapsed() >= interval
            {
                let result = match connection {
                    Connection::Wired => keyboard::display(device, &frame),
                    Connection::Receiver => wireless.send(device, &frame),
                    _ => Ok(()),
                };
                match result {
                    Ok(()) => {
                        last_frame = Some(frame);
                        sent_at = Instant::now();
                    }
                    Err(error) => {
                        *status.lock().unwrap() = format!("Lost RGB connection ({error})");
                        handle = None;
                        last_frame = None;
                        next_scan = Instant::now() + Duration::from_millis(350);
                    }
                }
            }
        }
        thread::sleep(FRAME_INTERVAL);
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
