//! Small pieces shared by the views.

use eframe::egui::{self, Align2, Color32, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};

use super::theme::{bold, Palette, SMALL, TITLE};
use crate::model::GIB;
use crate::verdict::Level;

/// A status light: green with a tick when all is well, blue with an "i" for something to know
/// and amber with an exclamation mark for a warning. The text next to it says the same.
pub fn led(ui: &mut Ui, level: Level, size: f32) {
    let tone = Palette::of(ui).level(level);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size + 4.0), Sense::hover());
    let body = Rect::from_center_size(rect.center(), Vec2::splat(size));
    let painter = ui.painter();
    painter.rect_filled(body, 3.0, tone.ink);
    let mark = match level {
        Level::Ok => {
            let tick = [(0.24, 0.52), (0.43, 0.71), (0.77, 0.3)]
                .map(|(x, y)| body.min + Vec2::new(x, y) * size);
            let stroke = Stroke::new(size / 7.0, tone.fill);
            painter.add(egui::Shape::line(tick.to_vec(), stroke));
            return;
        }
        Level::Info => "i",
        Level::Warn => "!",
    };
    let font = bold(size * 0.85);
    painter.text(body.center(), Align2::CENTER_CENTER, mark, font, tone.fill);
}

/// The strip behind what the app has to say, in the color of its level.
pub fn band<R>(ui: &mut Ui, level: Level, content: impl FnOnce(&mut Ui) -> R) -> R {
    let tone = Palette::of(ui).level(level);
    egui::Frame::new()
        .fill(tone.fill)
        .stroke(Stroke::new(1.0, tone.ink))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner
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
