use std::time::{Duration, Instant};

use crate::lighting::{Frame, LED_COUNT, Palette, Rgb};

// F99 Pro LED slots grouped by physical key center, from Escape to the numpad.
// Positions from https://github.com/xx12ek/aula-f99-pro-hub/blob/main/core/keymap.json
pub const COLUMNS: &[&[usize]] = &[
    &[0, 1, 2, 3, 5],
    &[4, 7, 11],
    &[8, 9, 10, 12, 13],
    &[14, 15, 16, 17, 18, 19, 20],
    &[21, 22, 24, 25],
    &[26, 27, 28, 30, 31],
    &[32, 33, 34, 35, 36, 37, 38],
    &[39, 40, 42, 43, 44],
    &[45, 46, 48, 49, 50],
    &[51, 52, 54, 55, 56],
    &[53, 57, 58, 61, 62],
    &[59, 60, 63, 64, 67, 68],
    &[66, 69, 73, 74],
    &[72, 79, 81, 82, 83],
    &[78, 80, 88, 89],
    &[84, 85, 86, 87, 95],
    &[90, 91, 92, 93, 94],
    &[96, 97, 98, 99, 100, 101],
    &[103, 104, 105, 106, 107],
    &[109, 110, 112],
];

// Physical key rows, ordered from the space bar up to the function keys.
pub const ROWS: &[&[usize]] = &[
    &[5, 11, 17, 35, 53, 59, 83, 89, 95, 101, 107],
    &[
        4, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 82, 88, 94, 100, 106, 112,
    ],
    &[
        3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 81, 87, 93, 99, 105,
    ],
    &[
        2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80, 86, 92, 98, 104, 110,
    ],
    &[
        1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79, 85, 91, 97, 103, 109,
    ],
    &[
        0, 12, 18, 24, 30, 36, 42, 48, 54, 60, 66, 72, 78, 84, 90, 96,
    ],
];

const WHITE: Palette = Palette::hex(0xFFFFFF, 0xFFFFFF);
const ACCEPTED: Palette = Palette::hex(0x65CFFF, 0x65CFFF);
const MISSED: Palette = Palette::hex(0x850808, 0x850808);
const PICK_BEATS: Duration = Duration::from_secs(10);
const FINALIZATION_TIME: Duration = Duration::from_secs(10);
// (first visible tick, full brightness tick, preview brightness), bottom to top.
const FINALIZATION_ROW_BEATS: [(u64, u64, f32); ROWS.len()] = [
    (10, 9, 0.50),
    (8, 7, 0.75),
    (6, 6, 0.0),
    (5, 4, 0.50),
    (3, 3, 0.0),
    (2, 1, 0.75),
];
const FINALIZATION_HOLD: Duration = Duration::from_millis(1500);
const FINALIZATION_FADE: Duration = Duration::from_millis(650);
const BEAT_PEAK_MS: u128 = 150;
const BEAT_END_MS: u128 = 700;
pub const READY_TIME: Duration = Duration::from_secs(12);

#[derive(Clone, Copy, Debug)]
pub struct Timer {
    deadline: Instant,
    total: Duration,
}

impl Timer {
    pub fn new(now: Instant, remaining: Duration, total: Duration) -> Self {
        Self {
            deadline: now + remaining,
            total: total.max(remaining),
        }
    }

    pub fn remaining(self, now: Instant) -> Duration {
        self.deadline.saturating_duration_since(now)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadyResponse {
    Pending,
    Accepted,
    Declined,
}

#[derive(Clone, Copy, Debug)]
pub enum LobbyLighting {
    Ready {
        timer: Timer,
        response: ReadyResponse,
    },
    Select {
        timer: Timer,
        champion: Option<u32>,
        finalizing: bool,
    },
}

impl LobbyLighting {
    fn ready_result(timer: Timer, response: ReadyResponse, now: Instant) -> Option<Palette> {
        match response {
            ReadyResponse::Accepted => Some(ACCEPTED),
            ReadyResponse::Declined => Some(MISSED),
            ReadyResponse::Pending if timer.remaining(now).is_zero() => Some(MISSED),
            ReadyResponse::Pending => None,
        }
    }

    #[cfg(any(windows, test))]
    pub fn pick_beats_at(self, now: Instant) -> bool {
        matches!(self, Self::Select { timer, finalizing: false, .. }
            if timer.remaining(now) <= PICK_BEATS && now < timer.deadline)
    }

    #[cfg(any(windows, test))]
    pub fn countdown_beats_at(self, now: Instant) -> bool {
        self.pick_beats_at(now)
            || matches!(self, Self::Select { timer, finalizing: true, .. }
                if timer.remaining(now) <= FINALIZATION_TIME && now < timer.deadline)
    }

    #[cfg(any(windows, test))]
    pub fn active(self, now: Instant, game_active: bool) -> bool {
        match self {
            Self::Select {
                timer,
                finalizing: true,
                ..
            } => now < timer.deadline + FINALIZATION_HOLD + FINALIZATION_FADE,
            _ => !game_active,
        }
    }

    #[cfg(any(windows, test))]
    pub fn finishes_after_draft(self, now: Instant, starting_game: bool) -> bool {
        matches!(self, Self::Select { timer, finalizing: true, .. }
            if (starting_game || timer.remaining(now) <= Duration::from_millis(350))
                && self.active(now, false))
    }

    pub fn title(self, now: Instant) -> &'static str {
        match self {
            Self::Ready { timer, response } => match Self::ready_result(timer, response, now) {
                Some(ACCEPTED) => "League · Match accepted",
                Some(MISSED) if response == ReadyResponse::Declined => "League · Match declined",
                Some(MISSED) => "League · Match missed",
                _ => "League · Match found",
            },
            Self::Select {
                timer,
                finalizing: true,
                ..
            } if timer.remaining(now) <= FINALIZATION_TIME => {
                "League · Champion select · Finalization"
            }
            _ if self.pick_beats_at(now) => "League · Champion select · Pick beats",
            Self::Select { .. } => "League · Champion select",
        }
    }

    pub fn render(self, now: Instant, champion_palette: Option<(u32, Palette)>) -> Frame {
        self.render_countdown(now, now, champion_palette)
    }

    pub fn render_countdown(
        self,
        now: Instant,
        beat_time: Instant,
        champion_palette: Option<(u32, Palette)>,
    ) -> Frame {
        let (width, palette, brightness) = match self {
            Self::Ready { timer, response } => {
                if let Some(result) = Self::ready_result(timer, response, now) {
                    (1.0, result, 1.0)
                } else {
                    (timer_fraction(timer, now), WHITE, 1.0)
                }
            }
            Self::Select {
                timer,
                champion,
                finalizing,
            } => {
                let palette = champion_palette
                    .filter(|(id, _)| Some(*id) == champion)
                    .map_or(WHITE, |(_, palette)| palette);
                if finalizing {
                    return render_finalization(timer, now, beat_time, palette);
                }
                let beat_remaining = timer.remaining(beat_time);
                if beat_remaining <= PICK_BEATS {
                    (1.0, palette, beat_brightness(beat_remaining))
                } else {
                    (timer_fraction(timer, now), palette, 1.0)
                }
            }
        };

        let edge = width * COLUMNS.len() as f32;
        let mut frame = [Rgb::BLACK; LED_COUNT];
        for (index, slots) in COLUMNS.iter().take(edge.ceil() as usize).enumerate() {
            // Keep the champion gradient across the board and fade only the drain edge.
            let step = index * 11 / (COLUMNS.len() - 1);
            let position = step as f32 / 11.0;
            let base = if matches!(self, Self::Select { .. }) {
                palette.champion_shade(position)
            } else {
                palette.0.mix(palette.1, position)
            };
            let intensity = (edge - index as f32).clamp(0.0, 1.0);
            let color = Rgb::BLACK.mix(base, brightness * intensity * intensity);
            for &slot in *slots {
                frame[slot] = color;
            }
        }
        frame
    }
}

fn render_finalization(timer: Timer, now: Instant, beat_time: Instant, palette: Palette) -> Frame {
    let mut frame = [Rgb::BLACK; LED_COUNT];
    let remaining = timer.remaining(beat_time);
    let after_hold = now.saturating_duration_since(timer.deadline + FINALIZATION_HOLD);
    let fade = (1.0 - after_hold.as_secs_f32() / FINALIZATION_FADE.as_secs_f32())
        .max(0.0)
        .powi(2);

    for (index, (slots, (preview_tick, full_tick, preview_level))) in
        ROWS.iter().zip(FINALIZATION_ROW_BEATS).enumerate()
    {
        if remaining > Duration::from_secs(preview_tick) {
            break;
        }
        let brightness = if remaining <= Duration::from_secs(full_tick) {
            1.0
        } else {
            preview_level
        };
        let base = palette.champion_shade(index as f32 / (ROWS.len() - 1) as f32);
        let color = Rgb::BLACK.mix(base, fade * brightness);
        for &slot in *slots {
            frame[slot] = color;
        }
    }
    frame
}

fn beat_brightness(remaining: Duration) -> f32 {
    let millis = remaining.as_millis();
    if millis == 0 {
        return 0.0;
    }
    // Each whole second starts at full brightness, followed by a fade and a dark rest.
    beat_decay(999 - (millis - 1) % 1000)
}

fn beat_decay(beat_age: u128) -> f32 {
    let fade = beat_age.saturating_sub(BEAT_PEAK_MS) as f32 / (BEAT_END_MS - BEAT_PEAK_MS) as f32;
    (1.0 - fade.min(1.0)).powi(2)
}

fn timer_fraction(timer: Timer, now: Instant) -> f32 {
    if timer.total.is_zero() {
        return 0.0;
    }
    (timer.remaining(now).as_secs_f32() / timer.total.as_secs_f32()).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(frame: Frame) -> usize {
        frame.iter().filter(|&&color| color != Rgb::BLACK).count()
    }

    #[test]
    fn ready_check_drains_right_to_left_and_results_fill_every_key() {
        let now = Instant::now();
        let timer = Timer::new(now, READY_TIME, READY_TIME);
        let ready = |response| LobbyLighting::Ready { timer, response };
        let waiting = ready(ReadyResponse::Pending);
        let halfway = now + READY_TIME / 2;

        assert_eq!(lit(waiting.render(now, None)), 99);
        let frame = waiting.render(halfway, None);
        assert_eq!(frame[0], WHITE.0);
        assert_eq!(frame[109], Rgb::BLACK);
        let unique_slots = COLUMNS
            .iter()
            .flat_map(|column| column.iter())
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(unique_slots.len(), 99);

        for (state, at, expected) in [
            (ready(ReadyResponse::Accepted), halfway, ACCEPTED.0),
            (ready(ReadyResponse::Declined), halfway, MISSED.0),
            (waiting, now + READY_TIME, MISSED.0),
        ] {
            let frame = state.render(at, None);
            assert_eq!(lit(frame), 99);
            assert_eq!(frame[0], expected);
            assert_eq!(frame[109], expected);
        }
    }

    #[test]
    fn drain_edge_fades_through_darker_shades_before_the_next_column() {
        let now = Instant::now();
        let total = Duration::from_secs(20);
        let lobby = LobbyLighting::Select {
            timer: Timer::new(now, total, total),
            champion: Some(24),
            finalizing: false,
        };
        let purple = Rgb(160, 48, 240);
        let palette = Some((24, Palette(purple, purple)));
        let last = COLUMNS[19][0];
        let next = COLUMNS[18][0];
        let frame_at = |millis| lobby.render(now + Duration::from_millis(millis), palette);

        assert_eq!(frame_at(0)[last], purple);
        assert_eq!(frame_at(250)[last], Rgb(90, 27, 135));
        assert_eq!(frame_at(500)[last], Rgb(40, 12, 60));
        assert_eq!(frame_at(500)[next], purple);
        assert_eq!(frame_at(1000)[last], Rgb::BLACK);
        assert_eq!(frame_at(1000)[next], purple);
        assert_eq!(frame_at(1500)[next], Rgb(40, 12, 60));
    }

    #[test]
    fn finalization_reveals_rows_on_ticks_holds_and_fades_together() {
        use std::collections::HashSet;

        let now = Instant::now();
        let timer = Timer::new(now, FINALIZATION_TIME, FINALIZATION_TIME);
        let state = LobbyLighting::Select {
            timer,
            champion: Some(24),
            finalizing: true,
        };
        let purple = Rgb(160, 48, 240);
        let palette = Some((24, Palette(purple, purple)));
        let frame_at = |elapsed| state.render(now + elapsed, palette);

        let row_slots = ROWS
            .iter()
            .flat_map(|row| row.iter())
            .collect::<HashSet<_>>();
        let column_slots = COLUMNS
            .iter()
            .flat_map(|column| column.iter())
            .collect::<HashSet<_>>();
        assert_eq!(ROWS.iter().map(|row| row.len()).sum::<usize>(), 99);
        assert_eq!(row_slots, column_slots);
        let dark = [Rgb::BLACK; LED_COUNT];
        assert_eq!(state.render(now - Duration::from_millis(1), palette), dark);
        let levels = [
            [0.50, 0.0, 0.0, 0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [1.0, 0.75, 0.0, 0.0, 0.0, 0.0],
            [1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0, 0.50, 0.0, 0.0],
            [1.0, 1.0, 1.0, 1.0, 0.0, 0.0],
            [1.0, 1.0, 1.0, 1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0, 1.0, 1.0, 0.75],
            [1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        ];
        let mut previous = dark;
        for (second, levels) in levels.into_iter().enumerate() {
            let beat = Duration::from_secs(second as u64);
            let frame = frame_at(beat);
            for (row, level) in ROWS.iter().zip(levels) {
                let expected = Rgb::BLACK.mix(purple, level);
                assert!(row.iter().all(|&slot| frame[slot] == expected));
            }
            assert_ne!(frame, previous);
            assert_eq!(frame_at(beat + Duration::from_millis(999)), frame);
            previous = frame;
        }

        let zero = now + FINALIZATION_TIME;
        assert!(state.finishes_after_draft(zero - Duration::from_millis(100), true));
        assert!(!state.finishes_after_draft(now, false));
        let hold_ends = FINALIZATION_TIME + FINALIZATION_HOLD;
        let full = frame_at(FINALIZATION_TIME);
        assert_eq!(lit(full), 99);
        assert_eq!(frame_at(hold_ends), full);
        let dimmed = frame_at(hold_ends + FINALIZATION_FADE / 2);
        for row in ROWS {
            assert!(
                row.iter()
                    .all(|&slot| dimmed[slot].2 > 0 && dimmed[slot].2 < full[slot].2)
            );
        }
        assert!(state.active(now + hold_ends + FINALIZATION_FADE / 2, true));
        assert!(!state.active(now + hold_ends + FINALIZATION_FADE, true));
        assert_eq!(lit(frame_at(hold_ends + FINALIZATION_FADE)), 0);
    }

    #[test]
    fn champion_hover_recolors_remaining_keys_and_final_beats_flash_every_key() {
        let now = Instant::now();
        let total = Duration::from_secs(20);
        let timer = Timer::new(now, Duration::from_secs(15), total);
        let select = LobbyLighting::Select {
            timer,
            champion: Some(24),
            finalizing: false,
        };
        let palette = Palette::hex(0x711DFF, 0xB530F5);
        let colored = Some((24, palette));
        assert_eq!(select.render(now, Some((12, palette)))[0], WHITE.0);
        assert_eq!(select.render(now, colored)[0], palette.0);
        assert_eq!(
            lit(select.render(now, colored)),
            lit(select.render(now, None))
        );
        assert_eq!(select.render(now, colored)[109], Rgb::BLACK);

        for seconds in 5..=14 {
            let beat = now + Duration::from_secs(seconds);
            let flash = select.render(beat, colored);
            assert_eq!(lit(flash), 99);
            assert_eq!(flash[109], palette.1);
            let early_tail = select.render(beat + Duration::from_millis(300), colored);
            let late_tail = select.render(beat + Duration::from_millis(500), colored);
            assert_eq!(lit(early_tail), 99);
            assert_eq!(lit(late_tail), 99);
            assert!(flash[0].2 > early_tail[0].2 && early_tail[0].2 > late_tail[0].2);
            assert_eq!(
                lit(select.render(beat + Duration::from_millis(750), colored)),
                0
            );
        }
        assert_eq!(
            lit(select.render(now + Duration::from_secs(15), colored)),
            0
        );

        let next = LobbyLighting::Select {
            timer: Timer::new(now, total, total),
            champion: Some(24),
            finalizing: false,
        };
        assert_eq!(lit(next.render(now, colored)), 99);
    }
}
