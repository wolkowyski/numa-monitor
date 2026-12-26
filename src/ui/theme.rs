//! The look of the window: a circuit board, its white print and one color per node.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Theme,
};

use crate::verdict::Level;

/// The two colors of a state: what is written or drawn, and the strip behind it.
pub struct Tone {
    pub ink: Color32,
    pub fill: Color32,
}

pub struct Palette {
    /// Behind everything.
    pub ground: Color32,
    /// Panels that hold chips.
    pub board: Color32,
    /// An empty chip.
    pub chip: Color32,
    pub line: Color32,
    /// The white print of a board: main text, and what is selected.
    pub silk: Color32,
    pub silk_dim: Color32,
    ok: Tone,
    info: Tone,
    warn: Tone,
    /// How busy a thread is or how far a node: gray, green, amber and red.
    heat: [Color32; 4],
    /// Text on top of any of them but the gray.
    pub heat_ink: Color32,
    nodes: [Color32; 8],
}

// The node colors keep apart for color-blind people too, next to each other and against
// the board. With more than eight nodes they start over, so the number is always written.
// So do the steps of the heat, because each one is also lighter or darker than the others.
const DARK: Palette = Palette {
    ground: Color32::from_rgb(0x0F, 0x2A, 0x21),
    board: Color32::from_rgb(0x15, 0x37, 0x2B),
    chip: Color32::from_rgb(0x09, 0x1C, 0x16),
    line: Color32::from_rgb(0x34, 0x5E, 0x4E),
    silk: Color32::from_rgb(0xEC, 0xF1, 0xE8),
    silk_dim: Color32::from_rgb(0xA6, 0xC0, 0xB3),
    ok: Tone {
        ink: Color32::from_rgb(0x74, 0xE0, 0x8D),
        fill: Color32::from_rgb(0x1A, 0x4D, 0x33),
    },
    info: Tone {
        ink: Color32::from_rgb(0x94, 0xC8, 0xFF),
        fill: Color32::from_rgb(0x17, 0x3C, 0x5C),
    },
    warn: Tone {
        ink: Color32::from_rgb(0xFF, 0xC6, 0x5C),
        fill: Color32::from_rgb(0x4A, 0x36, 0x10),
    },
    heat: [
        Color32::from_rgb(0x6F, 0x85, 0x7B),
        Color32::from_rgb(0x3C, 0xC4, 0x8C),
        Color32::from_rgb(0xF4, 0xC5, 0x52),
        Color32::from_rgb(0xF0, 0x60, 0x4A),
    ],
    heat_ink: Color32::from_rgb(0x09, 0x1C, 0x16),
    nodes: [
        Color32::from_rgb(0xC5, 0x93, 0x0B),
        Color32::from_rgb(0x3C, 0x9B, 0xD6),
        Color32::from_rgb(0xE2, 0x67, 0x3F),
        Color32::from_rgb(0xB7, 0x68, 0xCB),
        Color32::from_rgb(0x7F, 0x9F, 0x1F),
        Color32::from_rgb(0x74, 0x80, 0xE6),
        Color32::from_rgb(0xD9, 0x56, 0x73),
        Color32::from_rgb(0x2B, 0xB0, 0xB4),
    ],
};

const LIGHT: Palette = Palette {
    ground: Color32::from_rgb(0xE3, 0xEB, 0xE4),
    board: Color32::from_rgb(0xF1, 0xF4, 0xEF),
    chip: Color32::from_rgb(0xCC, 0xD9, 0xD0),
    line: Color32::from_rgb(0xA3, 0xBA, 0xAC),
    silk: Color32::from_rgb(0x12, 0x28, 0x1F),
    silk_dim: Color32::from_rgb(0x44, 0x5F, 0x54),
    ok: Tone {
        ink: Color32::from_rgb(0x15, 0x67, 0x38),
        fill: Color32::from_rgb(0xC9, 0xEB, 0xD1),
    },
    info: Tone {
        ink: Color32::from_rgb(0x1D, 0x4F, 0x91),
        fill: Color32::from_rgb(0xD0, 0xE3, 0xF8),
    },
    warn: Tone {
        ink: Color32::from_rgb(0x7D, 0x4C, 0x00),
        fill: Color32::from_rgb(0xFA, 0xE4, 0xB8),
    },
    heat: [
        Color32::from_rgb(0xA3, 0xB0, 0xA9),
        Color32::from_rgb(0x2F, 0xA4, 0x68),
        Color32::from_rgb(0xDE, 0x97, 0x14),
        Color32::from_rgb(0xDC, 0x3C, 0x30),
    ],
    heat_ink: Color32::BLACK,
    nodes: [
        Color32::from_rgb(0x96, 0x68, 0x00),
        Color32::from_rgb(0x1F, 0x7F, 0xB8),
        Color32::from_rgb(0xBF, 0x4B, 0x24),
        Color32::from_rgb(0x9A, 0x4F, 0xB0),
        Color32::from_rgb(0x5E, 0x7A, 0x12),
        Color32::from_rgb(0x4F, 0x5F, 0xD0),
        Color32::from_rgb(0xB0, 0x33, 0x58),
        Color32::from_rgb(0x00, 0x8A, 0xA0),
    ],
};

impl Palette {
    pub fn of(ui: &egui::Ui) -> &'static Self {
        if ui.visuals().dark_mode {
            &DARK
        } else {
            &LIGHT
        }
    }

    /// Fixed color of each node, the same in every view.
    pub fn node(&self, id: u32) -> Color32 {
        self.nodes[id as usize % self.nodes.len()]
    }

    /// The color of a node for what is only cache.
    pub fn cache(&self, color: Color32) -> Color32 {
        mix(self.chip, color, 0.38)
    }

    pub fn level(&self, level: Level) -> &Tone {
        match level {
            Level::Ok => &self.ok,
            Level::Info => &self.info,
            Level::Warn => &self.warn,
        }
    }

    /// From 0 to 100 %: gray when idle, then green, amber and red.
    pub fn heat(&self, pct: f32) -> Color32 {
        const STOPS: [f32; 4] = [0.0, 30.0, 65.0, 100.0];
        let pct = pct.clamp(0.0, 100.0);
        let i = STOPS.iter().rposition(|s| *s <= pct).unwrap_or(0).min(2);
        let k = (pct - STOPS[i]) / (STOPS[i + 1] - STOPS[i]);
        mix(self.heat[i], self.heat[i + 1], k)
    }

    /// The same for a NUMA distance: green for 10, the memory of the node itself, and red
    /// from 32 up, what a server usually reports for the farthest one.
    pub fn distance(&self, d: u32) -> Color32 {
        self.heat(30.0 + (d.clamp(10, 32) - 10) as f32 / 22.0 * 70.0)
    }
}

pub fn mix(from: Color32, to: Color32, k: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * k).round() as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

pub const SMALL: f32 = 12.5;
pub const BODY: f32 = 14.0;
pub const TITLE: f32 = 16.0;
pub const HEADING: f32 = 22.0;

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Fonts and styles for both themes. Called once, when the window opens.
pub fn install(ctx: &egui::Context) {
    // B612 was drawn for cockpit screens: clear at a glance, and all digits are as wide.
    let mut fonts = FontDefinitions::empty();
    for (name, data) in [
        (
            "regular",
            &include_bytes!("../../assets/fonts/B612-Regular.ttf")[..],
        ),
        (
            "bold",
            &include_bytes!("../../assets/fonts/B612-Bold.ttf")[..],
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec!["regular".into()]);
    }
    ctx.set_fonts(fonts);

    for (theme, p) in [(Theme::Dark, &DARK), (Theme::Light, &LIGHT)] {
        ctx.style_mut_of(theme, |style| set_style(style, p));
    }
}

fn set_style(style: &mut egui::Style, p: &Palette) {
    style.text_styles = [
        (TextStyle::Small, regular(SMALL)),
        (TextStyle::Body, regular(BODY)),
        (TextStyle::Button, regular(BODY)),
        (TextStyle::Monospace, regular(BODY)),
        (TextStyle::Heading, bold(HEADING)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 32.0;
    style.spacing.icon_width = 18.0;
    style.spacing.window_margin = egui::Margin::same(16);
    style.interaction.selectable_labels = false;

    let v = &mut style.visuals;
    v.panel_fill = p.ground;
    v.window_fill = p.board;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(4);
    v.extreme_bg_color = p.chip;
    v.faint_bg_color = p.board;
    v.override_text_color = None;
    v.weak_text_color = Some(p.silk_dim);
    v.hyperlink_color = p.silk;
    v.warn_fg_color = p.warn.ink;
    v.error_fg_color = p.warn.ink;
    v.selection.bg_fill = p.silk;
    v.selection.stroke = Stroke::new(1.0, p.ground);
    let widgets = &mut v.widgets;
    for (w, fill, stroke, text) in [
        (&mut widgets.noninteractive, p.board, p.line, p.silk),
        (&mut widgets.inactive, p.board, p.line, p.silk),
        (&mut widgets.hovered, p.line, p.silk_dim, p.silk),
        // Also what has the keyboard focus, so it has to stand out.
        (&mut widgets.active, p.line, p.silk, p.silk),
        (&mut widgets.open, p.board, p.silk_dim, p.silk),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, stroke);
        w.fg_stroke = Stroke::new(1.0, text);
        w.corner_radius = CornerRadius::same(4);
        w.expansion = 0.0;
    }
    widgets.active.bg_stroke.width = 2.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contrast ratio of WCAG 2.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |c: Color32| {
            let linear = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_and_marks_stand_out_in_both_themes() {
        for p in [&DARK, &LIGHT] {
            for behind in [p.ground, p.board] {
                for text in [p.silk, p.silk_dim, p.warn.ink] {
                    assert!(contrast(text, behind) >= 4.5, "{text:?} on {behind:?}");
                }
                for id in 0..8 {
                    assert!(contrast(p.node(id), behind) >= 3.0, "node {id}");
                }
            }
            for tone in [&p.ok, &p.info, &p.warn] {
                for text in [tone.ink, p.silk, p.warn.ink] {
                    assert!(contrast(text, tone.fill) >= 4.5, "{text:?}");
                }
            }
            for d in 10..=32 {
                assert!(contrast(p.heat_ink, p.distance(d)) >= 4.5, "distance {d}");
            }
        }
    }

    #[test]
    fn heat_goes_from_gray_to_red() {
        for p in [&DARK, &LIGHT] {
            assert_eq!([0.0, 30.0, 65.0, 100.0].map(|pct| p.heat(pct)), p.heat);
            let [_, green, amber, red] = p.heat;
            assert!(green.g() > green.r() && green.g() > green.b());
            assert!(amber.r() > amber.g() && amber.g() > amber.b());
            assert!(red.r() > 2 * red.g() && red.r() > 2 * red.b());
            for (odd, same) in [(-5.0, 0.0), (250.0, 100.0)] {
                assert_eq!(p.heat(odd), p.heat(same));
            }
            assert_eq!((p.distance(0), p.distance(255)), (green, red));
        }
    }

    #[test]
    fn node_colors_start_over_after_eight() {
        assert_eq!(DARK.node(13), DARK.node(5));
        assert_ne!(DARK.node(0), DARK.node(1));
    }
}
