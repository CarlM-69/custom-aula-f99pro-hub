use std::fmt::Write as _;
use std::io::{self, IsTerminal, Write as _};
use std::thread;
use std::time::{Duration, Instant};

use crate::lighting::{
    self, A, Bands, C, D, E, Frame, GameKeys, GameLighting, NUMPAD, Palette, Q, Rgb, S, W, X,
};

const NUMPAD_LABELS: [[&str; 4]; 5] = [
    ["Num", "/", "*", "-"],
    ["7", "8", "9", "+"],
    ["4", "5", "6", "+"],
    ["1", "2", "3", "Ent"],
    ["0", "0", ".", "Ent"],
];

pub const FRAME_INTERVAL: Duration = Duration::from_millis(40);

pub struct Preview {
    terminal: bool,
    last_print: Option<Instant>,
}

impl Preview {
    pub fn new() -> io::Result<Self> {
        let terminal = io::stdout().is_terminal();
        if terminal {
            enable_vt();
            write!(io::stdout(), "\x1b[?1049h\x1b[?25l")?;
        }
        Ok(Self {
            terminal,
            last_print: None,
        })
    }

    #[cfg(windows)]
    pub fn draw_lobby(&mut self, status: &str, title: &str, frame: &Frame) -> io::Result<()> {
        if !self.terminal {
            if self
                .last_print
                .is_none_or(|time| time.elapsed() >= Duration::from_secs(1))
            {
                writeln!(io::stdout(), "{status} | {title}")?;
                self.last_print = Some(Instant::now());
            }
            return Ok(());
        }

        let mut screen =
            format!("\x1b[H\x1b[0mAULA F99 Pro\x1b[K\n{status}\x1b[K\n{title}\x1b[K\n\n");
        for row in crate::lobby::ROWS.iter().rev() {
            for &slot in *row {
                let Rgb(red, green, blue) = frame[slot];
                let _ = write!(screen, "\x1b[48;2;{red};{green};{blue}m  \x1b[0m ");
            }
            screen.push_str("\x1b[K\n");
        }
        screen.push_str("\nCtrl+C to stop\x1b[J");
        let mut output = io::stdout().lock();
        output.write_all(screen.as_bytes())?;
        output.flush()
    }

    pub fn draw(
        &mut self,
        status: &str,
        audio: &str,
        game: Option<&GameLighting>,
        bands: Bands,
        frame: &Frame,
    ) -> io::Result<()> {
        let game_name = game.map_or("Waiting for a game · audio only", |game| {
            game.title.as_str()
        });
        if !self.terminal {
            if self
                .last_print
                .is_none_or(|time| time.elapsed() >= Duration::from_secs(1))
            {
                let levels = bands.map(|band| (band * 100.0).round() as u8);
                writeln!(
                    io::stdout(),
                    "{status} | {audio} | {game_name} | Numpad {levels:?}"
                )?;
                self.last_print = Some(Instant::now());
            }
            return Ok(());
        }

        let mut screen = format!(
            "\x1b[H\x1b[0mAULA F99 Pro\x1b[K\n{status}\x1b[K\nAudio · {audio}\x1b[K\n{game_name}\x1b[K\n\n"
        );
        let game_keys = match game.map(|game| game.keys) {
            Some(GameKeys::Valorant) => [
                vec![(Q, "Q"), (W, "W"), (E, "E")],
                vec![(A, "A"), (S, "S"), (D, "D")],
                vec![(X, "X"), (C, "C")],
            ],
            Some(GameKeys::League {
                bindings, trinket, ..
            }) => [
                bindings[..4]
                    .iter()
                    .flatten()
                    .map(|key| (key.1, key.0))
                    .collect(),
                bindings[4..if trinket.is_some() { 7 } else { 6 }]
                    .iter()
                    .flatten()
                    .map(|key| (key.1, key.0))
                    .collect(),
                Vec::new(),
            ],
            None => std::array::from_fn(|_| Vec::new()),
        };
        screen.push_str("   Bass                  High                 Game keys\x1b[K\n");
        for (row, (slots, labels)) in NUMPAD.iter().zip(NUMPAD_LABELS).enumerate() {
            for (&slot, label) in slots.iter().zip(labels) {
                cell(&mut screen, label, frame[slot]);
            }
            screen.push_str("      ");
            if let Some(keys) = game_keys.get(row) {
                for &(slot, label) in keys {
                    cell(&mut screen, label, frame[slot]);
                }
            }
            screen.push_str("\x1b[K\n");
        }
        screen.push_str("\nCtrl+C to stop\x1b[J");
        let mut output = io::stdout().lock();
        output.write_all(screen.as_bytes())?;
        output.flush()
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        if self.terminal {
            let _ = write!(io::stdout(), "\x1b[0m\x1b[?25h\x1b[?1049l");
            let _ = io::stdout().flush();
        }
    }
}

fn cell(screen: &mut String, label: &str, Rgb(red, green, blue): Rgb) {
    let text = if 2 * u16::from(red) + 6 * u16::from(green) + u16::from(blue) > 1130 {
        30
    } else {
        97
    };
    let (red, green, blue) = if (red, green, blue) == (0, 0, 0) {
        (28, 31, 40)
    } else {
        (red, green, blue)
    };
    let _ = write!(
        screen,
        "\x1b[{text};48;2;{red};{green};{blue}m {label:^4} \x1b[0m "
    );
}

#[cfg(not(windows))]
fn enable_vt() {}

#[cfg(windows)]
fn enable_vt() {
    use windows_sys::Win32::System::Console::{
        ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_OUTPUT_HANDLE,
        SetConsoleMode,
    };
    // Set only the VT flag and preserve the console's other output options.
    unsafe {
        let output = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(output, &mut mode) != 0 {
            SetConsoleMode(output, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
}

pub fn demo(agent: Option<GameLighting>) -> io::Result<()> {
    let game = agent.unwrap_or_else(|| GameLighting {
        title: "League · Annie · D Flash · F Ignite".into(),
        palette: Palette::hex(0xAA3174, 0xFD8A3F),
        keys: GameKeys::League {
            bindings: lighting::DEFAULT_LEAGUE_BINDINGS,
            spells: [Rgb::hex(0xFFB000), Rgb::hex(0xFF0000)],
            trinket: Some(Rgb::hex(0xFFB000)),
        },
    });
    let mut preview = Preview::new()?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(4) {
        let t = start.elapsed().as_secs_f32();
        let bands = std::array::from_fn(|column| {
            (0.50 + 0.48 * (6.0 * t + 1.9 * column as f32).sin()).powf(1.6)
        });
        let frame = lighting::compose(bands, Some(&game));
        preview.draw(
            "Lighting preview",
            "Simulated audio",
            Some(&game),
            bands,
            &frame,
        )?;
        thread::sleep(FRAME_INTERVAL);
    }
    Ok(())
}
