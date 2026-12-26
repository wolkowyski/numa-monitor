//! The look of the window: a circuit board with one color per node, on the grays of Windows
//! in the dark theme and on a pale green in the light one.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Theme,
};

use super::settings::NodeColors;
use crate::verdict::Level;

/// Text on top of the heat, but for its gray.
pub const HEAT_INK: Color32 = Color32::BLACK;

pub struct Palette {
    /// Behind everything.
    pub ground: Color32,
    /// What keeps the parts of a node together.
    pub panel: Color32,
    /// On top of a panel or of the ground: sockets, sticks and buttons.
    pub board: Color32,
    /// An empty chip.
    pub chip: Color32,
    pub line: Color32,
    /// The print of a board: main text.
    pub silk: Color32,
    pub silk_dim: Color32,
    /// What is selected, and the text on it.
    pub accent: Color32,
    pub on_accent: Color32,
    ok: Color32,
    info: Color32,
    warn: Color32,
    /// How busy a thread is or how far a node: gray, green, amber and red.
    heat: [Color32; 4],
    nodes: [Color32; 8],
    /// The contacts of a RAM stick.
    pub gold: Color32,
}

// The node colors keep apart for color-blind people too, next to each other and against
// the board. With more than eight nodes they start over, so the number is always written.
// So do the steps of the heat, because each one is also lighter or darker than the others.
const DARK: Palette = Palette {
    ground: Color32::from_rgb(0x20, 0x20, 0x20),
    panel: Color32::from_rgb(0x2B, 0x2B, 0x2B),
    board: Color32::from_rgb(0x37, 0x37, 0x37),
    chip: Color32::from_rgb(0x18, 0x18, 0x18),
    line: Color32::from_rgb(0x4B, 0x4B, 0x4B),
    silk: Color32::from_rgb(0xF3, 0xF3, 0xF3),
    silk_dim: Color32::from_rgb(0xBD, 0xBD, 0xBD),
    accent: Color32::from_rgb(0x4C, 0xC2, 0xFF),
    on_accent: Color32::BLACK,
    ok: Color32::from_rgb(0x6C, 0xCB, 0x5F),
    info: Color32::from_rgb(0x4C, 0xC2, 0xFF),
    warn: Color32::from_rgb(0xFF, 0xC6, 0x5C),
    heat: [
        Color32::from_rgb(0x80, 0x80, 0x84),
        Color32::from_rgb(0x3C, 0xC4, 0x8C),
        Color32::from_rgb(0xF4, 0xC5, 0x52),
        Color32::from_rgb(0xF0, 0x60, 0x4A),
    ],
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
    gold: Color32::from_rgb(0xC5, 0x93, 0x0B),
};

const LIGHT: Palette = Palette {
    ground: Color32::from_rgb(0xE3, 0xEB, 0xE4),
    panel: Color32::from_rgb(0xEA, 0xF0, 0xEA),
    board: Color32::from_rgb(0xF1, 0xF4, 0xEF),
    chip: Color32::from_rgb(0xCC, 0xD9, 0xD0),
    line: Color32::from_rgb(0xA3, 0xBA, 0xAC),
    silk: Color32::from_rgb(0x12, 0x28, 0x1F),
    silk_dim: Color32::from_rgb(0x44, 0x5F, 0x54),
    accent: Color32::from_rgb(0x12, 0x28, 0x1F),
    on_accent: Color32::from_rgb(0xE3, 0xEB, 0xE4),
    ok: Color32::from_rgb(0x1E, 0x86, 0x48),
    info: Color32::from_rgb(0x1D, 0x4F, 0x91),
    warn: Color32::from_rgb(0x7D, 0x4C, 0x00),
    heat: [
        Color32::from_rgb(0xA3, 0xB0, 0xA9),
        Color32::from_rgb(0x2F, 0xA4, 0x68),
        Color32::from_rgb(0xDE, 0x97, 0x14),
        Color32::from_rgb(0xDC, 0x3C, 0x30),
    ],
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
    gold: Color32::from_rgb(0x96, 0x68, 0x00),
};

// The same with the colors of the Task Manager for the nodes: processor, network, disk and
// graphics card. The purple is a bit darker here, to keep apart from the light blue.
const DARK_WINDOWS: Palette = Palette {
    nodes: [
        Color32::from_rgb(0x39, 0xB8, 0xE3),
        Color32::from_rgb(0xF5, 0x62, 0x8E),
        Color32::from_rgb(0x84, 0xC7, 0x18),
        Color32::from_rgb(0xC4, 0x55, 0xD6),
        Color32::from_rgb(0xE8, 0x91, 0x2D),
        Color32::from_rgb(0x5C, 0x9E, 0xFA),
        Color32::from_rgb(0xD9, 0xB3, 0x2B),
        Color32::from_rgb(0x8E, 0x7B, 0xF0),
    ],
    ..DARK
};

const LIGHT_WINDOWS: Palette = Palette {
    nodes: [
        Color32::from_rgb(0x0A, 0x86, 0xB4),
        Color32::from_rgb(0xC4, 0x2A, 0x64),
        Color32::from_rgb(0x5B, 0x8F, 0x0A),
        Color32::from_rgb(0x8E, 0x32, 0xAC),
        Color32::from_rgb(0xB2, 0x5E, 0x00),
        Color32::from_rgb(0x2F, 0x6F, 0xD0),
        Color32::from_rgb(0x8A, 0x72, 0x00),
        Color32::from_rgb(0x6A, 0x55, 0xD0),
    ],
    ..LIGHT
};

impl Palette {
    pub fn of(ui: &egui::Ui) -> &'static Self {
        let colors = ui.data(|d| d.get_temp(egui::Id::NULL)).unwrap_or_default();
        Self::with(ui.visuals().dark_mode, colors)
    }

    pub fn with(dark: bool, colors: NodeColors) -> &'static Self {
        match (dark, colors) {
            (true, NodeColors::Original) => &DARK,
            (true, NodeColors::Windows) => &DARK_WINDOWS,
            (false, NodeColors::Original) => &LIGHT,
            (false, NodeColors::Windows) => &LIGHT_WINDOWS,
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

    pub fn level(&self, level: Level) -> Color32 {
        match level {
            Level::Ok => self.ok,
            Level::Info => self.info,
            Level::Warn => self.warn,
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

/// From then on, `Palette::of` has these colors for the nodes.
pub fn set_node_colors(ctx: &egui::Context, colors: NodeColors) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, colors));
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
        (
            "icons",
            &include_bytes!("../../assets/fonts/FluentIcons.ttf")[..],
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
    // Nothing moves for who turned off the animations of the system.
    let time = if animations_on() { 0.16 } else { 0.0 };
    ctx.all_styles_mut(|style| style.animation_time = time);
}

#[cfg(windows)]
fn animations_on() -> bool {
    use windows::core::BOOL;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut on = BOOL(1);
    // SAFETY: this query writes a BOOL, and `on` lives longer than the call. If it fails,
    // `on` stays as it was.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            Default::default(),
        )
    };
    on.as_bool()
}

/// Linux has no common place to ask.
#[cfg(not(windows))]
fn animations_on() -> bool {
    true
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
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.warn;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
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
    fn text_and_marks_stand_out_in_every_theme() {
        for p in [&DARK, &DARK_WINDOWS, &LIGHT, &LIGHT_WINDOWS] {
            for behind in [p.ground, p.panel, p.board] {
                for text in [p.silk, p.silk_dim, p.warn, p.accent] {
                    assert!(contrast(text, behind) >= 4.5, "{text:?} on {behind:?}");
                }
                for id in 0..8 {
                    assert!(contrast(p.node(id), behind) >= 3.0, "node {id}");
                }
                assert!(contrast(p.ok, behind) >= 3.0 && contrast(p.info, behind) >= 3.0);
            }
            assert!(contrast(p.on_accent, p.accent) >= 4.5);
            for d in 10..=32 {
                assert!(contrast(HEAT_INK, p.distance(d)) >= 4.5, "distance {d}");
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
    fn the_colors_of_the_nodes_can_be_chosen() {
        let ctx = egui::Context::default();
        let first = || {
            let mut color = Color32::PLACEHOLDER;
            let mut output = ctx.run_ui(Default::default(), |ui| color = Palette::of(ui).node(0));
            output.textures_delta.clear();
            color
        };
        ctx.set_theme(Theme::Dark);
        assert_eq!(first(), DARK.node(0));
        set_node_colors(&ctx, NodeColors::Windows);
        assert_eq!(first(), DARK_WINDOWS.node(0));
        ctx.set_theme(Theme::Light);
        assert_eq!(first(), LIGHT_WINDOWS.node(0));
    }

    #[test]
    fn node_colors_start_over_after_eight() {
        assert_eq!(DARK.node(13), DARK.node(5));
        assert_ne!(DARK.node(0), DARK.node(1));
    }
}
