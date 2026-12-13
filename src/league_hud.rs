use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, ClientToScreen, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetForegroundWindow, GetWindowTextW,
};

use crate::lighting::{LEAGUE_CONTROL_COUNT, LeagueCooldowns};

const SCAN_INTERVAL: Duration = Duration::from_millis(85);
const HUD_GRACE: Duration = Duration::from_secs(2);
const READY_CONFIRMATION: Duration = Duration::from_millis(420);
const NO_TIMER_CONFIRMATION: Duration = Duration::from_millis(1600);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    Ability,
    Spell,
    Trinket,
}

// The HUD order: Q W E R, then the two summoner spells, then the trinket.
const CONTROLS: [Control; LEAGUE_CONTROL_COUNT] = [
    Control::Ability,
    Control::Ability,
    Control::Ability,
    Control::Ability,
    Control::Spell,
    Control::Spell,
    Control::Trinket,
];

#[derive(Clone, Copy)]
struct IconSample {
    blue_percent: i32,
    white_percent: i32,
    digit_percent: i32,
    mean_luminance: i32,
    corner_colors: [[u8; 3]; 4],
}

impl IconSample {
    fn shows_countdown(self, control: Control, ready: Option<Self>) -> bool {
        match control {
            Control::Ability => self.blue_percent >= 42 && self.white_percent >= 3,
            Control::Spell | Control::Trinket => {
                // Spells and trinkets show no blue cover. Their icon darkens and
                // a countdown appears, so compare them with their ready look.
                let digits = self.digit_percent >= 2;
                let covered = self.blue_percent >= 25
                    || ready.map_or(self.mean_luminance <= 70, |ready| {
                        self.mean_luminance + 8 < ready.mean_luminance
                    });
                digits && covered
            }
        }
    }

    fn clear_of_cover(self, control: Control, ready: Option<Self>) -> bool {
        match control {
            Control::Ability => self.blue_percent < 18 && self.white_percent < 3,
            Control::Spell | Control::Trinket => {
                ready.is_none_or(|ready| self.mean_luminance + 4 >= ready.mean_luminance)
            }
        }
    }

    fn looks_ready(self, control: Control, ready: Option<Self>) -> bool {
        match control {
            Control::Ability => {
                self.blue_percent < 30 || (self.blue_percent < 42 && self.white_percent <= 1)
            }
            Control::Spell | Control::Trinket => {
                // Never replace a brighter ready look with a dark covered frame.
                ready.is_none_or(|ready| self.mean_luminance + 6 >= ready.mean_luminance)
            }
        }
    }

    fn matches(self, other: Self) -> bool {
        let difference: u32 = self
            .corner_colors
            .into_iter()
            .zip(other.corner_colors)
            .flat_map(|(left, right)| left.into_iter().zip(right))
            .map(|(left, right)| u32::from(left.abs_diff(right)))
            .sum();
        difference <= 12 * 12
    }
}

#[derive(Clone, Copy)]
struct Ability {
    control: Control,
    active: bool,
    saw_countdown: bool,
    ready_icon: Option<IconSample>,
    ready_since: Option<(Duration, Instant)>,
}

impl Ability {
    fn new(control: Control) -> Self {
        Self {
            control,
            active: false,
            saw_countdown: false,
            ready_icon: None,
            ready_since: None,
        }
    }

    fn observe(&mut self, icon: IconSample, now: Instant) {
        if icon.shows_countdown(self.control, self.ready_icon) {
            self.active |= self.saw_countdown;
            self.saw_countdown = true;
            self.ready_since = None;
            return;
        }
        self.saw_countdown = false;

        if !self.active {
            if icon.looks_ready(self.control, self.ready_icon) {
                self.ready_icon = Some(icon);
            }
            return;
        }

        // Confirm that the ready art returned, or that the cover cleared.
        // A momentary loss of the countdown digits never counts as a ready frame.
        let matches_ready = self.ready_icon.is_some_and(|ready| ready.matches(icon));
        let clear_cover = icon.clear_of_cover(self.control, self.ready_icon);
        let confirmation = if matches_ready || clear_cover {
            READY_CONFIRMATION
        } else if icon.white_percent < 1 && (self.ready_icon.is_none() || icon.blue_percent < 30) {
            // When opening the hub partway through a cooldown there may be no ready
            // reference. A sustained absence of digits lets naturally blue icons clear.
            NO_TIMER_CONFIRMATION
        } else {
            self.ready_since = None;
            return;
        };

        let since = match self.ready_since {
            Some((duration, since)) if duration == confirmation => since,
            _ => {
                self.ready_since = Some((confirmation, now));
                now
            }
        };
        if now.duration_since(since) >= confirmation {
            self.active = false;
            self.ready_icon = Some(icon);
            self.ready_since = None;
        }
    }

    fn missing_sample(&mut self) {
        self.saw_countdown = false;
        self.ready_since = None;
    }
}

pub struct Hud {
    last_scan: Instant,
    last_readable: Instant,
    abilities: [Ability; LEAGUE_CONTROL_COUNT],
    layout: Option<Layout>,
    dpi_set: bool,
}

impl Hud {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            last_scan: now,
            last_readable: now,
            abilities: CONTROLS.map(Ability::new),
            layout: None,
            dpi_set: false,
        }
    }

    pub fn poll(&mut self, in_league_match: bool) -> LeagueCooldowns {
        if !in_league_match {
            self.reset();
            return [false; LEAGUE_CONTROL_COUNT];
        }
        let now = Instant::now();
        if now.duration_since(self.last_scan) < SCAN_INTERVAL {
            return self.cooldowns();
        }
        self.last_scan = now;
        if !self.dpi_set {
            // Match screen coordinates to the desktop pixels on high-DPI displays.
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            self.dpi_set = true;
        }

        if let Some(image) = capture_hud() {
            self.layout = self
                .layout
                .filter(|layout| layout.score(&image) >= 16)
                .or_else(|| Layout::find(&image));
            if let Some(layout) = self.layout {
                self.last_readable = now;
                for (ability, sample) in self.abilities.iter_mut().zip(layout.samples(&image)) {
                    if let Some(sample) = sample {
                        ability.observe(sample, now);
                    } else {
                        ability.missing_sample();
                    }
                }
                return self.cooldowns();
            }
        }

        if now.duration_since(self.last_readable) >= HUD_GRACE {
            self.reset();
        } else {
            for ability in &mut self.abilities {
                ability.missing_sample();
            }
        }
        self.cooldowns()
    }

    fn cooldowns(&self) -> LeagueCooldowns {
        self.abilities.map(|ability| ability.active)
    }

    pub fn reset(&mut self) {
        self.abilities = CONTROLS.map(Ability::new);
        self.layout = None;
    }
}

struct HudImage {
    pixels: Vec<[u8; 4]>,
    width: i32,
    height: i32,
    game_height: i32,
    center_x: i32,
}

impl HudImage {
    fn rgb(&self, x: i32, y: i32) -> [u8; 3] {
        let [b, g, r, _] = self.pixels[(y * self.width + x) as usize];
        [r, g, b]
    }
}

fn capture_hud() -> Option<HudImage> {
    // Only the visible HUD strip of the foreground League game is copied.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return None;
        }
        let mut title = [0_u16; 96];
        let len = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) as usize;
        if String::from_utf16_lossy(&title[..len]) != "League of Legends (TM) Client" {
            return None;
        }

        let mut rect = RECT::default();
        let mut origin = POINT::default();
        if GetClientRect(window, &mut rect) == 0 || ClientToScreen(window, &mut origin) == 0 {
            return None;
        }
        let game_height = rect.bottom;
        if !(600..=4320).contains(&game_height) {
            return None;
        }

        let left = (rect.right / 2 - game_height * 32 / 100).max(0);
        let right = (rect.right / 2 + game_height * 48 / 100).min(rect.right);
        let width = right - left;
        let height = game_height / 5;
        let top = game_height - height;
        let pixels = copy_pixels(origin.x + left, origin.y + top, width, height)?;
        if GetForegroundWindow() != window {
            return None;
        }
        Some(HudImage {
            pixels,
            width,
            height,
            game_height,
            center_x: rect.right / 2 - left,
        })
    }
}

// The desktop DC, memory DC, and bitmap are released before returning the copy.
unsafe fn copy_pixels(x: i32, y: i32, width: i32, height: i32) -> Option<Vec<[u8; 4]>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let memory = CreateCompatibleDC(screen);
        if memory.is_null() {
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }

        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            memory,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        let mut output = None;
        if !bitmap.is_null() {
            let previous = SelectObject(memory, bitmap);
            if !previous.is_null() && !bits.is_null() {
                if BitBlt(memory, 0, 0, width, height, screen, x, y, SRCCOPY) != 0 {
                    GdiFlush();
                    output = Some(
                        std::slice::from_raw_parts(bits.cast(), (width * height) as usize).to_vec(),
                    );
                }
                SelectObject(memory, previous);
            }
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        output
    }
}

#[derive(Clone, Copy)]
struct Layout {
    right: i32,
    bottom: i32,
    pitch: i32,
}

impl Layout {
    fn find(image: &HudImage) -> Option<Self> {
        let mut best = None;
        let mut best_score = 16;
        let mut best_alignment = i32::MAX;
        let horizontal = (image.game_height / 215).max(3);
        let search_step = (image.game_height / 1100).max(1) as usize;
        for pitch in
            (image.game_height * 34 / 1000..=image.game_height * 83 / 1000).step_by(search_step)
        {
            let nominal_bottom = image.height - pitch * 111 / 100;
            let vertical = (pitch / 9).max(3);
            for bottom in
                (nominal_bottom - vertical..=nominal_bottom + vertical).step_by(search_step)
            {
                for right in
                    (image.center_x - horizontal..=image.center_x + horizontal).step_by(search_step)
                {
                    let candidate = Self {
                        right,
                        bottom,
                        pitch,
                    };
                    let score = candidate.score(image);
                    let alignment = ((image.height - bottom) * 100 - pitch * 111).abs()
                        + (right - (image.center_x - pitch * 3 / 100)).abs() * 30;
                    if score > best_score
                        || (score == best_score && score > 16 && alignment < best_alignment)
                    {
                        best_score = score;
                        best_alignment = alignment;
                        best = Some(candidate);
                    }
                }
            }
        }
        best
    }

    fn score(self, image: &HudImage) -> u8 {
        let pitch = self.pitch;
        let top = self.bottom - pitch * 87 / 100;
        if self.right - pitch * 4 < 0
            || self.right + pitch / 2 >= image.width
            || top < 3
            || self.bottom + 4 >= image.height
        {
            return 0;
        }
        let mut score = 0;
        for offset in 0..4 {
            let center = self.right - offset * pitch;
            let mut bottom_matches = 0;
            for relative in [-2, -1, 0, 1, 2] {
                let x = center + relative * pitch / 8;
                let below = image.rgb(x, self.bottom + 2);
                let border = luminance(image.rgb(x, self.bottom))
                    .max(luminance(image.rgb(x, self.bottom - 1)));
                if hud_background(below) && border >= luminance(below) + 12 {
                    bottom_matches += 1;
                }

                let above = image.rgb(x, top - 2);
                let upper_border =
                    luminance(image.rgb(x, top)).max(luminance(image.rgb(x, top + 1)));
                if hud_background(above) && upper_border >= luminance(above) + 12 {
                    score += 1;
                }
            }

            // All four consecutive ability tiles must line up.
            if bottom_matches < 3 {
                return 0;
            }
            score += bottom_matches;
        }
        score
    }

    fn samples(self, image: &HudImage) -> [Option<IconSample>; LEAGUE_CONTROL_COUNT] {
        let pitch = self.pitch;
        std::array::from_fn(|index| {
            let region = match index {
                0..=3 => Region {
                    x: self.right - (3 - index as i32) * pitch,
                    y: self.bottom - pitch * 43 / 100,
                    half_width: pitch * 28 / 100,
                    half_height: pitch * 23 / 100,
                },
                // Summoner spells and the trinket follow the ability strip.
                // Their offsets and sizes scale with the detected tile pitch,
                // so a resize or HUD scale change keeps them aligned.
                4 => Region {
                    x: self.right + pitch * 98 / 100,
                    y: self.bottom - pitch * 59 / 100,
                    half_width: pitch * 33 / 100,
                    half_height: pitch * 30 / 100,
                },
                5 => Region {
                    x: self.right + pitch * 172 / 100,
                    y: self.bottom - pitch * 59 / 100,
                    half_width: pitch * 33 / 100,
                    half_height: pitch * 30 / 100,
                },
                _ => Region {
                    x: self.right + pitch * 488 / 100,
                    y: self.bottom - pitch * 64 / 100,
                    half_width: pitch * 25 / 100,
                    half_height: pitch * 22 / 100,
                },
            };
            region.sample(image, (pitch / 22).max(1))
        })
    }
}

struct Region {
    x: i32,
    y: i32,
    half_width: i32,
    half_height: i32,
}

impl Region {
    fn sample(self, image: &HudImage, radius: i32) -> Option<IconSample> {
        let Self {
            x,
            y,
            half_width,
            half_height,
        } = self;
        if x - half_width - radius < 0
            || x + half_width + radius >= image.width
            || y - half_height - radius < 0
            || y + half_height + radius >= image.height
        {
            return None;
        }
        let mut blue = 0;
        let mut white = 0;
        let mut digits = 0;
        let mut sum_luminance = 0_u64;
        let digit_half_width = half_width * 4 / 5;
        let digit_half_height = half_height * 4 / 5;
        for py in y - half_height..=y + half_height {
            for px in x - half_width..=x + half_width {
                let rgb = image.rgb(px, py);
                let [r, g, b] = rgb.map(i32::from);
                sum_luminance += u64::from(luminance(rgb));
                if r < 65 && (53..=175).contains(&b) && b - r >= 42 && g - r >= 10 {
                    blue += 1;
                }
                if is_white([r, g, b]) {
                    white += 1;
                    if (px - x).abs() <= digit_half_width && (py - y).abs() <= digit_half_height {
                        digits += 1;
                    }
                }
            }
        }

        let area = (2 * half_width + 1) * (2 * half_height + 1);
        let digit_area = (2 * digit_half_width + 1) * (2 * digit_half_height + 1);
        let corner_colors = [
            (-half_width, -half_height),
            (half_width, -half_height),
            (-half_width, half_height),
            (half_width, half_height),
        ]
        .map(|(dx, dy)| {
            let mut channels = [0_u32; 3];
            for py in y + dy - radius..=y + dy + radius {
                for px in x + dx - radius..=x + dx + radius {
                    for (sum, channel) in channels.iter_mut().zip(image.rgb(px, py)) {
                        *sum += u32::from(channel);
                    }
                }
            }
            channels.map(|sum| (sum / (2 * radius + 1).pow(2) as u32) as u8)
        });
        Some(IconSample {
            blue_percent: blue * 100 / area,
            white_percent: white * 100 / area,
            digit_percent: digits * 100 / digit_area,
            mean_luminance: (sum_luminance / area as u64) as i32,
            corner_colors,
        })
    }
}

fn is_white([r, g, b]: [i32; 3]) -> bool {
    r.min(g).min(b) >= 205 && r.max(g).max(b) - r.min(g).min(b) <= 30
}

fn hud_background([r, g, b]: [u8; 3]) -> bool {
    r <= 35 && (14..=48).contains(&g) && (12..=44).contains(&b) && g >= r
}

fn luminance([r, g, b]: [u8; 3]) -> u16 {
    (u16::from(r) + 2 * u16::from(g) + u16::from(b)) / 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hud_control_that_shows_a_countdown_is_detected() {
        let mut image = HudImage {
            pixels: vec![[24, 28, 11, 0]; 614 * 184],
            width: 614,
            height: 184,
            game_height: 1080,
            center_x: 307,
        };

        let mut fill = |x: i32, y: i32, width: i32, height: i32, pixel| {
            for row in y..y + height {
                let start = (row * image.width + x) as usize;
                image.pixels[start..start + width as usize].fill(pixel);
            }
        };
        for left in [106, 164, 222, 280] {
            fill(left, 69, 51, 51, [87, 87, 82, 0]);
            fill(left + 1, 70, 49, 49, [50, 45, 110, 0]);
        }
        fill(223, 70, 49, 49, [113, 70, 15, 0]);
        fill(281, 70, 49, 49, [113, 70, 15, 0]);
        fill(241, 90, 3, 15, [250, 250, 250, 0]);
        fill(249, 90, 3, 15, [250, 250, 250, 0]);

        // The two summoner spells and the trinket have a dark cover and digits.
        for left in [340, 386] {
            fill(left, 70, 49, 49, [46, 22, 18, 0]);
        }
        for left in [362, 368, 405, 411] {
            fill(left, 80, 4, 13, [250, 250, 250, 0]);
        }
        fill(570, 64, 38, 38, [46, 22, 18, 0]);
        for left in [584, 591] {
            fill(left, 76, 4, 15, [250, 250, 250, 0]);
        }

        let layout = Layout::find(&image).expect("centered four-tile HUD");
        let samples = layout.samples(&image);
        let shown: Vec<bool> = samples
            .iter()
            .enumerate()
            .map(|(index, sample)| {
                sample.is_some_and(|sample| sample.shows_countdown(CONTROLS[index], None))
            })
            .collect();
        assert_eq!(shown, [false, false, true, false, true, true, true]);
    }

    #[test]
    fn a_missed_frame_does_not_end_a_confirmed_cooldown() {
        let ready = IconSample {
            blue_percent: 2,
            white_percent: 4,
            digit_percent: 0,
            mean_luminance: 160,
            corner_colors: [[200, 170, 120]; 4],
        };
        let countdown = IconSample {
            blue_percent: 85,
            white_percent: 7,
            digit_percent: 6,
            mean_luminance: 60,
            corner_colors: [[12, 62, 115]; 4],
        };
        let covered_without_digits = IconSample {
            white_percent: 0,
            ..countdown
        };
        let started = Instant::now();
        let mut ability = Ability::new(Control::Ability);
        ability.observe(ready, started);
        ability.observe(countdown, started + SCAN_INTERVAL);
        ability.observe(countdown, started + SCAN_INTERVAL * 2);
        assert!(ability.active);

        ability.observe(covered_without_digits, started + SCAN_INTERVAL * 3);
        ability.missing_sample();
        ability.observe(ready, started + SCAN_INTERVAL * 5);
        ability.observe(countdown, started + SCAN_INTERVAL * 6);
        assert!(ability.active);

        let gap = started + Duration::from_secs(3);
        ability.observe(covered_without_digits, gap);
        ability.observe(covered_without_digits, gap + Duration::from_secs(2));
        assert!(ability.active);
        ability.observe(countdown, gap + Duration::from_secs(3));
        assert!(ability.active);

        let ready_at = started + Duration::from_secs(8);
        ability.observe(ready, ready_at);
        ability.observe(
            ready,
            ready_at + READY_CONFIRMATION - Duration::from_millis(1),
        );
        assert!(ability.active);
        ability.observe(ready, ready_at + READY_CONFIRMATION);
        assert!(!ability.active);
    }

    #[test]
    fn spells_and_trinkets_compare_their_cover_with_the_ready_look() {
        let ready = IconSample {
            blue_percent: 0,
            white_percent: 2,
            // Teleport's ready art has large bright marks in the center.
            digit_percent: 16,
            mean_luminance: 124,
            corner_colors: [[180, 140, 70]; 4],
        };
        let covered = IconSample {
            blue_percent: 0,
            white_percent: 5,
            digit_percent: 6,
            mean_luminance: 49,
            corner_colors: [[14, 22, 44]; 4],
        };
        assert!(!ready.shows_countdown(Control::Spell, None));
        assert!(!ready.shows_countdown(Control::Spell, Some(ready)));
        assert!(covered.shows_countdown(Control::Spell, Some(ready)));
        assert!(covered.shows_countdown(Control::Trinket, Some(ready)));
        assert!(!covered.clear_of_cover(Control::Spell, Some(ready)));
        assert!(ready.clear_of_cover(Control::Spell, Some(ready)));

        let dark_ready = IconSample {
            white_percent: 0,
            digit_percent: 0,
            mean_luminance: 53,
            ..ready
        };
        assert!(!dark_ready.shows_countdown(Control::Trinket, None));
        assert!(covered.shows_countdown(Control::Trinket, None));

        // A dark frame without digits must not replace the ready look.
        let covered_without_digits = IconSample {
            white_percent: 0,
            digit_percent: 0,
            ..covered
        };
        let started = Instant::now();
        let mut spell = Ability::new(Control::Spell);
        spell.observe(ready, started);
        spell.observe(covered_without_digits, started + SCAN_INTERVAL);
        assert_eq!(
            spell.ready_icon.map(|icon| icon.mean_luminance),
            Some(ready.mean_luminance)
        );
        spell.observe(covered, started + SCAN_INTERVAL * 2);
        spell.observe(covered, started + SCAN_INTERVAL * 3);
        assert!(spell.active);
    }
}
