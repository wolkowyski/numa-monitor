//! Small pieces shared by the views.

use eframe::egui::{self, Align2, Color32, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};

use super::theme::{bold, Palette, BODY, SMALL, TITLE};
use crate::model::GIB;
use crate::verdict::Level;

/// A status light: green when all is well, blue for something to know and amber for a
/// warning. The text next to it says the same.
pub fn led(ui: &mut Ui, level: Level, size: f32) {
    let p = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size + 4.0), Sense::hover());
    let body = Rect::from_center_size(rect.center(), Vec2::splat(size));
    ui.painter().rect_filled(body, 2.0, p.level(level));
    ui.painter().rect_stroke(
        body,
        2.0,
        Stroke::new(1.0, p.silk_dim),
        egui::StrokeKind::Outside,
    );
}

/// How wide a text comes out, in one line.
pub fn text_width(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER)
        .size()
        .x
}

/// The square that says which node a text is about.
pub fn swatch(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, color);
}

pub fn title(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(RichText::new(text).font(bold(TITLE)))
}

pub fn small(ui: &mut Ui, text: impl Into<String>) -> Response {
    let dim = Palette::of(ui).silk_dim;
    ui.label(RichText::new(text).size(SMALL).color(dim))
}

/// Small names over their values, in columns.
pub fn fact_columns(ui: &mut Ui, facts: &[(&str, String)]) {
    // The last one, the longest, takes what it needs.
    let last = facts.last().map_or("", |(_, value)| value.as_str());
    let rest = ui.available_width() - text_width(ui, last, super::theme::regular(BODY));
    let pitch = (rest / (facts.len() as f32 - 1.0).max(1.0)).min(136.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.spacing_mut().interact_size.y = 0.0;
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        for (i, (name, value)) in facts.iter().enumerate() {
            ui.vertical(|ui| {
                if i + 1 < facts.len() {
                    ui.set_width(pitch);
                }
                small(ui, *name);
                ui.label(value);
            });
        }
    });
}

/// The same facts one under another, for a tooltip, with some notes at the end.
pub fn fact_list(ui: &mut Ui, facts: &[(&str, String)], notes: &[String]) {
    ui.spacing_mut().interact_size.y = 16.0;
    ui.spacing_mut().item_spacing.y = 4.0;
    egui::Grid::new("facts")
        .num_columns(2)
        .spacing([18.0, 3.0])
        .show(ui, |ui| {
            for (name, value) in facts {
                small(ui, *name);
                ui.label(value);
                ui.end_row();
            }
        });
    ui.set_max_width(300.0);
    for note in notes {
        small(ui, note);
    }
}

/// Paragraph with a comfortable line length.
pub fn paragraph(ui: &mut Ui, text: impl Into<String>) {
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width().min(680.0));
        ui.add(egui::Label::new(text.into()).wrap());
    });
}

/// How much memory a chip stands for: the smallest power of two, from a quarter of a GiB,
/// that keeps the largest block within `most` chips.
pub fn chip_size(largest: u64, most: u64) -> u64 {
    let mut size = GIB / 4;
    while largest.div_ceil(size) > most {
        size *= 2;
    }
    size
}

/// How full chip number `i` is with the first `bytes` of a block, from 0 to 1.
pub fn chip_level(i: u64, size: u64, bytes: u64) -> f32 {
    (bytes.saturating_sub(i * size) as f64 / size as f64).min(1.0) as f32
}

/// A memory chip seen from above. `used` and `cached` go from 0 to 1; the cache starts
/// where the used part ends.
pub fn chip(ui: &Ui, rect: Rect, color: Color32, used: f32, cached: f32) {
    let p = Palette::of(ui);
    let painter = ui.painter();
    // Pins, only when there is room to see them.
    if rect.height() >= 18.0 && rect.width() >= 14.0 {
        for k in [0.25, 0.5, 0.75] {
            let x = rect.left() + rect.width() * k;
            painter.vline(
                x,
                rect.top() - 2.0..=rect.bottom() + 2.0,
                Stroke::new(2.0, p.line),
            );
        }
    }
    painter.rect_filled(rect, 2.0, p.chip);
    let part = |from: f32, to: f32| {
        let (left, width) = (rect.left(), rect.width());
        Rect::from_x_y_ranges(left + width * from..=left + width * to, rect.y_range())
    };
    let end = (used + cached).min(1.0);
    if cached > 0.0 {
        painter.rect_filled(part(used, end), 2.0, p.cache(color));
    }
    if used > 0.0 {
        painter.rect_filled(part(0.0, used), 2.0, color);
    }
}

pub fn text_at(ui: &Ui, pos: egui::Pos2, align: Align2, text: &str, size: f32, color: Color32) {
    ui.painter()
        .text(pos, align, text, super::theme::regular(size), color);
}

/// Names what a drawing shows, for screen readers.
pub fn describe_drawing(response: &Response, text: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, text));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_are_round_sizes_and_never_too_many() {
        assert_eq!(chip_size(32 * GIB, 32), GIB);
        // What Windows leaves of 32 GB still counts as 32 chips.
        assert_eq!(chip_size(33_979_105_280, 32), GIB);
        assert_eq!(chip_size(48 * GIB, 32), 2 * GIB);
        assert_eq!(chip_size(4 * GIB, 32), GIB / 4);
        assert_eq!(chip_size(1536 * GIB, 32), 64 * GIB);
        assert_eq!(chip_size(0, 32), GIB / 4);
    }

    #[test]
    fn chips_fill_up_one_after_another() {
        let levels: Vec<f32> = (0..4).map(|i| chip_level(i, GIB, 5 * GIB / 2)).collect();
        assert_eq!(levels, [1.0, 1.0, 0.5, 0.0]);
    }
}
