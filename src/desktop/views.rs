use eframe::egui::{
    self, Align, Button, Color32, FontId, Frame, Layout, Margin, Panel, Rect, RichText, Sense,
    Stroke, StrokeKind, TextStyle, Ui, Vec2, pos2, vec2,
};

use crate::keyboard::Connection;
use crate::lighting::{self, NUMPAD, Rgb};
use crate::live::{Engine, LiveStatus};
use crate::lobby::ROWS;

use super::{Hub, Page, settings::AudioColors};

const BACKGROUND: Color32 = Color32::from_rgb(15, 20, 28);
const SIDEBAR: Color32 = Color32::from_rgb(19, 25, 35);
const SURFACE: Color32 = Color32::from_rgb(25, 33, 45);
const BORDER: Color32 = Color32::from_rgb(45, 56, 72);
const TEXT: Color32 = Color32::from_rgb(240, 245, 251);
const MUTED: Color32 = Color32::from_rgb(161, 175, 193);
const MINT: Color32 = Color32::from_rgb(104, 232, 191);
const MINT_DARK: Color32 = Color32::from_rgb(22, 63, 56);
const AMBER: Color32 = Color32::from_rgb(249, 190, 105);

pub(super) fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(15.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(15.0));
        style.spacing.item_spacing = vec2(10.0, 9.0);
        style.spacing.button_padding = vec2(12.0, 7.0);
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.window_fill = SURFACE;
        style.visuals.window_stroke = Stroke::new(1.0, BORDER);
        style.visuals.selection.bg_fill = MINT_DARK;
        style.visuals.selection.stroke = Stroke::new(1.0, MINT);
        style.visuals.widgets.inactive.bg_fill = SURFACE;
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(36, 49, 64);
        style.visuals.widgets.active.bg_fill = MINT_DARK;
    });
}

impl Hub {
    pub(super) fn draw(&mut self, ui: &mut Ui) {
        let status = self.engine.status();
        self.connected_once |= status.device.connected();

        Panel::left("navigation")
            .exact_size(190.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(SIDEBAR).inner_margin(Margin::same(16)))
            .show(ui, |ui| self.navigation(ui, &status));

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BACKGROUND).inner_margin(Margin::same(30)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        match self.page {
                            Page::Device => self.device_page(ui, &status),
                            Page::Audio => self.audio_page(ui),
                            Page::Settings => self.settings_page(ui),
                        }
                        if let Some((text, error)) = &self.notice {
                            ui.add_space(12.0);
                            ui.label(RichText::new(text).color(if *error { AMBER } else { MINT }));
                        }
                    });
            });
    }

    fn navigation(&mut self, ui: &mut Ui, status: &LiveStatus) {
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
            ui.painter().rect_filled(mark, 10, MINT_DARK);
            ui.painter().text(
                mark.center(),
                egui::Align2::CENTER_CENTER,
                "A",
                FontId::proportional(20.0),
                MINT,
            );
            ui.label(RichText::new("AULA Hub").size(21.0).strong());
        });
        ui.add_space(24.0);

        let available = self.connected_once;
        for (page, label, enabled) in [
            (Page::Device, "Device", true),
            (Page::Audio, "Desktop audio", available),
            (Page::Settings, "Settings", available),
        ] {
            let selected = self.page == page;
            let button =
                Button::new(RichText::new(label).color(if selected { MINT } else { TEXT }))
                    .selected(selected)
                    .fill(if selected { MINT_DARK } else { SIDEBAR })
                    .stroke(Stroke::NONE)
                    .min_size(vec2(ui.available_width(), 36.0));
            if ui.add_enabled(enabled, button).clicked() {
                self.page = page;
                self.notice = None;
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            if ui
                .add(Button::new("Minimize to tray").frame(false))
                .clicked()
            {
                self.hide(ui.ctx());
            }
            ui.add_space(5.0);
            indicator(
                ui,
                if status.device.connected() {
                    "Keyboard connected"
                } else {
                    "Keyboard disconnected"
                },
                status.device.connected(),
            );
        });
    }

    fn device_page(&mut self, ui: &mut Ui, status: &LiveStatus) {
        heading(ui, "Device", "Manage the connection to your AULA F99 Pro.");
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("AULA F99 Pro").size(23.0).strong());
                    ui.label(RichText::new(connection_detail(status)).color(MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    indicator(
                        ui,
                        if status.device.connected() {
                            "Connected"
                        } else {
                            "Waiting"
                        },
                        status.device.connected(),
                    );
                });
            });
            ui.add_space(16.0);
            keyboard(ui, &status.frame);
            if !self.connected_once {
                ui.add_space(8.0);
                ui.label(RichText::new("Connect the USB cable, or switch the keyboard to 2.4 GHz with its receiver plugged in. Settings unlock after detection.").color(MUTED));
            }
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            ui.columns(2, |columns| {
                metric(&mut columns[0], "ACTIVE LIGHTING", &status.scene);
                metric(&mut columns[1], "PLAYBACK DEVICE", &status.audio);
            });
        });

        if let Some(error) = &status.error {
            ui.add_space(10.0);
            ui.label(RichText::new(error).color(AMBER));
            if ui.button("Start lighting again").clicked() {
                match Engine::start(self.saved.palette()) {
                    Ok(engine) => self.engine = engine,
                    Err(error) => {
                        self.notice = Some((format!("Could not start lighting. {error}"), true));
                    }
                }
            }
        }
    }

    fn audio_page(&mut self, ui: &mut Ui) {
        heading(
            ui,
            "Desktop audio",
            "Choose the numpad colors for music and other desktop audio. League and VALORANT use their own colors in game.",
        );
        card(ui, |ui| {
            ui.columns(2, |columns| {
                let controls = &mut columns[0];
                controls.label(RichText::new("Bar colors").size(22.0).strong());
                controls.add_space(10.0);
                edit_color(controls, "Bottom of bars", &mut self.draft.bottom);
                edit_color(controls, "Top of bars", &mut self.draft.top);

                let preview = &mut columns[1];
                preview.label(RichText::new("Numpad preview").size(18.0).strong());
                audio_preview(preview, self.draft);
            });
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let save =
                Button::new(RichText::new("Apply colors").strong().color(BACKGROUND)).fill(MINT);
            if ui.add_enabled(self.draft != self.saved, save).clicked() {
                self.save_audio_colors();
            }
            if ui.button("Restore defaults").clicked() {
                self.draft = AudioColors::default();
                self.notice = None;
            }
        });
    }

    fn settings_page(&mut self, ui: &mut Ui) {
        heading(
            ui,
            "Settings",
            "Control when the hub runs in the background.",
        );
        card(ui, |ui| {
            ui.label(RichText::new("Startup").size(22.0).strong());
            let mut enabled = self.start_enabled;
            if ui
                .checkbox(&mut enabled, "Run when I sign in to Windows")
                .changed()
            {
                self.set_startup(enabled);
            }
            ui.label(RichText::new("Startup opens the hub in the system tray. Click the tray icon to open this window.").color(MUTED));
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            ui.label(RichText::new("System tray").size(22.0).strong());
            ui.label(RichText::new("Closing the window keeps lighting running. Use Quit AULA Hub in the tray menu to exit.").color(MUTED));
        });
    }
}

fn heading(ui: &mut Ui, title: &str, description: &str) {
    ui.label(RichText::new(title).size(34.0).strong());
    ui.label(RichText::new(description).size(15.0).color(MUTED));
    ui.add_space(20.0);
}

fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(14)
        .inner_margin(Margin::same(19))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            content(ui);
        });
}

fn indicator(ui: &mut Ui, label: &str, ready: bool) {
    ui.horizontal(|ui| {
        let tint = if ready { MINT } else { AMBER };
        let (space, _) = ui.allocate_exact_size(vec2(9.0, 9.0), Sense::hover());
        ui.painter().circle_filled(space.center(), 3.5, tint);
        ui.label(RichText::new(label).color(tint).size(13.0).strong());
    });
}

fn metric(ui: &mut Ui, title: &str, value: &str) {
    ui.label(RichText::new(title).size(11.0).color(MUTED).strong());
    ui.label(RichText::new(value).size(16.0));
}

fn connection_detail(status: &LiveStatus) -> &str {
    match status.device.connection {
        Connection::Wired => "Wired USB",
        Connection::Receiver => "2.4 GHz wireless",
        _ => &status.device.detail,
    }
}

fn keyboard(ui: &mut Ui, colors: &lighting::Frame) {
    let width = ui.available_width().clamp(320.0, 690.0);
    let (rect, painter) = ui.allocate_painter(Vec2::new(width, width * 0.33), Sense::hover());
    let case = rect.rect;
    let panel = Color32::from_rgb(12, 17, 25);
    painter.rect(
        case,
        12,
        panel,
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    let area = case.shrink2(vec2(14.0, 13.0));
    let pitch = area.width() / 20.3;
    let height = area.height() / ROWS.len() as f32;

    for (row, slots) in ROWS.iter().rev().enumerate() {
        let mut x = if row == 0 { 0.30 } else { 0.0 };
        for &slot in *slots {
            if matches!(slot, 90 | 91 | 92 | 93 | 94 | 101) {
                x += 0.33;
            }
            let units = match slot {
                35 => 5.73,
                4 | 81 => 2.15,
                3 | 79 | 82 | 101 => 1.70,
                2 | 80 => 1.43,
                5 | 11 | 17 | 53 | 59 => 1.25,
                _ => 1.0,
            };
            let position = pos2(area.left() + x * pitch, area.top() + row as f32 * height);
            x += units;
            let cap = Rect::from_min_size(position, vec2(units * pitch - 3.0, height - 4.0));
            let color = colors[slot];
            let Rgb(r, g, b) = color;
            let lit = color != Rgb::BLACK;
            let rgb = Color32::from_rgb(r, g, b);
            let fill = if lit {
                panel.lerp_to_gamma(rgb, 0.55)
            } else {
                SURFACE
            };
            let edge = if lit { rgb } else { BORDER };
            painter.rect(cap, 4, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
        }
    }
}

fn edit_color(ui: &mut Ui, name: &str, rgb: &mut [u8; 3]) {
    ui.label(RichText::new(name).strong());
    ui.horizontal(|ui| {
        ui.color_edit_button_srgb(rgb);
        ui.monospace(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
    });
    ui.add_space(8.0);
}

fn audio_preview(ui: &mut Ui, colors: AudioColors) {
    let frame =
        lighting::compose_with_audio_palette([1.0, 0.62, 0.84, 0.44], None, colors.palette());
    let width = ui.available_width().clamp(116.0, 176.0);
    let (response, painter) = ui.allocate_painter(vec2(width, width * 1.18), Sense::hover());
    let canvas = response.rect;
    painter.rect_filled(canvas, 10, BACKGROUND);
    let inner = canvas.shrink(9.0);
    let cell = inner.size() / vec2(4.0, 5.0);
    for (row, slots) in NUMPAD.iter().enumerate() {
        for (col, &slot) in slots.iter().enumerate() {
            let xy = inner.min + vec2(col as f32 * cell.x, row as f32 * cell.y);
            let cap = Rect::from_min_size(xy, cell - vec2(4.0, 4.0));
            let Rgb(r, g, b) = frame[slot];
            let color = if (r, g, b) == (0, 0, 0) {
                SURFACE
            } else {
                Color32::from_rgb(r, g, b)
            };
            painter.rect_filled(cap, 5, color);
        }
    }
}
