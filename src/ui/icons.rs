//! Buttons with an icon instead of a text, and how they move. What each one does is under the
//! pointer, and it is also its name for screen readers.

use std::f32::consts::{FRAC_PI_2, TAU};

use eframe::egui::{
    self, emath::easing, epaint::TextShape, pos2, vec2, Align2, Color32, FontFamily, FontId, Mesh,
    Popup, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use super::theme::{mix, Palette};
use crate::verdict::Level;

// Fluent System Icons, the ones of Windows. The font in `assets` only has these.
pub const BOARD: char = '\u{E4AC}';
pub const MINI_OPEN: char = '\u{E97D}';
pub const MINI_CLOSE: char = '\u{E980}';
pub const TIMER: char = '\u{ED88}';
pub const COPY: char = '\u{F32B}';
pub const FOLDER: char = '\u{F42E}';
pub const CARDS: char = '\u{F462}';
pub const INFO: char = '\u{F4A3}';
pub const PIN: char = '\u{F601}';
pub const HELP: char = '\u{F63D}';
pub const RECORD: char = '\u{F661}';
pub const SETTINGS: char = '\u{F6A9}';
pub const STOP: char = '\u{F75A}';

/// Side of a button, and of one inside the views.
pub const SIDE: f32 = 32.0;
pub const SMALL_SIDE: f32 = 26.0;

/// How long the notice of `toast` lasts, in seconds, and the parts where it moves.
pub const TOAST: f32 = 1.9;
const ENTERS: f32 = 0.35;
const LEAVES: f32 = 0.2;

/// Do things move, or did the person turn it off in the system?
pub fn moves(ctx: &egui::Context) -> bool {
    ctx.global_style().animation_time > 0.0
}

/// From 0 to 1 while `age` goes from 0 to `secs`. Asks for the next frame until it arrives.
pub fn progress(ctx: &egui::Context, age: f32, secs: f32) -> f32 {
    if age >= secs || !moves(ctx) {
        return 1.0;
    }
    ctx.request_repaint();
    age / secs
}

/// Goes a bit too far and comes back.
fn spring(k: f32) -> f32 {
    const TOO_FAR: f32 = 1.7;
    let left = k - 1.0;
    1.0 + left * left * ((TOO_FAR + 1.0) * left + TOO_FAR)
}

pub fn button(ui: &mut Ui, icon: char, name: &str, side: f32) -> Response {
    let (response, ink) = base(ui, name, side, None);
    glyph(ui, response.rect.center(), icon, ink, 0.0);
    response.on_hover_text(name)
}

/// A button that stays pressed while `on`.
pub fn toggle(ui: &mut Ui, icon: char, name: &str, side: f32, on: bool) -> Response {
    let (response, ink) = base(ui, name, side, Some(on));
    // The gear turns as the settings open.
    let turn = if icon == SETTINGS {
        ui.ctx().animate_bool(response.id.with("turn"), on) * TAU / 8.0
    } else {
        0.0
    };
    glyph(ui, response.rect.center(), icon, ink, turn);
    response.on_hover_text(name)
}

/// A question mark that says something more when it is pointed at or pressed.
pub fn help(ui: &mut Ui, text: &str) {
    let (response, ink) = base(ui, text, 22.0, None);
    glyph(ui, response.rect.center(), HELP, ink, 0.0);
    Popup::from_toggle_button_response(&response).show(|ui| {
        ui.set_max_width(280.0);
        ui.label(text);
    });
    response.on_hover_text(text);
}

/// The button that copies. After that, a tick draws itself in it: `copied` is how long ago.
pub fn copy(ui: &mut Ui, name: &str, copied: Option<f32>) -> Response {
    let (response, ink) = base(ui, name, SIDE, None);
    let center = response.rect.center();
    match copied {
        Some(age) => {
            let k = progress(ui.ctx(), age, 0.45);
            tick(ui, center, easing::cubic_out(k));
        }
        None => glyph(ui, center, COPY, ink, 0.0),
    }
    response.on_hover_text(name)
}

/// The icon of something that is not a button.
pub fn label(ui: &mut Ui, icon: char, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(20.0, SIDE), Sense::hover());
    glyph(ui, rect.center(), icon, Palette::of(ui).silk_dim, 0.0);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
    response.on_hover_text(name)
}

/// Two options side by side. The mark slides to the chosen one and squashes against the end.
pub fn switch<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: [(T, char, &str); 2]) {
    let p = Palette::of(ui);
    let cell = vec2(34.0, SMALL_SIDE);
    let (track, _) = ui.allocate_exact_size(vec2(2.0 * cell.x, cell.y), Sense::hover());
    let id = ui.scope_id().with("switch");
    let ctx = ui.ctx().clone();
    let time = if moves(&ctx) { 0.28 } else { 0.0 };
    let second = *value == options[1].0;
    let at = ctx.animate_bool_with_time_and_easing(id, second, time, spring);
    let border = Stroke::new(1.0, p.line);
    ui.painter()
        .rect(track, 6.0, p.board, border, StrokeKind::Inside);
    let inside = track.shrink(3.0);
    let mark = Rect::from_min_size(track.min + vec2(at * cell.x, 0.0), cell);
    ui.painter()
        .rect_filled(mark.shrink(3.0).intersect(inside), 4.0, p.accent);

    for (i, (option, icon, name)) in options.into_iter().enumerate() {
        let rect = Rect::from_min_size(track.min + vec2(i as f32 * cell.x, 0.0), cell);
        let response = ui.interact(rect, id.with(i), Sense::click());
        let chosen = *value == option;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, name));
        let near = 1.0 - (at.clamp(0.0, 1.0) - i as f32).abs();
        let ink = mix(p.silk_dim, p.silk, bright(&response));
        glyph(ui, rect.center(), icon, mix(ink, p.on_accent, near), 0.0);
        focus_ring(ui, &response);
        if response.clicked() {
            *value = option;
        }
        response.on_hover_text(name);
    }
}

/// A notice that drops from the top and leaves by itself. `age` is how long ago it started.
pub fn toast(ctx: &egui::Context, text: &str, age: f32) {
    let left = TOAST - age;
    if left <= 0.0 {
        return;
    }
    let drop = spring(progress(ctx, age, ENTERS));
    let shown = if moves(ctx) {
        (left / LEAVES).min(1.0)
    } else {
        1.0
    };
    let wait = if shown < 1.0 { 0.0 } else { left - LEAVES };
    ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait.max(0.0)));
    egui::Area::new(egui::Id::unique("toast"))
        .order(egui::Order::Tooltip)
        .anchor(Align2::RIGHT_TOP, vec2(-20.0, 48.0 * drop))
        .interactable(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_opacity(shown * drop.clamp(0.0, 1.0));
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                    tick(ui, rect.center(), 1.0);
                    ui.label(text);
                });
            });
        });
}

/// Where the data will be, with a light that goes by until it arrives.
pub fn skeleton(ui: &mut Ui, rows: usize, height: f32) {
    let p = Palette::of(ui);
    let time = ui.input(|i| i.time);
    if moves(ui.ctx()) {
        ui.ctx().request_repaint();
    }
    for _ in 0..rows {
        let size = vec2(ui.available_width(), height);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(rect, 4.0, p.board);
        if !moves(ui.ctx()) {
            continue;
        }
        let half = rect.width() * 0.15;
        let k = (time / 1.5).fract() as f32;
        let x = rect.left() - half + k * (rect.width() + 2.0 * half);
        let (clear, light) = (Color32::TRANSPARENT, p.line.gamma_multiply(0.7));
        let mut mesh = Mesh::default();
        for (dx, color) in [(-half, clear), (0.0, light), (half, clear)] {
            mesh.colored_vertex(pos2(x + dx, rect.top()), color);
            mesh.colored_vertex(pos2(x + dx, rect.bottom()), color);
        }
        for i in 0..4 {
            mesh.add_triangle(i, i + 1, i + 2);
        }
        ui.painter().with_clip_rect(rect).add(mesh);
    }
}

/// What every button has: its place, its name and the light behind it. Returns the color for
/// what is drawn in it.
fn base(ui: &mut Ui, name: &str, side: f32, on: Option<bool>) -> (Response, Color32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    response.widget_info(|| match on {
        Some(on) => WidgetInfo::selected(Role::Button, true, on, name),
        None => WidgetInfo::labeled(Role::Button, true, name),
    });
    let p = Palette::of(ui);
    let chosen = ui
        .ctx()
        .animate_bool(response.id.with("on"), on == Some(true));
    let light = p.line.gamma_multiply(bright(&response));
    for fill in [light, p.accent.gamma_multiply(chosen)] {
        ui.painter().rect_filled(rect, 6.0, fill);
    }
    focus_ring(ui, &response);
    (response, mix(p.silk, p.on_accent, chosen))
}

/// How lit something is, from 0 to 1, for being under the pointer. It fades in and out.
fn bright(response: &Response) -> f32 {
    let lit = response.hovered() && !response.is_pointer_button_down_on();
    response
        .ctx
        .animate_bool(response.id.with("light"), lit || response.has_focus())
}

fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        let ring = Stroke::new(2.0, Palette::of(ui).silk);
        ui.painter()
            .rect_stroke(response.rect, 6.0, ring, StrokeKind::Inside);
    }
}

fn font() -> FontId {
    FontId::new(20.0, FontFamily::Name("icons".into()))
}

fn glyph(ui: &Ui, center: Pos2, icon: char, color: Color32, turn: f32) {
    let galley = ui.painter().layout_no_wrap(icon.to_string(), font(), color);
    let corner = center - galley.size() / 2.0;
    let shape = TextShape::new(corner, galley, color);
    ui.painter()
        .add(shape.with_angle_and_anchor(turn, Align2::CENTER_CENTER));
}

/// First the circle and then the mark in it, as `k` goes from 0 to 1.
fn tick(ui: &Ui, center: Pos2, k: f32) {
    let stroke = Stroke::new(1.6, Palette::of(ui).level(Level::Ok));
    let around = (k * 2.0).min(1.0) * TAU;
    let circle = (0..=32).map(|i| {
        let angle = around * i as f32 / 32.0 - FRAC_PI_2;
        center + 8.0 * Vec2::angled(angle)
    });
    ui.painter()
        .add(egui::Shape::line(circle.collect(), stroke));
    let [start, corner, end] = [vec2(-3.6, 0.2), vec2(-1.0, 2.8), vec2(3.8, -2.4)];
    // The short side takes a third of the way.
    let mark = k * 2.0 - 1.0;
    let mut line = vec![start, start + (corner - start) * (mark * 3.0).min(1.0)];
    if mark > 1.0 / 3.0 {
        line.push(corner + (end - corner) * (mark * 1.5 - 0.5));
    }
    if mark > 0.0 {
        let line = line.into_iter().map(|at| center + at).collect();
        ui.painter().add(egui::Shape::line(line, stroke));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_has_every_icon() {
        let ctx = egui::Context::default();
        super::super::theme::install(&ctx);
        let icons = [
            BOARD, MINI_OPEN, MINI_CLOSE, TIMER, COPY, FOLDER, CARDS, INFO, PIN, HELP, RECORD,
            SETTINGS, STOP,
        ];
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for icon in icons {
                let found = ui.fonts_mut(|fonts| fonts.has_glyph(&font(), icon));
                assert!(found, "{icon:?}");
            }
        });
        output.textures_delta.clear();
    }
}
