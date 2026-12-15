use eframe::egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::lighting::{Frame, Rgb};

// Physical F99 Pro key positions, including the wide and tall caps.
// https://github.com/xx12ek/aula-f99-pro-hub/blob/main/core/keymap.json
const KEYS: &[(usize, u16, u16, u16, u16, &str)] = &[
    (0, 18, 29, 20, 23, "Esc"),
    (12, 79, 30, 20, 23, "F1"),
    (18, 110, 31, 20, 23, "F2"),
    (24, 141, 31, 20, 23, "F3"),
    (30, 172, 31, 20, 23, "F4"),
    (36, 218, 30, 20, 23, "F5"),
    (42, 249, 31, 20, 23, "F6"),
    (48, 280, 31, 20, 23, "F7"),
    (54, 311, 31, 20, 23, "F8"),
    (60, 356, 30, 20, 23, "F9"),
    (66, 388, 30, 20, 23, "F10"),
    (72, 419, 31, 20, 23, "F11"),
    (78, 450, 31, 20, 23, "F12"),
    (1, 18, 68, 20, 23, "`"),
    (7, 49, 69, 20, 23, "1"),
    (13, 80, 69, 20, 23, "2"),
    (19, 110, 69, 20, 23, "3"),
    (25, 141, 69, 20, 23, "4"),
    (31, 172, 69, 20, 23, "5"),
    (37, 203, 69, 20, 23, "6"),
    (43, 233, 69, 20, 23, "7"),
    (49, 265, 69, 20, 23, "8"),
    (55, 295, 69, 20, 23, "9"),
    (61, 327, 69, 20, 23, "0"),
    (67, 357, 69, 20, 23, "-"),
    (73, 388, 69, 20, 23, "="),
    (79, 420, 69, 48, 23, "Bksp"),
    (84, 487, 30, 20, 23, "Del"),
    (90, 523, 29, 20, 23, "ScrLk"),
    (91, 523, 68, 20, 23, "NumLk"),
    (97, 554, 68, 20, 23, "Num/"),
    (103, 585, 68, 20, 23, "Num*"),
    (109, 615, 68, 20, 23, "Num-"),
    (2, 19, 97, 34, 23, "Tab"),
    (8, 65, 98, 20, 23, "Q"),
    (14, 96, 98, 20, 23, "W"),
    (20, 125, 98, 20, 23, "E"),
    (26, 157, 98, 20, 23, "R"),
    (32, 188, 98, 20, 23, "T"),
    (38, 218, 98, 20, 23, "Y"),
    (44, 248, 98, 20, 23, "U"),
    (50, 279, 98, 20, 23, "I"),
    (56, 310, 98, 20, 23, "O"),
    (62, 341, 98, 20, 23, "P"),
    (68, 373, 98, 20, 23, "["),
    (74, 404, 98, 20, 23, "]"),
    (80, 434, 98, 34, 23, "\\"),
    (96, 554, 29, 20, 23, "Calc"),
    (85, 486, 68, 20, 23, "Home"),
    (92, 522, 98, 20, 23, "Num7"),
    (98, 553, 98, 20, 23, "Num8"),
    (104, 585, 98, 20, 23, "Num9"),
    (110, 615, 100, 20, 53, "Num+"),
    (3, 19, 129, 42, 23, "Caps"),
    (9, 72, 129, 20, 23, "A"),
    (15, 103, 129, 20, 23, "S"),
    (21, 134, 129, 20, 23, "D"),
    (27, 165, 129, 20, 23, "F"),
    (33, 196, 129, 20, 23, "G"),
    (39, 226, 129, 20, 23, "H"),
    (45, 257, 129, 20, 23, "J"),
    (51, 288, 129, 20, 23, "K"),
    (57, 318, 129, 20, 23, "L"),
    (63, 349, 129, 20, 23, ";"),
    (69, 379, 129, 20, 23, "'"),
    (81, 411, 129, 58, 23, "Enter"),
    (93, 522, 129, 20, 23, "Num4"),
    (99, 553, 129, 20, 23, "Num5"),
    (105, 584, 129, 20, 23, "Num6"),
    (4, 19, 161, 58, 23, "Shift"),
    (10, 88, 161, 20, 23, "Z"),
    (16, 118, 160, 20, 23, "X"),
    (22, 150, 160, 20, 23, "C"),
    (28, 180, 160, 20, 23, "V"),
    (34, 211, 160, 20, 23, "B"),
    (40, 242, 160, 20, 23, "N"),
    (46, 273, 160, 20, 23, "M"),
    (52, 303, 160, 20, 23, ","),
    (58, 334, 160, 20, 23, "."),
    (64, 365, 160, 20, 23, "/"),
    (82, 396, 160, 40, 23, "Shift"),
    (88, 449, 159, 20, 23, "↑"),
    (94, 523, 160, 20, 23, "Num1"),
    (100, 554, 160, 20, 23, "Num2"),
    (106, 585, 160, 20, 23, "Num3"),
    (5, 19, 191, 28, 23, "Ctrl"),
    (11, 58, 191, 28, 23, "Win"),
    (17, 96, 190, 28, 23, "Alt"),
    (35, 135, 191, 180, 23, "Space"),
    (53, 327, 191, 28, 23, "Alt"),
    (59, 365, 191, 28, 23, "Fn"),
    (87, 486, 130, 20, 23, "PgDn"),
    (83, 419, 190, 20, 23, "←"),
    (89, 450, 190, 20, 23, "↓"),
    (95, 479, 190, 20, 23, "→"),
    (101, 522, 191, 50, 23, "Num0"),
    (107, 584, 191, 20, 23, "Num."),
    (112, 614, 160, 20, 53, "Enter"),
    (86, 486, 99, 20, 23, "PgUp"),
];

pub fn draw(ui: &mut Ui, colors: &Frame, numpad_only: bool) {
    let (left, top, width, height) = if numpad_only {
        (510.0, 56.0, 138.0, 170.0)
    } else {
        (0.0, 5.0, 668.0, 230.0)
    };
    let available = ui.available_width();
    let board_width = available.min(if numpad_only { 156.0 } else { 910.0 });
    let scale = board_width / width;
    let (response, painter) =
        ui.allocate_painter(vec2(board_width, height * scale), Sense::hover());
    let case = Rect::from_min_size(
        pos2(
            response.rect.center().x - board_width / 2.0,
            response.rect.top(),
        ),
        vec2(board_width, height * scale),
    );
    let chassis = Color32::from_rgb(15, 19, 25);
    let lip = Color32::from_rgb(39, 46, 55);
    painter.rect(case, 12, chassis, Stroke::new(1.0, lip), StrokeKind::Inside);
    let inset = case.shrink(5.0 * scale);
    painter.rect_stroke(
        inset,
        9,
        Stroke::new(1.0, Color32::from_rgb(27, 33, 41)),
        StrokeKind::Inside,
    );

    let mut tooltip = None;
    for &(slot, x, y, w, h, label) in KEYS {
        if numpad_only && !(x >= 510 && y >= 56) {
            continue;
        }
        let key_pos = pos2(
            case.left() + (f32::from(x) - left) * scale,
            case.top() + (f32::from(y) - top) * scale,
        );
        let cap = Rect::from_min_size(
            key_pos - vec2(1.7, 1.5) * scale,
            vec2(f32::from(w) + 3.0, f32::from(h) + 2.0) * scale,
        );
        let color = colors[slot];
        let Rgb(red, green, blue) = color;
        let led = Color32::from_rgb(red, green, blue);
        let lit = color != Rgb::BLACK;
        let fill = if lit {
            Color32::from_rgb(35, 41, 52).lerp_to_gamma(led, 0.61)
        } else {
            Color32::from_rgb(31, 38, 48)
        };
        let rim = if lit {
            led
        } else {
            Color32::from_rgb(49, 59, 72)
        };
        painter.rect_filled(
            cap.translate(vec2(0.0, 2.1 * scale)),
            4,
            Color32::from_rgb(8, 11, 15),
        );
        painter.rect(cap, 4, fill, Stroke::new(1.0, rim), StrokeKind::Inside);
        let label = if label == "NumLk" {
            "Num"
        } else {
            label
                .strip_prefix("Num")
                .filter(|short| !short.is_empty())
                .unwrap_or(label)
        };
        if scale >= 0.58 {
            let luma = u16::from(red) * 2 + u16::from(green) * 7 + u16::from(blue);
            let ink = if lit && luma > 1500 {
                Color32::from_rgb(19, 24, 31)
            } else {
                Color32::from_rgb(205, 214, 225)
            };
            let letters = label.chars().count() as f32;
            let size = (10.2 * scale).min((cap.width() - 3.0) / (0.62 * letters.max(1.0)));
            painter.text(
                cap.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::monospace(size),
                ink,
            );
        }
        if ui
            .input(|input| input.pointer.hover_pos())
            .is_some_and(|pointer| cap.contains(pointer))
        {
            tooltip = Some((label, color));
        }
    }

    if !numpad_only {
        let knob = case.min + vec2(644.0, 27.0) * scale;
        painter.circle(
            knob,
            11.5 * scale,
            Color32::from_rgb(39, 47, 58),
            Stroke::new(1.0, lip),
        );
        painter.circle_stroke(
            knob,
            7.5 * scale,
            Stroke::new(1.0, Color32::from_rgb(75, 84, 96)),
        );
        painter.line_segment(
            [knob - vec2(0.0, 7.0) * scale, knob - vec2(0.0, 4.0) * scale],
            Stroke::new(1.0, Color32::from_rgb(169, 180, 192)),
        );
    }
    if let Some((label, color)) = tooltip {
        if color == Rgb::BLACK {
            response.on_hover_text(label);
        } else {
            response.on_hover_text(format!(
                "{label}  #{:02X}{:02X}{:02X}",
                color.0, color.1, color.2
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn diagram_has_every_physical_led_once() {
        let ids: HashSet<_> = KEYS.iter().map(|key| key.0).collect();
        let rows: HashSet<_> = crate::lobby::ROWS
            .iter()
            .flat_map(|row| row.iter().copied())
            .collect();
        assert_eq!(ids.len(), KEYS.len());
        assert_eq!(ids, rows);
    }
}
