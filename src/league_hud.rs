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

#[derive(Clone, Copy)]
struct IconSample {
    blue_percent: i32,
    white_percent: i32,
    corner_colors: [[u8; 3]; 4],
}

impl IconSample {
    fn shows_countdown(self) -> bool {
        self.blue_percent >= 42 && self.white_percent >= 3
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

#[derive(Clone, Copy, Default)]
struct Ability {
    active: bool,
    saw_countdown: bool,
    ready_icon: Option<IconSample>,
    ready_since: Option<(Duration, Instant)>,
}

impl Ability {
    fn observe(&mut self, icon: IconSample, now: Instant) {
        if icon.shows_countdown() {
            self.active |= self.saw_countdown;
            self.saw_countdown = true;
            self.ready_since = None;
            return;
        }
        self.saw_countdown = false;

        if !self.active {
            if icon.blue_percent < 30 || (icon.blue_percent < 42 && icon.white_percent <= 1) {
                self.ready_icon = Some(icon);
            }
            return;
        }

        // Confirm that the ready art returned, or that the blue cover cleared.
        // A momentary loss of the countdown digits never counts as a ready frame.
        let matches_ready = self.ready_icon.is_some_and(|ready| ready.matches(icon));
        let clear_cover = icon.blue_percent < 18 && icon.white_percent < 3;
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
            abilities: [Ability::default(); LEAGUE_CONTROL_COUNT],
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
        self.abilities = [Ability::default(); LEAGUE_CONTROL_COUNT];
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
                // The smaller HUD tiles sit to the right of the ability strip.
                // Positions and sizes follow the detected tile pitch, so a resize
                // or HUD scale change is handled by locating the strip again.
                4 => Region {
                    x: image.center_x + pitch,
                    y: self.bottom - pitch * 52 / 100,
                    half_width: pitch * 30 / 100,
                    half_height: pitch * 15 / 100,
                },
                5 => Region {
                    x: image.center_x + pitch * 175 / 100,
                    y: self.bottom - pitch * 52 / 100,
                    half_width: pitch * 30 / 100,
                    half_height: pitch * 15 / 100,
                },
                _ => Region {
                    x: image.center_x + pitch * 502 / 100,
                    y: self.bottom - pitch * 55 / 100,
                    half_width: pitch * 27 / 100,
                    half_height: pitch * 14 / 100,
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
        for py in y - half_height..=y + half_height {
            for px in x - half_width..=x + half_width {
                let [r, g, b] = image.rgb(px, py).map(i32::from);
                if r < 65 && (53..=175).contains(&b) && b - r >= 42 && g - r >= 10 {
                    blue += 1;
                }
                if r.min(g).min(b) >= 205 && r.max(g).max(b) - r.min(g).min(b) <= 30 {
                    white += 1;
                }
            }
        }

        let area = (2 * half_width + 1) * (2 * half_height + 1);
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
            corner_colors,
        })
    }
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
    fn only_a_blue_ability_tile_with_countdown_text_is_dimmed() {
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

        let layout = Layout::find(&image).expect("centered four-tile HUD");
        assert_eq!(
            layout
                .samples(&image)
                .map(|sample| sample.is_some_and(IconSample::shows_countdown)),
            [false, false, true, false, false, false, false]
        );
    }

    #[test]
    fn a_missed_frame_does_not_end_a_confirmed_cooldown() {
        let ready = IconSample {
            blue_percent: 2,
            white_percent: 4,
            corner_colors: [[200, 170, 120]; 4],
        };
        let countdown = IconSample {
            blue_percent: 85,
            white_percent: 7,
            corner_colors: [[12, 62, 115]; 4],
        };
        let covered_without_digits = IconSample {
            white_percent: 0,
            ..countdown
        };
        let started = Instant::now();
        let mut ability = Ability::default();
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
}
