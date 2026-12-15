use eframe::egui::{
    self, Align, Button, Color32, FontFamily, FontId, Frame, Id, Key, Layout, Margin, Modifiers,
    Panel, RichText, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, vec2,
};

use crate::keyboard::Connection;
use crate::lighting::{self, Rgb};
use crate::live::{Engine, LiveStatus, MAX_CYCLE_SPEED, MIN_CYCLE_SPEED};

use super::{Appearance, Hub, Page, keyboard_view, settings::AudioColors};

#[derive(Clone, Copy)]
struct StudioColors {
    background: Color32,
    chrome: Color32,
    surface: Color32,
    input: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    accent_wash: Color32,
    on_accent: Color32,
    hover: Color32,
    warning: Color32,
}

impl StudioColors {
    const DARK: Self = Self {
        background: Color32::from_rgb(19, 20, 22),
        chrome: Color32::from_rgb(24, 25, 28),
        surface: Color32::from_rgb(27, 29, 32),
        input: Color32::from_rgb(35, 37, 41),
        border: Color32::from_rgb(57, 61, 66),
        text: Color32::from_rgb(245, 246, 239),
        muted: Color32::from_rgb(172, 178, 174),
        accent: Color32::from_rgb(194, 239, 123),
        accent_wash: Color32::from_rgb(47, 59, 35),
        on_accent: Color32::from_rgb(23, 33, 14),
        hover: Color32::from_rgb(44, 48, 51),
        warning: Color32::from_rgb(247, 195, 122),
    };

    const LIGHT: Self = Self {
        background: Color32::from_rgb(245, 245, 238),
        chrome: Color32::from_rgb(252, 252, 247),
        surface: Color32::from_rgb(251, 251, 246),
        input: Color32::from_rgb(232, 235, 225),
        border: Color32::from_rgb(202, 208, 194),
        text: Color32::from_rgb(34, 40, 31),
        muted: Color32::from_rgb(80, 88, 76),
        accent: Color32::from_rgb(57, 90, 32),
        accent_wash: Color32::from_rgb(223, 233, 204),
        on_accent: Color32::from_rgb(253, 255, 246),
        hover: Color32::from_rgb(224, 230, 216),
        warning: Color32::from_rgb(135, 75, 18),
    };

    fn at(light: f32) -> Self {
        let blend = |dark: Color32, bright| dark.lerp_to_gamma(bright, light);
        let dark = Self::DARK;
        let bright = Self::LIGHT;
        Self {
            background: blend(dark.background, bright.background),
            chrome: blend(dark.chrome, bright.chrome),
            surface: blend(dark.surface, bright.surface),
            input: blend(dark.input, bright.input),
            border: blend(dark.border, bright.border),
            text: blend(dark.text, bright.text),
            muted: blend(dark.muted, bright.muted),
            accent: blend(dark.accent, bright.accent),
            accent_wash: blend(dark.accent_wash, bright.accent_wash),
            on_accent: blend(dark.on_accent, bright.on_accent),
            hover: blend(dark.hover, bright.hover),
            warning: blend(dark.warning, bright.warning),
        }
    }
}

fn theme_mix(ctx: &egui::Context) -> f32 {
    ctx.data(|data| data.get_temp::<f32>(Id::unique("studio theme mix")))
        .unwrap_or_default()
}

fn colors(ui: &Ui) -> StudioColors {
    StudioColors::at(theme_mix(ui.ctx()))
}

pub(super) fn style(ctx: &egui::Context, appearance: Appearance) {
    let mix = ctx.animate_bool_with_time_and_easing(
        Id::unique("studio theme fade"),
        appearance == Appearance::Light,
        0.34,
        egui::emath::easing::cubic_in_out,
    );
    let changed = ctx.data_mut(|data| {
        let id = Id::unique("studio theme mix");
        let changed = data.get_temp::<f32>(id) != Some(mix);
        if changed {
            data.insert_temp(id, mix);
        }
        changed
    });
    if !changed {
        return;
    }

    let theme = if mix <= 0.0 {
        egui::Theme::Dark
    } else if mix >= 1.0 {
        egui::Theme::Light
    } else {
        // Keep native window chrome stable until the custom colors finish fading.
        ctx.theme()
    };
    let c = StudioColors::at(mix);
    ctx.style_mut_of(theme, |style| {
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(15.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.0));
        style.spacing.item_spacing = vec2(10.0, 9.0);
        style.spacing.button_padding = vec2(13.0, 8.0);
        style.visuals.override_text_color = Some(c.text);
        style.visuals.panel_fill = c.background;
        style.visuals.window_fill = c.surface;
        style.visuals.window_stroke = Stroke::new(1.0, c.border);
        style.visuals.extreme_bg_color = c.input;
        style.visuals.selection.bg_fill = c.accent_wash;
        style.visuals.selection.stroke = Stroke::new(1.0, c.accent);
        style.visuals.widgets.noninteractive.bg_stroke.color = c.border;
        style.visuals.widgets.noninteractive.fg_stroke.color = c.muted;
        style.visuals.widgets.inactive.bg_fill = c.input;
        style.visuals.widgets.inactive.weak_bg_fill = c.input;
        style.visuals.widgets.hovered.bg_fill = c.hover;
        style.visuals.widgets.hovered.weak_bg_fill = c.hover;
        style.visuals.widgets.active.bg_fill = c.accent_wash;
        style.visuals.widgets.active.weak_bg_fill = c.accent_wash;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, c.accent);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            widget.corner_radius = 7.into();
            widget.fg_stroke.color = c.text;
        }
    });
    ctx.set_theme(theme);
}

impl Hub {
    pub(super) fn draw(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let status = self.engine.status();
        self.connected_once |= status.device.connected();

        Panel::top("app_header")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(c.chrome)
                    .inner_margin(Margin::symmetric(24, 11)),
            )
            .show(ui, |ui| self.header(ui, &status));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(c.background)
                    .inner_margin(Margin::same(24)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            let width = ui.available_width().min(980.0);
                            ui.allocate_ui_with_layout(
                                vec2(width, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_max_width(width);
                                    match self.page {
                                        Page::Device => self.device_page(ui, &status),
                                        Page::Audio => self.audio_page(ui, &status),
                                        Page::Settings => self.settings_page(ui),
                                    }
                                    if let Some((text, error)) = &self.notice {
                                        ui.add_space(8.0);
                                        notice(ui, text, if *error { c.warning } else { c.accent });
                                    }
                                },
                            );
                        });
                    });
            });
    }

    fn header(&mut self, ui: &mut Ui, status: &LiveStatus) {
        let c = colors(ui);
        ui.horizontal(|ui| {
            let (logo, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            ui.painter().rect_filled(logo, 6, c.accent_wash);
            draw_mark(ui, logo, c.accent);
            ui.label(RichText::new("AULA Hub").size(18.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tray_button(ui) {
                    self.hide(ui.ctx());
                }
                connection_icon(ui, status.device.connection);
                if let Some(appearance) = theme_toggle(ui, self.appearance) {
                    self.set_appearance(ui.ctx(), appearance);
                }
            });
        });
        ui.add_space(6.0);
        ui.separator();
        ui.horizontal(|ui| {
            for (page, label, width, enabled) in [
                (Page::Device, "Device", 80.0, true),
                (Page::Audio, "Desktop audio", 126.0, self.connected_once),
                (Page::Settings, "Settings", 80.0, self.connected_once),
            ] {
                let selected = self.page == page;
                let response = ui
                    .add_enabled_ui(enabled, |ui| {
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, label)
                        });
                        let fill = if selected {
                            c.accent_wash
                        } else if enabled && response.hovered() {
                            c.hover
                        } else {
                            c.chrome
                        };
                        ui.painter().rect_filled(rect, 7, fill);
                        if response.has_focus() {
                            ui.painter().rect_stroke(
                                rect,
                                7,
                                Stroke::new(1.0, c.accent),
                                StrokeKind::Inside,
                            );
                        }
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            FontId::proportional(15.0),
                            if selected { c.accent } else { c.text },
                        );
                        response
                    })
                    .inner;
                if response.clicked() && !selected {
                    self.engine.stop_audio_preview();
                    self.page = page;
                    self.notice = None;
                }
                if !enabled {
                    response.on_disabled_hover_text("Connect the keyboard to unlock this page.");
                }
            }
        });
    }

    fn device_page(&mut self, ui: &mut Ui, status: &LiveStatus) {
        let c = colors(ui);
        heading(ui, "AULA F99 Pro", connection_detail(status));
        Frame::new()
            .fill(c.input)
            .stroke(Stroke::new(1.0, c.border))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(18, 17))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.vertical_centered(|ui| keyboard_view::draw(ui, &status.frame, false));
            });

        ui.add_space(10.0);
        ui.columns(3, |columns| {
            metric(&mut columns[0], "Lighting mode", &status.scene);
            metric(&mut columns[1], "Playback device", &status.audio);
            columns[2].with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(self.connected_once, Button::new("Edit audio colors"))
                    .clicked()
                {
                    self.page = Page::Audio;
                    self.notice = None;
                }
            });
        });
        if !status.device.connected() {
            let hint = if status.device.connection == Connection::ReceiverOnly {
                "Wake the keyboard and set its switch to 2.4 GHz, or connect it with a USB data cable."
            } else {
                "Connect the USB data cable or plug in the 2.4 GHz receiver. The hub will connect automatically."
            };
            ui.add_space(10.0);
            notice(ui, hint, c.muted);
        }

        if let Some(error) = &status.error {
            ui.add_space(8.0);
            notice(ui, error, c.warning);
            if ui.button("Start lighting again").clicked() {
                match Engine::start(self.saved.desktop_palette()) {
                    Ok(engine) => self.engine = engine,
                    Err(error) => {
                        self.notice = Some((format!("Could not start lighting. {error}"), true))
                    }
                }
            }
        }
    }

    fn audio_page(&mut self, ui: &mut Ui, status: &LiveStatus) {
        let c = colors(ui);
        ui.label(RichText::new("Desktop audio").size(35.0).strong());
        ui.add_space(4.0);
        if status.scene != "Desktop audio" {
            notice(
                ui,
                "Game lighting is active. Your desktop colors will take effect when it ends.",
                c.muted,
            );
            ui.add_space(5.0);
        }
        let previous_draft = self.draft;
        let mut valid = true;
        card(ui, |ui| {
            ui.columns(2, |columns| {
                let controls = &mut columns[1];
                controls.label(RichText::new("Color mode").color(c.muted));
                audio_color_mode(controls, &mut self.draft.random);
                controls.add_space(8.0);
                let palette = if self.draft.random {
                    let label = controls.label(RichText::new("Fade speed").color(c.muted));
                    controls.spacing_mut().slider_width = 164.0;
                    controls
                        .add(
                            egui::Slider::new(
                                &mut self.draft.cycle_speed,
                                MIN_CYCLE_SPEED..=MAX_CYCLE_SPEED,
                            )
                            .step_by(5.0)
                            .suffix("%"),
                        )
                        .labelled_by(label.id);
                    controls
                        .ctx()
                        .request_repaint_after(crate::preview::FRAME_INTERVAL);
                    if self.visible {
                        self.engine.preview_audio_cycle(self.draft.cycle_speed)
                    } else {
                        self.draft.palette()
                    }
                } else {
                    self.engine.stop_audio_preview();
                    let bottom = edit_color(controls, "Bottom of bars", &mut self.draft.bottom);
                    let top = edit_color(controls, "Top of bars", &mut self.draft.top);
                    valid = bottom && top;
                    self.draft.palette()
                };
                let frame =
                    lighting::compose_with_audio_palette([1.0, 0.56, 0.76, 0.38], None, palette);
                columns[0].vertical_centered(|ui| {
                    keyboard_view::draw(ui, &frame, true);
                    ui.label(RichText::new("Numpad preview").size(12.0).color(c.muted));
                });
            });
        });
        ui.add_space(4.0);
        if self.draft != previous_draft || !valid {
            self.notice = None;
        }
        let has_changes = self.draft != self.saved || !valid;
        ui.horizontal_wrapped(|ui| {
            let save = Button::new(RichText::new("Apply").strong().color(c.on_accent))
                .fill(c.accent)
                .min_size(vec2(112.0, 35.0));
            let shortcut = ui
                .ctx()
                .input_mut(|input| input.consume_key(Modifiers::CTRL, Key::S));
            let can_save = has_changes && valid;
            let clicked = ui
                .add_enabled(can_save, save)
                .on_hover_text("Ctrl+S")
                .clicked();
            if can_save && (clicked || shortcut) {
                self.save_audio_colors();
            }
            if ui
                .add_enabled(has_changes, Button::new("Discard changes"))
                .clicked()
            {
                self.reset_color_draft(ui, self.saved);
            }
            if ui
                .add_enabled(
                    self.draft != AudioColors::default() || !valid,
                    Button::new("Restore defaults"),
                )
                .clicked()
            {
                self.reset_color_draft(ui, AudioColors::default());
            }
            if has_changes && valid && self.draft != self.saved {
                ui.label(RichText::new("Unsaved changes").size(13.0).color(c.warning));
            }
        });
    }

    fn reset_color_draft(&mut self, ui: &Ui, colors: AudioColors) {
        self.engine.stop_audio_preview();
        self.draft = colors;
        self.notice = None;
        ui.ctx().data_mut(|data| {
            data.remove::<HexField>(hex_id("Bottom of bars"));
            data.remove::<HexField>(hex_id("Top of bars"));
        });
    }

    fn settings_page(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        heading(ui, "Settings", "Windows startup and system tray");
        card(ui, |ui| {
            caption(ui, "Windows startup");
            ui.spacing_mut().icon_width = 18.0;
            let mut enabled = self.start_enabled;
            if ui.checkbox(&mut enabled, "Run when I sign in").changed() {
                self.set_startup(enabled);
            }
            ui.label(
                RichText::new("Starts in the system tray with the window closed.").color(c.muted),
            );
        });
        ui.add_space(8.0);
        card(ui, |ui| {
            caption(ui, "System tray");
            ui.label(RichText::new("Closing this window keeps lighting running. Click the tray icon to reopen it, or choose Quit AULA Hub from its menu.").color(c.muted));
        });
    }
}

fn heading(ui: &mut Ui, title: &str, description: &str) {
    let c = colors(ui);
    ui.label(RichText::new(title).size(35.0).strong());
    ui.label(RichText::new(description).size(15.0).color(c.muted));
    ui.add_space(15.0);
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(19.0).strong());
}

fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let c = colors(ui);
    Frame::new()
        .fill(c.surface)
        .stroke(Stroke::new(1.0, c.border))
        .corner_radius(12)
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            content(ui);
        });
}

fn notice(ui: &mut Ui, message: &str, tint: Color32) {
    let c = colors(ui);
    Frame::new()
        .fill(c.input)
        .stroke(Stroke::new(1.0, c.border))
        .corner_radius(8)
        .inner_margin(Margin::same(11))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(message).size(14.0).color(tint));
        });
}

fn header_icon(ui: &mut Ui, label: &str, sense: Sense) -> egui::Response {
    let c = colors(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(35.0, 32.0), sense);
    let clickable = sense.senses_click();
    let fill = if response.is_pointer_button_down_on() {
        c.accent_wash
    } else if clickable && response.hovered() {
        c.hover
    } else {
        c.input
    };
    let border = if response.has_focus() {
        c.accent
    } else {
        c.border
    };
    ui.painter()
        .rect(rect, 7, fill, Stroke::new(1.0, border), StrokeKind::Inside);
    let role = if clickable {
        egui::Role::Button
    } else {
        egui::Role::Label
    };
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, label));
    response.on_hover_text(label)
}

fn connection_icon(ui: &mut Ui, connection: Connection) {
    let c = colors(ui);
    let (label, color) = match connection {
        Connection::Wired => ("Wired USB connected", c.accent),
        Connection::Receiver => ("2.4 GHz connected", c.accent),
        Connection::ReceiverOnly => ("2.4 GHz receiver detected. Waiting for keyboard", c.warning),
        Connection::Absent => ("Waiting for keyboard", c.warning),
    };
    let center = header_icon(ui, label, Sense::hover()).rect.center();
    let painter = ui.painter();
    let stroke = Stroke::new(1.5, color);
    let point = |x, y| center + vec2(x, y);
    if connection == Connection::Wired {
        // USB plug and cable.
        let plug = egui::Rect::from_min_max(point(-4.5, -4.5), point(4.5, 1.5));
        painter.rect_stroke(plug, 1, stroke, StrokeKind::Middle);
        for x in [-2.0, 2.0] {
            painter.line_segment([point(x, -4.5), point(x, -7.5)], stroke);
        }
        painter.line_segment([point(0.0, 1.5), point(0.0, 7.5)], stroke);
    } else {
        // Radio arcs share their origin with the signal dot.
        for radius in [4.0, 7.5, 11.0] {
            let arc = (0..=8)
                .map(|step| {
                    let angle = (step as f32 - 4.0) * 0.18;
                    point(angle.sin() * radius, 5.0 - angle.cos() * radius)
                })
                .collect();
            painter.add(egui::Shape::line(arc, stroke));
        }
        painter.circle_filled(point(0.0, 5.0), 1.25, color);
        if connection == Connection::Absent {
            let slash = [point(-7.0, -7.0), point(7.0, 7.0)];
            painter.line_segment(slash, Stroke::new(4.0, c.input));
            painter.line_segment(slash, stroke);
        }
    }
}

fn tray_button(ui: &mut Ui) -> bool {
    let response = header_icon(ui, "Minimize to tray", Sense::click());
    let center = response.rect.center();
    let window = egui::Rect::from_center_size(center, vec2(16.0, 13.0));
    let stroke = Stroke::new(1.5, colors(ui).accent);
    ui.painter()
        .rect_stroke(window, 2, stroke, StrokeKind::Inside);
    ui.painter()
        .line_segment([center + vec2(-3.5, 1.0), center + vec2(3.5, 1.0)], stroke);
    response.clicked()
}

fn metric(ui: &mut Ui, title: &str, value: &str) {
    let c = colors(ui);
    ui.label(RichText::new(title).size(13.0).color(c.muted));
    ui.label(RichText::new(value).size(15.0).strong());
}

fn connection_detail(status: &LiveStatus) -> &str {
    match status.device.connection {
        Connection::Wired => "Wired USB",
        Connection::Receiver => "2.4 GHz wireless",
        _ => &status.device.detail,
    }
}

fn theme_toggle(ui: &mut Ui, current: Appearance) -> Option<Appearance> {
    let (next, tooltip) = match current {
        Appearance::Dark => (Appearance::Light, "Switch to light mode"),
        Appearance::Light => (Appearance::Dark, "Switch to dark mode"),
    };
    let response = header_icon(ui, tooltip, Sense::click());

    let center = response.rect.center();
    let mix = theme_mix(ui.ctx());
    let color = colors(ui).accent;
    let sun_opacity = 1.0 - mix;
    if sun_opacity > 0.0 {
        let stroke = Stroke::new(1.5, color.gamma_multiply(sun_opacity));
        let scale = 0.78 + 0.22 * sun_opacity;
        ui.painter().circle_stroke(center, 4.0 * scale, stroke);
        for index in 0..8 {
            let angle = (index as f32 + mix * 0.65) * std::f32::consts::FRAC_PI_4;
            let direction = vec2(angle.cos(), angle.sin()) * scale;
            ui.painter()
                .line_segment([center + direction * 6.5, center + direction * 8.4], stroke);
        }
    }
    if mix > 0.0 {
        use egui::epaint::CubicBezierShape;

        let stroke = Stroke::new(1.5, color.gamma_multiply(mix));
        let scale = 0.78 + 0.22 * mix;
        let rotation = egui::emath::Rot2::from_angle(0.45 * (1.0 - mix));
        let point = |x, y| center + rotation * (vec2(x, y) * scale);
        let top = point(0.4, -7.7);
        let tip = point(7.8, 3.1);
        for points in [
            [top, point(-9.4, -8.2), point(-11.0, 8.0), tip],
            [tip, point(0.1, 5.5), point(-3.8, -1.7), top],
        ] {
            ui.painter().add(CubicBezierShape::from_points_stroke(
                points,
                false,
                Color32::TRANSPARENT,
                stroke,
            ));
        }
    }

    response.clicked().then_some(next)
}

fn draw_mark(ui: &Ui, rect: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.35, color);
    let center = rect.center();
    let bezel = egui::Rect::from_center_size(center, vec2(17.0, 12.0));
    ui.painter()
        .rect_stroke(bezel, 2, stroke, StrokeKind::Inside);
    for x in [-5.0, 0.0, 5.0] {
        ui.painter()
            .circle_filled(center + vec2(x, -2.0), 0.9, color);
    }
    ui.painter()
        .line_segment([center + vec2(-4.0, 2.4), center + vec2(4.0, 2.4)], stroke);
}

#[derive(Clone)]
struct HexField {
    text: String,
    tracked: [u8; 3],
}

impl HexField {
    fn new(rgb: [u8; 3]) -> Self {
        Self {
            text: format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]),
            tracked: rgb,
        }
    }
}

fn hex_id(name: &str) -> Id {
    Id::unique(("audio color", name))
}

fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let Rgb(red, green, blue) = Rgb::hex(value);
    Some([red, green, blue])
}

fn audio_color_mode(ui: &mut Ui, random: &mut bool) {
    let c = colors(ui);
    Frame::new()
        .fill(c.input)
        .stroke(Stroke::new(1.0, c.border))
        .corner_radius(9)
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for (value, label) in [(false, "Static"), (true, "Color cycle")] {
                    let selected = *random == value;
                    let (rect, response) = ui.allocate_exact_size(vec2(93.0, 30.0), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, selected, label)
                    });
                    if response.clicked() {
                        *random = value;
                    }
                    let fill = if selected {
                        c.accent_wash
                    } else if response.hovered() {
                        c.hover
                    } else {
                        c.input
                    };
                    ui.painter().rect_filled(rect, 6, fill);
                    if response.has_focus() {
                        ui.painter().rect_stroke(
                            rect,
                            6,
                            Stroke::new(1.0, c.accent),
                            StrokeKind::Inside,
                        );
                    }
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(14.0),
                        if selected { c.accent } else { c.text },
                    );
                }
            });
        });
}

fn edit_color(ui: &mut Ui, name: &str, rgb: &mut [u8; 3]) -> bool {
    let c = colors(ui);
    let id = hex_id(name);
    let mut field = ui
        .ctx()
        .data_mut(|data| data.get_temp::<HexField>(id))
        .filter(|field| field.tracked == *rgb)
        .unwrap_or_else(|| HexField::new(*rgb));
    ui.label(RichText::new(name).color(c.muted).size(14.0));
    ui.push_id(name, |ui| {
        ui.horizontal(|ui| {
            if ui
                .color_edit_button_srgb(rgb)
                .on_hover_text(format!("Pick the {name} color"))
                .changed()
            {
                field = HexField::new(*rgb);
            }
            let response = ui.add(
                TextEdit::singleline(&mut field.text)
                    .font(FontId::new(14.0, FontFamily::Monospace))
                    .desired_width(91.0),
            );
            response
                .clone()
                .on_hover_text("Enter a six-digit hex color");
            if response.changed()
                && let Some(parsed) = parse_hex(&field.text)
            {
                *rgb = parsed;
                field.tracked = parsed;
            }
        });
    });
    let valid = parse_hex(&field.text).is_some();
    if !valid {
        ui.label(
            RichText::new("Use six hex digits, such as #17C8D4.")
                .size(12.0)
                .color(c.warning),
        );
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, field));
    valid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_blends_through_intermediate_colors_and_can_reverse() {
        let ctx = egui::Context::default();
        let sample = |frame, appearance| {
            ctx.begin_pass(egui::RawInput {
                time: Some(f64::from(frame) / 100.0),
                predicted_dt: 0.01,
                ..Default::default()
            });
            style(&ctx, appearance);
            ctx.end_pass().textures_delta.clear();
            theme_mix(&ctx)
        };
        assert_eq!(sample(0, Appearance::Dark), 0.0);
        for frame in 1..15 {
            sample(frame, Appearance::Light);
        }
        let halfway = sample(15, Appearance::Light);
        assert!(halfway > 0.15 && halfway < 0.85);
        let panel = StudioColors::at(halfway).background;
        assert_ne!(panel, StudioColors::DARK.background);
        assert_ne!(panel, StudioColors::LIGHT.background);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        let reversed = sample(16, Appearance::Dark);
        assert!(reversed < halfway && halfway - reversed < 0.1);
        for frame in 17..65 {
            sample(frame, Appearance::Dark);
        }
        assert_eq!(theme_mix(&ctx), 0.0);
        for frame in 65..115 {
            sample(frame, Appearance::Light);
        }
        assert_eq!(theme_mix(&ctx), 1.0);
        assert_eq!(ctx.theme(), egui::Theme::Light);
    }

    #[test]
    fn hex_editor_accepts_pasted_colors_and_rejects_incomplete_input() {
        assert_eq!(parse_hex(" #17c8d4 "), Some([23, 200, 212]));
        assert_eq!(parse_hex("FF00AD"), Some([255, 0, 173]));
        assert_eq!(parse_hex("#FF00"), None);
        assert_eq!(parse_hex("+000FF"), None);
    }
}
