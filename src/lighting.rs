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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette(pub Rgb, pub Rgb);

impl Palette {
    pub const AUDIO: Self = Self::hex(0x17C8D4, 0xBB5DFF);

    pub const fn hex(primary: u32, accent: u32) -> Self {
        Self(Rgb::hex(primary), Rgb::hex(accent))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameKeys {
    League { d: Rgb, f: Rgb },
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

pub const NUMPAD: [[usize; 4]; 5] = [
    [91, 97, 103, 109],   // Num Lock, /, *, -
    [92, 98, 104, 110],   // 7, 8, 9, +
    [93, 99, 105, 110],   // 4, 5, 6, +
    [94, 100, 106, 112],  // 1, 2, 3, Enter
    [101, 101, 107, 112], // 0, 0, decimal, Enter
];

pub fn compose(bands: Bands, game: Option<&GameLighting>) -> Frame {
    let mut frame = [Rgb::BLACK; LED_COUNT];
    let palette = game.map_or(Palette::AUDIO, |game| game.palette);

    // Tall and wide keys share one LED. Use the brightest cell they occupy.
    let mut strengths = [0.0_f32; LED_COUNT];
    for (row, slots) in NUMPAD.iter().rev().enumerate() {
        for (column, &slot) in slots.iter().enumerate() {
            let strength =
                (bands[column].clamp(0.0, 1.0) * NUMPAD.len() as f32 - row as f32).clamp(0.0, 1.0);
            if strength > strengths[slot] {
                let color = palette
                    .0
                    .mix(palette.1, row as f32 / (NUMPAD.len() - 1) as f32);
                frame[slot] = Rgb::BLACK.mix(color, strength);
                strengths[slot] = strength;
            }
        }
    }

    if let Some(game) = game {
        match game.keys {
            GameKeys::League { d, f } => {
                for (slot, amount) in [(Q, 0.0), (W, 0.25), (E, 0.55), (R, 1.0)] {
                    frame[slot] = palette.0.mix(palette.1, amount);
                }
                frame[D] = d;
                frame[F] = f;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_and_league_share_the_frame_and_keep_spell_colors() {
        let game = GameLighting {
            title: "Annie".into(),
            palette: Palette::hex(0xAA22DD, 0xFF8833),
            keys: GameKeys::League {
                d: Rgb::hex(0xFFFF00),
                f: Rgb::hex(0xFF0000),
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
