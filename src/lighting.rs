pub const LED_COUNT: usize = 126;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const BLACK: Self = Self(0, 0, 0);

    pub const fn hex(hex: u32) -> Self {
        Self((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
    }

    pub fn mix(self, other: Self, amount: f32) -> Self {
        let channel = |left, right| {
            (f32::from(left) * (1.0 - amount) + f32::from(right) * amount).round() as u8
        };
        Self(
            channel(self.0, other.0),
            channel(self.1, other.1),
            channel(self.2, other.2),
        )
    }

    fn chroma(self) -> u8 {
        let Self(red, green, blue) = self;
        red.max(green).max(blue) - red.min(green).min(blue)
    }

    fn clear_led_hue(self) -> Self {
        let Self(red, green, blue) = self;
        let peak = red.max(green).max(blue);
        let chroma = self.chroma();
        let floor = peak / 5;
        if chroma == 0 || peak - chroma <= floor {
            return self;
        }
        // Lower the shared white component while preserving hue and peak brightness.
        let adjust = |channel: u8| {
            let offset = u16::from(peak - channel) * u16::from(peak - floor);
            peak - ((offset + u16::from(chroma) / 2) / u16::from(chroma)) as u8
        };
        Self(adjust(red), adjust(green), adjust(blue))
    }

    // Keep a dimmed key visible instead of turning it off completely.
    pub fn dim(self, amount: f32) -> Self {
        if amount <= 0.0 {
            return Self::BLACK;
        }
        let channel = |value: u8| {
            (f32::from(value) * amount)
                .round()
                .max(8.0)
                .min(f32::from(value)) as u8
        };
        Self(channel(self.0), channel(self.1), channel(self.2))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette(pub Rgb, pub Rgb);

impl Palette {
    pub const AUDIO: Self = Self::hex(0x17C8D4, 0xBB5DFF);

    pub const fn hex(primary: u32, accent: u32) -> Self {
        Self(Rgb::hex(primary), Rgb::hex(accent))
    }

    pub fn champion_shade(self, amount: f32) -> Rgb {
        let base = self.0.clear_led_hue();
        let accent = self.1.clear_led_hue();
        let shared_chroma = base.chroma().min(accent.chroma());
        if u16::from(base.mix(accent, 0.5).chroma()) * 2 < u16::from(shared_chroma) {
            // Opposing hues produce a gray midpoint in RGB. Give each hue its own keys.
            if amount < 0.65 { base } else { accent }
        } else {
            base.mix(accent, amount).clear_led_hue()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameKeys {
    League {
        bindings: LeagueBindings,
        spells: [Rgb; 2],
        trinket: Option<Rgb>,
    },
    Valorant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameLighting {
    pub title: String,
    pub palette: Palette,
    pub keys: GameKeys,
}

pub type Frame = [Rgb; LED_COUNT];
pub type Bands = [f32; 4];

pub const Q: usize = 8;
pub const W: usize = 14;
pub const E: usize = 20;
pub const R: usize = 26;
pub const A: usize = 9;
pub const S: usize = 15;
pub const D: usize = 21;
pub const F: usize = 27;
pub const C: usize = 22;
pub const X: usize = 16;

pub const LEAGUE_CONTROL_COUNT: usize = 7;
pub type LeagueBindings = [Option<KeyboardKey>; LEAGUE_CONTROL_COUNT];
pub type LeagueCooldowns = [bool; LEAGUE_CONTROL_COUNT];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardKey(pub &'static str, pub usize);

impl KeyboardKey {
    #[cfg(any(windows, test))]
    pub fn named(input: &str) -> Option<Self> {
        const KEYS: &[KeyboardKey] = &[
            KeyboardKey("A", A),
            KeyboardKey("B", 34),
            KeyboardKey("C", C),
            KeyboardKey("D", D),
            KeyboardKey("E", E),
            KeyboardKey("F", F),
            KeyboardKey("G", 33),
            KeyboardKey("H", 39),
            KeyboardKey("I", 50),
            KeyboardKey("J", 45),
            KeyboardKey("K", 51),
            KeyboardKey("L", 57),
            KeyboardKey("M", 46),
            KeyboardKey("N", 40),
            KeyboardKey("O", 56),
            KeyboardKey("P", 62),
            KeyboardKey("Q", Q),
            KeyboardKey("R", R),
            KeyboardKey("S", S),
            KeyboardKey("T", 32),
            KeyboardKey("U", 44),
            KeyboardKey("V", 28),
            KeyboardKey("W", W),
            KeyboardKey("X", X),
            KeyboardKey("Y", 38),
            KeyboardKey("Z", 10),
            KeyboardKey("1", 7),
            KeyboardKey("2", 13),
            KeyboardKey("3", 19),
            KeyboardKey("4", 25),
            KeyboardKey("5", 31),
            KeyboardKey("6", 37),
            KeyboardKey("7", 43),
            KeyboardKey("8", 49),
            KeyboardKey("9", 55),
            KeyboardKey("0", 61),
            KeyboardKey("F1", 12),
            KeyboardKey("F2", 18),
            KeyboardKey("F3", 24),
            KeyboardKey("F4", 30),
            KeyboardKey("F5", 36),
            KeyboardKey("F6", 42),
            KeyboardKey("F7", 48),
            KeyboardKey("F8", 54),
            KeyboardKey("F9", 60),
            KeyboardKey("F10", 66),
            KeyboardKey("F11", 72),
            KeyboardKey("F12", 78),
            KeyboardKey("Space", 35),
            KeyboardKey("Tab", 2),
            KeyboardKey("CapsLock", 3),
            KeyboardKey("Tilde", 1),
            KeyboardKey("-", 67),
            KeyboardKey("=", 73),
            KeyboardKey("[", 68),
            KeyboardKey("]", 74),
            KeyboardKey("\\", 80),
            KeyboardKey(";", 63),
            KeyboardKey("'", 69),
            KeyboardKey(",", 52),
            KeyboardKey(".", 58),
            KeyboardKey("/", 64),
            KeyboardKey("Backspace", 79),
            KeyboardKey("Enter", 81),
            KeyboardKey("Home", 85),
            KeyboardKey("Delete", 84),
            KeyboardKey("PageUp", 86),
            KeyboardKey("PageDown", 87),
            KeyboardKey("Up", 88),
            KeyboardKey("Left", 83),
            KeyboardKey("Down", 89),
            KeyboardKey("Right", 95),
            KeyboardKey("Num0", 101),
            KeyboardKey("Num1", 94),
            KeyboardKey("Num2", 100),
            KeyboardKey("Num3", 106),
            KeyboardKey("Num4", 93),
            KeyboardKey("Num5", 99),
            KeyboardKey("Num6", 105),
            KeyboardKey("Num7", 92),
            KeyboardKey("Num8", 98),
            KeyboardKey("Num9", 104),
            KeyboardKey("Num+", 110),
            KeyboardKey("Num-", 109),
            KeyboardKey("Num*", 103),
            KeyboardKey("Num/", 97),
            KeyboardKey("Num.", 107),
            KeyboardKey("NumEnter", 112),
        ];

        let key = input.trim().to_ascii_lowercase().replace(' ', "");
        let key = if let Some(number) = key.strip_prefix("numpad") {
            format!("num{number}")
        } else {
            key
        };
        let name = match key.as_str() {
            "grave" => "tilde",
            "return" => "enter",
            "pgup" => "pageup",
            "pgdn" | "pgdown" => "pagedown",
            _ => key.as_str(),
        };
        KEYS.iter()
            .copied()
            .find(|key| key.0.eq_ignore_ascii_case(name))
    }
}

pub const DEFAULT_LEAGUE_BINDINGS: LeagueBindings = [
    Some(KeyboardKey("Q", Q)),
    Some(KeyboardKey("W", W)),
    Some(KeyboardKey("E", E)),
    Some(KeyboardKey("R", R)),
    Some(KeyboardKey("D", D)),
    Some(KeyboardKey("F", F)),
    Some(KeyboardKey("4", 25)),
];

pub const NUMPAD: [[usize; 4]; 5] = [
    [91, 97, 103, 109],   // Num Lock, /, *, -
    [92, 98, 104, 110],   // 7, 8, 9, +
    [93, 99, 105, 110],   // 4, 5, 6, +
    [94, 100, 106, 112],  // 1, 2, 3, Enter
    [101, 101, 107, 112], // 0, 0, decimal, Enter
];

pub fn compose(bands: Bands, game: Option<&GameLighting>) -> Frame {
    compose_with_audio_palette(bands, game, Palette::AUDIO)
}

pub fn compose_with_audio_palette(
    bands: Bands,
    game: Option<&GameLighting>,
    desktop: Palette,
) -> Frame {
    let mut frame = [Rgb::BLACK; LED_COUNT];
    let palette = game.map_or(desktop, |game| game.palette);
    let league = game.is_some_and(|game| matches!(game.keys, GameKeys::League { .. }));

    // Tall and wide keys share one LED. Use the brightest cell they occupy.
    let mut strengths = [0.0_f32; LED_COUNT];
    for (row, slots) in NUMPAD.iter().rev().enumerate() {
        for (column, &slot) in slots.iter().enumerate() {
            let strength =
                (bands[column].clamp(0.0, 1.0) * NUMPAD.len() as f32 - row as f32).clamp(0.0, 1.0);
            if strength > strengths[slot] {
                let position = row as f32 / (NUMPAD.len() - 1) as f32;
                let color = if league {
                    palette.champion_shade(position)
                } else {
                    palette.0.mix(palette.1, position)
                };
                frame[slot] = Rgb::BLACK.mix(color, strength);
                strengths[slot] = strength;
            }
        }
    }

    if let Some(game) = game {
        match game.keys {
            GameKeys::League {
                bindings,
                spells,
                trinket,
            } => {
                let ability_colors =
                    [0.0, 0.25, 0.55, 1.0].map(|amount| Some(palette.champion_shade(amount)));
                let colors = ability_colors
                    .into_iter()
                    .chain(spells.map(Some))
                    .chain([trinket]);
                for (binding, color) in bindings.into_iter().zip(colors) {
                    if let (Some(KeyboardKey(_, slot)), Some(color)) = (binding, color) {
                        frame[slot] = color;
                    }
                }
            }
            GameKeys::Valorant => {
                for slot in [W, A, S, D] {
                    frame[slot] = palette.0;
                }
                for slot in [Q, E, C, X] {
                    frame[slot] = palette.1;
                }
            }
        }
    }

    frame
}

#[cfg(any(windows, test))]
pub fn apply_league_cooldowns(
    frame: &mut Frame,
    keys: GameKeys,
    cooldowns: LeagueCooldowns,
    brightness: f32,
) {
    let GameKeys::League {
        bindings, trinket, ..
    } = keys
    else {
        return;
    };
    for (index, (key, on_cooldown)) in bindings.into_iter().zip(cooldowns).enumerate() {
        if on_cooldown
            && (index != 6 || trinket.is_some())
            && let Some(KeyboardKey(_, slot)) = key
        {
            frame[slot] = frame[slot].dim(brightness);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_audio_palette_applies_only_without_game_lighting() {
        let custom = Palette::hex(0x02AA11, 0xFF4400);
        let bands = [1.0; 4];
        let desktop = compose_with_audio_palette(bands, None, custom);
        assert_eq!(desktop[91], custom.1);
        assert_eq!(desktop[101], custom.0);

        for keys in [
            GameKeys::Valorant,
            GameKeys::League {
                bindings: DEFAULT_LEAGUE_BINDINGS,
                spells: [Rgb::hex(0xFFAA00), Rgb::hex(0xFF0000)],
                trinket: None,
            },
        ] {
            let game = GameLighting {
                title: String::from("Game"),
                palette: Palette::hex(0xAA33FF, 0x4422AA),
                keys,
            };
            assert_eq!(
                compose_with_audio_palette(bands, Some(&game), custom),
                compose(bands, Some(&game))
            );
        }
    }

    #[test]
    fn audio_and_league_share_the_frame_and_keep_spell_colors() {
        let game = GameLighting {
            title: "Annie".into(),
            palette: Palette::hex(0xAA22DD, 0xFF8833),
            keys: GameKeys::League {
                bindings: DEFAULT_LEAGUE_BINDINGS,
                spells: [Rgb::hex(0xFFFF00), Rgb::hex(0xFF0000)],
                trinket: Some(Rgb::hex(0xFFB000)),
            },
        };
        let frame = compose([1.0, 0.0, 0.0, 0.0], Some(&game));
        assert_eq!(frame[Q], game.palette.0);
        assert_eq!(frame[R], game.palette.1);
        assert_eq!(frame[D], Rgb::hex(0xFFFF00));
        assert_eq!(frame[F], Rgb::hex(0xFF0000));
        assert_eq!(frame[91], game.palette.1);
        assert_eq!(frame[101], game.palette.0);
        assert_eq!(frame[97], Rgb::BLACK);
        let mut dimmed = frame;
        apply_league_cooldowns(
            &mut dimmed,
            game.keys,
            [false, false, true, false, true, false, true],
            0.35,
        );
        assert_ne!(dimmed[E], frame[E]);
        assert_ne!(dimmed[E], Rgb::BLACK);
        assert_eq!(dimmed[E], frame[E].dim(0.35));
        assert_eq!(dimmed[D], frame[D].dim(0.35));
        assert_eq!(dimmed[25], frame[25].dim(0.35));
        dimmed[D] = frame[D];
        dimmed[25] = frame[25];
        dimmed[E] = frame[E];
        assert_eq!(dimmed, frame);
    }

    #[test]
    fn valorant_keeps_two_key_groups_lit_during_silence() {
        let game = GameLighting {
            title: "Viper".into(),
            palette: Palette::hex(0x55DD00, 0x009966),
            keys: GameKeys::Valorant,
        };
        let frame = compose([0.0; 4], Some(&game));
        for slot in [W, A, S, D] {
            assert_eq!(frame[slot], game.palette.0);
        }
        for slot in [Q, E, C, X] {
            assert_eq!(frame[slot], game.palette.1);
        }
        for slot in NUMPAD.into_iter().flatten() {
            assert_eq!(frame[slot], Rgb::BLACK);
        }
    }
}
