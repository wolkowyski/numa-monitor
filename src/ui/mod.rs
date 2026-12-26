//! The window (egui).

mod board;
mod cards;
mod chart;
mod icons;
mod modules;
mod programs;
mod settings;
mod theme;
mod traffic;
mod widgets;

use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, emath::easing, vec2, Align, Key, Layout, Modifiers, RichText, ThemePreference, Vec2,
    ViewportCommand, WindowLevel,
};

use crate::channels::{layout, ChannelLayout};
use crate::cli::Renderer;
use crate::diagnose::{describe_live, live, LiveState};
use crate::i18n::{detect_lang, texts, Lang, Texts};
use crate::model::{Sample, Topology};
use crate::programs::Scanner;
use crate::provider::demo::DemoProfile;
use crate::provider::{create_provider, scan_programs};
use crate::report::{cpu_label, to_markdown, VERSION};
use crate::sampler::{Sampler, State};
use crate::verdict::{describe, evaluate, Level};
use board::Board;
use cards::Cards;
use chart::Metric;
use icons::{SIDE, SMALL_SIDE};
use settings::{NodeColors, NodesView, Settings, HISTORY_WINDOWS, INTERVALS_MS};
use theme::{bold, Palette, BODY, HEADING, TITLE};
use widgets::{led, paragraph, small, swatch, text_width};

const SETTINGS_KEY: &str = "settings";
const PROJECT_URL: &str = "https://github.com/wolkowyski/numa-monitor";

const FULL_SIZE: Vec2 = vec2(1000.0, 740.0);
const MIN_FULL_SIZE: Vec2 = vec2(760.0, 480.0);
const MINI_WIDTH: f32 = 380.0;
const MIN_MINI_SIZE: Vec2 = vec2(MINI_WIDTH, 120.0);
/// How much larger everything gets in a large window, at most. Without it, a full screen has
/// the same small texts and very long bars and charts.
const MAX_FIT: f32 = 1.35;
/// Smallest height of the chart under the board, and the one of its title and margins.
const MIN_CHART: f32 = 108.0;
const AROUND_CHART: f32 = 34.0;
/// How long the nodes take to fill up when the window opens, in seconds.
const OPENING: f32 = 0.7;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Nodes,
    History,
    Modules,
    Programs,
    Traffic,
}

pub fn run_gui(
    demo: Option<DemoProfile>,
    renderer: Renderer,
    lang: Option<Lang>,
) -> anyhow::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(FULL_SIZE)
        .with_min_inner_size(MIN_MINI_SIZE)
        .with_title(texts(lang.unwrap_or_else(detect_lang)).app_title)
        .with_app_id("numa-monitor");
    let icon = include_bytes!("../../assets/icon.png");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(icon) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: native_renderer(renderer),
        ..Default::default()
    };
    eframe::run_native(
        "numa-monitor",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, demo, lang)))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn native_renderer(r: Renderer) -> eframe::Renderer {
    match r {
        #[cfg(windows)]
        Renderer::Wgpu => eframe::Renderer::Wgpu,
        // wgpu only comes with the Windows build; Linux always uses OpenGL.
        _ => eframe::Renderer::Glow,
    }
}

/// What the window was last told, to send a command only when something changes.
#[derive(PartialEq, Clone, Copy)]
struct Window {
    title: &'static str,
    on_top: bool,
    mini: bool,
    theme: ThemePreference,
}

struct App {
    settings: Settings,
    /// Language of the system, or the one asked for with `--lang`.
    default_lang: Lang,
    forced_lang: bool,
    sampler: Sampler,
    scanner: Scanner,
    window: Option<Window>,
    tab: Tab,
    show_settings: bool,
    show_detail: bool,
    /// When the nodes were first drawn.
    opened_at: Option<Instant>,
    copied_at: Option<Instant>,
    /// State of the "right now" line (hysteresis between samples).
    live_state: LiveState,
}

/// Everything a frame needs, once there is a first sample.
struct Frame<'a> {
    state: &'a State,
    topo: &'a Topology,
    sample: &'a Sample,
    channels: ChannelLayout,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        demo: Option<DemoProfile>,
        lang: Option<Lang>,
    ) -> Self {
        let settings = cc
            .storage
            .and_then(|s| eframe::get_value::<Settings>(s, SETTINGS_KEY))
            .unwrap_or_default()
            .sanitized();
        Self::with(&cc.egui_ctx, settings, demo, lang)
    }

    fn with(
        ctx: &egui::Context,
        settings: Settings,
        demo: Option<DemoProfile>,
        lang: Option<Lang>,
    ) -> Self {
        theme::install(ctx);
        // `update_zoom` does it, together with the size of the window.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let ctx = ctx.clone();
        Self {
            default_lang: lang.unwrap_or_else(detect_lang),
            forced_lang: lang.is_some(),
            sampler: Sampler::start(
                move || create_provider(demo),
                settings.interval_ms,
                move || ctx.request_repaint(),
            ),
            scanner: Scanner::new(move || scan_programs(demo)),
            settings,
            window: None,
            tab: Tab::Nodes,
            show_settings: false,
            show_detail: false,
            opened_at: None,
            copied_at: None,
            live_state: LiveState::default(),
        }
    }

    fn lang(&self) -> Lang {
        match self.settings.lang {
            Some(lang) if !self.forced_lang => lang,
            _ => self.default_lang,
        }
    }

    /// Everything grows with the window, in steps so that the letters are not drawn again for
    /// every pixel. Ctrl and + or - go on top of that.
    fn update_zoom(&mut self, ctx: &egui::Context) {
        use egui::gui_zoom::kb_shortcuts::{ZOOM_IN, ZOOM_IN_SECONDARY, ZOOM_OUT, ZOOM_RESET};
        let pressed = |keys| ctx.input_mut(|i| i.consume_shortcut(keys));
        let mut zoom = self.settings.zoom;
        if pressed(&ZOOM_RESET) {
            zoom = 1.0;
        }
        if pressed(&ZOOM_IN) || pressed(&ZOOM_IN_SECONDARY) {
            zoom += 0.1;
        }
        if pressed(&ZOOM_OUT) {
            zoom -= 0.1;
        }
        self.settings.zoom = zoom.clamp(0.5, 3.0);
        let size = ctx.content_rect().size() * ctx.zoom_factor() / self.settings.zoom;
        let fit = if self.settings.mini { 1.0 } else { fit(size) };
        ctx.set_zoom_factor(self.settings.zoom * fit);
    }

    /// A size without what the window adds to the zoom, in the points of this frame.
    fn points(&self, ctx: &egui::Context, size: Vec2) -> Vec2 {
        size * self.settings.zoom / ctx.zoom_factor()
    }

    /// Title, theme, smallest size and "always on top", when they change.
    fn update_window(&mut self, ctx: &egui::Context, t: &Texts) {
        let wanted = Window {
            title: t.app_title,
            on_top: self.settings.always_on_top || self.settings.mini,
            mini: self.settings.mini,
            theme: self.settings.theme,
        };
        if self.window == Some(wanted) {
            return;
        }
        self.window = Some(wanted);
        ctx.set_theme(wanted.theme);
        ctx.send_viewport_cmd(ViewportCommand::Title(wanted.title.into()));
        let smallest = if wanted.mini {
            MIN_MINI_SIZE
        } else {
            MIN_FULL_SIZE
        };
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(self.points(ctx, smallest)));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if wanted.on_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
    }

    fn set_mini(&mut self, ctx: &egui::Context, mini: bool) {
        if mini {
            if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
                let size = rect.size() * ctx.zoom_factor() / self.settings.zoom;
                self.settings.full_size = size.max(MIN_FULL_SIZE);
            }
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        } else {
            let size = self.points(ctx, self.settings.full_size);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
        self.settings.mini = mini;
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SETTINGS_KEY, &self.settings);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl App {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let t = texts(self.lang());
        self.update_zoom(&ctx);
        self.update_window(&ctx, t);
        theme::set_node_colors(&ctx, self.settings.node_colors);

        let state = self.sampler.state();
        let (Some(topo), Some(sample)) = (&state.topology, &state.latest) else {
            egui::CentralPanel::default().show(ui, |ui| waiting(ui, t, state.error.as_deref()));
            return;
        };
        let frame = Frame {
            state: &state,
            topo,
            sample,
            channels: layout(&topo.memory, topo, Some(sample)),
        };
        if self.settings.mini {
            self.mini(ui, t, &frame);
            return;
        }
        self.shortcuts(&ctx, &frame);
        let margin = egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 10));
        let ground = Palette::of(ui).ground;
        egui::Panel::top("header")
            .frame(margin.fill(ground))
            .show(ui, |ui| self.header(ui, t, &frame));
        egui::Panel::bottom("controls")
            .frame(margin.fill(ground))
            .show(ui, |ui| self.controls(ui, t, &state));
        egui::CentralPanel::default()
            .frame(margin.fill(ground))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(self.tab as u8)
                    .auto_shrink(false)
                    .show(ui, |ui| self.content(ui, t, &frame));
            });
        if self.show_settings {
            self.settings_window(&ctx, t);
        }
        if let Some(age) = self.copied_ago() {
            icons::toast(&ctx, t.copied, age);
        }
    }

    /// How long ago the report was copied, while there is something to say about it.
    fn copied_ago(&self) -> Option<f32> {
        let age = self.copied_at?.elapsed().as_secs_f32();
        (age < icons::TOAST).then_some(age)
    }
}

/// How much larger to draw in a window of that size: as it is up to the normal one.
fn fit(size: Vec2) -> f32 {
    const STEP: f32 = 0.05;
    let ratio = (size / FULL_SIZE).min_elem().clamp(1.0, MAX_FIT);
    // The margin is for a size that comes back from pixels a hair smaller.
    ((ratio + 0.001) / STEP).floor() * STEP
}

/// Before the first sample, or when the provider could not open.
fn waiting(ui: &mut egui::Ui, t: &Texts, error: Option<&str>) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.35);
        match error {
            Some(error) => {
                ui.label(RichText::new(t.start_error).font(bold(HEADING)));
                ui.label(error);
            }
            None => {
                small(ui, t.waiting);
                ui.add_space(8.0);
                icons::skeleton(ui, 2, 72.0);
            }
        }
    });
}

/// The same sample with only that share of its load, for the nodes to fill up as the window
/// opens.
fn part_of(sample: &Sample, share: f32) -> Sample {
    let part = |bytes: u64| (bytes as f64 * f64::from(share)) as u64;
    let mut sample = sample.clone();
    for mem in sample.nodes.iter_mut().map(|n| &mut n.mem) {
        let used = mem.used().unwrap_or(0);
        mem.available += used - part(used);
        mem.cached = mem.cached.map(part);
    }
    for cpu in &mut sample.cpus {
        cpu.usage_pct = cpu.usage_pct.map(|pct| pct * share);
    }
    sample
}

impl App {
    fn tabs(&self, t: &'static Texts, f: &Frame) -> Vec<(Tab, &'static str)> {
        let mut tabs = vec![
            (Tab::Nodes, t.tab_nodes),
            (Tab::History, t.tab_history),
            (Tab::Modules, t.tab_modules),
            (Tab::Programs, t.tab_programs),
        ];
        if traffic::available(f.topo, f.sample) {
            tabs.push((Tab::Traffic, t.tab_traffic));
        }
        tabs
    }

    /// Ctrl+1 to Ctrl+5 for the tabs, Esc to close the settings.
    fn shortcuts(&mut self, ctx: &egui::Context, f: &Frame) {
        let tabs = self.tabs(texts(self.lang()), f);
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        for ((tab, _), key) in tabs.iter().zip(keys) {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key)) {
                self.tab = *tab;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.show_settings = false;
        }
        if !tabs.iter().any(|(tab, _)| *tab == self.tab) {
            self.tab = Tab::Nodes;
        }
    }

    /// The verdict, what is going on right now, the machine and the tabs.
    fn header(&mut self, ui: &mut egui::Ui, t: &'static Texts, f: &Frame) {
        let lang = self.lang();
        let (line, state) = live(f.topo, f.sample, &f.channels, self.live_state);
        self.live_state = state;
        let now = line.map(|l| (l.level, describe_live(&l, lang)));
        let findings = describe(&evaluate(f.topo), lang);
        for (i, (level, title, detail)) in findings.iter().enumerate() {
            self.headline(ui, t, f, *level, title, i == 0);
            if *level == Level::Warn {
                paragraph(ui, detail.as_str());
            }
        }
        let text = now
            .as_ref()
            .map(|(level, (text, _))| (*level, text.as_str()));
        self.now_line(ui, t, text);
        if self.show_detail {
            paragraph(ui, findings[0].2.as_str());
            if let Some((_, (_, Some(detail)))) = &now {
                paragraph(ui, detail.as_str());
            }
        }
        ui.add_space(6.0);

        // The machine goes next to the tabs, or over them when there is no room.
        let machine = format!("{} · {}", cpu_label(f.topo, lang), f.topo.os);
        let tabs = self.tabs(t, f);
        let spacing = ui.spacing();
        let around = 2.0 * spacing.button_padding.x + spacing.item_spacing.x;
        let used: f32 = tabs
            .iter()
            .map(|(_, name)| text_width(ui, name, theme::regular(BODY)) + around)
            .sum();
        let needed = text_width(ui, &machine, theme::regular(theme::SMALL));
        let beside = used + needed + 12.0 <= ui.available_width();
        if !beside {
            small(ui, machine.as_str());
        }
        ui.horizontal(|ui| {
            for (tab, name) in tabs {
                ui.selectable_value(&mut self.tab, tab, name);
            }
            if beside {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    small(ui, machine);
                });
            }
        });
    }

    /// The title of a finding. The first one shares its line with the buttons.
    fn headline(
        &mut self,
        ui: &mut egui::Ui,
        t: &Texts,
        f: &Frame,
        level: Level,
        title: &str,
        first: bool,
    ) {
        let text = |ui: &mut egui::Ui, size: f32| {
            led(ui, level, if first { 14.0 } else { 10.0 });
            // The largest letter that fits.
            let fits = text_width(ui, title, bold(size)) <= ui.available_width();
            let size = if fits { size } else { TITLE };
            ui.add(egui::Label::new(RichText::new(title).font(bold(size))).wrap());
        };
        if !first {
            ui.horizontal(|ui| text(ui, TITLE));
            return;
        }
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let open = self.show_settings;
                if icons::toggle(ui, icons::SETTINGS, t.settings, SIDE, open).clicked() {
                    self.show_settings = !open;
                }
                if icons::button(ui, icons::MINI_OPEN, t.mini_open, SIDE).clicked() {
                    self.set_mini(&ctx, true);
                }
                if icons::copy(ui, t.copy_report, self.copied_ago()).clicked() {
                    ctx.copy_text(to_markdown(f.topo, f.sample, self.lang()));
                    self.copied_at = Some(Instant::now());
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    text(ui, HEADING);
                });
            });
        });
    }

    /// What is going on right now, and the button for what it all means.
    fn now_line(&mut self, ui: &mut egui::Ui, t: &Texts, now: Option<(Level, &str)>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().interact_size.y = SMALL_SIDE;
            let mut size = BODY;
            if let Some((level, text)) = now {
                // In a narrow window, a smaller letter keeps it all in one line.
                let whole = text_width(ui, text, theme::regular(size)) + SMALL_SIDE;
                let left = ui.available_size_before_wrap().x;
                if whole + 2.0 * ui.spacing().item_spacing.x > left {
                    size = theme::SMALL;
                }
                let color = match level {
                    Level::Warn => Palette::of(ui).level(Level::Warn),
                    _ => Palette::of(ui).silk,
                };
                ui.label(RichText::new(text).size(size).color(color));
            }
            let open = self.show_detail;
            if icons::toggle(ui, icons::HELP, t.verdict_help, SMALL_SIDE, open).clicked() {
                self.show_detail = !open;
            }
        });
    }

    fn content(&mut self, ui: &mut egui::Ui, t: &Texts, f: &Frame) {
        // What has just been opened fades in.
        let ctx = ui.ctx().clone();
        for (tab, _) in self.tabs(texts(self.lang()), f) {
            let shown = ctx.animate_bool(ui.scope_id().with(tab as u8), tab == self.tab);
            if tab == self.tab {
                ui.set_opacity(shown);
            }
        }
        match self.tab {
            Tab::Nodes => self.nodes(ui, t, f),
            Tab::History => self.history(ui, t, f),
            Tab::Modules => modules::show(ui, self.lang(), f.topo, &f.channels),
            Tab::Programs => programs::show(ui, t, f.topo, &self.scanner),
            Tab::Traffic => traffic::show(ui, t, f.topo, f.sample),
        }
    }

    fn history(&mut self, ui: &mut egui::Ui, t: &Texts, f: &Frame) {
        ui.horizontal(|ui| {
            small(ui, t.chart_window);
            for secs in HISTORY_WINDOWS {
                let label = t.minutes.replace("{n}", &(secs / 60).to_string());
                ui.selectable_value(&mut self.settings.history_secs, secs, label);
            }
        });
        let window = self.settings.history_secs;
        let height = ((ui.available_height() - 106.0) / 2.0).max(130.0);
        for metric in [Metric::Mem, Metric::Cpu] {
            ui.add_space(8.0);
            let view = chart::View {
                metric,
                window,
                height,
                times: 4,
            };
            chart::show(ui, t, f.topo, &f.state.history, &view);
        }
    }

    /// The nodes, as a board or as cards, and the chart of their memory.
    fn nodes(&mut self, ui: &mut egui::Ui, t: &Texts, f: &Frame) {
        let ctx = ui.ctx().clone();
        let opened = self.opened_at.get_or_insert_with(Instant::now);
        let opened = icons::progress(&ctx, opened.elapsed().as_secs_f32(), OPENING);
        let filling = (opened < 1.0).then(|| part_of(f.sample, easing::cubic_out(opened)));
        let sample = filling.as_ref().unwrap_or(f.sample);
        let history = &f.state.history;
        let settings = &mut self.settings;
        let id = ui.scope_id();
        let board = Board {
            t,
            topo: f.topo,
            sample,
            history,
            channels: &f.channels,
            details: ctx.animate_bool_responsive(id.with("details"), settings.details),
        };
        nodes_bar(ui, t, settings, &board);
        ui.add_space(2.0);
        let is_cards = settings.nodes_view == NodesView::Cards;
        let cards = ctx.animate_bool(id.with("cards"), is_cards);
        ui.multiply_opacity(if is_cards { cards } else { 1.0 - cards });

        let chart = |ui: &mut egui::Ui, metric, height| {
            let view = chart::View {
                metric,
                window: HISTORY_WINDOWS[0],
                height,
                times: if settings.details { 4 } else { 2 },
            };
            chart::show(ui, t, f.topo, history, &view);
        };
        let space = ui.available_size();
        // As flat as in the normal window, not more.
        let lowest = (space.x / 10.0).clamp(MIN_CHART, 240.0);
        if is_cards {
            Cards {
                t,
                topo: f.topo,
                sample,
                history,
                details: settings.details,
            }
            .show(ui);
        } else if let Some(width) = board.beside_charts(space, lowest + AROUND_CHART) {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    board.show(ui, space.y);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    let height = space.y / 2.0 - AROUND_CHART;
                    chart(ui, Metric::Mem, height);
                    ui.add_space(8.0);
                    chart(ui, Metric::Cpu, height);
                });
            });
            return;
        } else {
            board.show(ui, space.y - lowest - AROUND_CHART);
        }
        let left = ui.available_height() - AROUND_CHART;
        ui.add_space(4.0);
        chart(ui, Metric::Mem, left.clamp(lowest, 360.0));
    }

    /// The bar at the bottom: interval, recording and problems.
    fn controls(&mut self, ui: &mut egui::Ui, t: &Texts, state: &State) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if state.csv_path.is_some() {
                if icons::toggle(ui, icons::STOP, t.stop_csv, SIDE, true).clicked() {
                    self.sampler.stop_csv();
                }
            } else if icons::toggle(ui, icons::RECORD, t.record_csv, SIDE, false).clicked() {
                self.sampler.start_csv(&self.settings.csv_dir);
            }
            if icons::button(ui, icons::FOLDER, t.open_folder, SIDE).clicked() {
                open_folder(&self.settings.csv_dir);
            }
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let picker = self.interval_picker(ui);
                let label = icons::label(ui, icons::TIMER, t.interval);
                picker.labelled_by(label.id).on_hover_text(t.interval);
                ui.add_space(8.0);
                let on = self.settings.always_on_top;
                if icons::toggle(ui, icons::PIN, t.always_on_top, SIDE, on).clicked() {
                    self.settings.always_on_top = !on;
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    self.status(ui, t, state);
                });
            });
        });
    }

    fn status(&self, ui: &mut egui::Ui, t: &Texts, state: &State) {
        let interval = Duration::from_millis(self.settings.interval_ms);
        // A reading that takes several intervals means something is stuck.
        let patience = interval * 3 + Duration::from_secs(1);
        let age = state
            .latest
            .as_ref()
            .and_then(|s| (chrono::Local::now() - s.at).to_std().ok())
            .unwrap_or_default();
        // The seconds go on when no reading arrives. A bit late, so that a reading that comes
        // every second does not make the window draw twice.
        let next_second = Duration::from_millis(age.as_secs() * 1000 + 1200);
        ui.ctx().request_repaint_after(next_second - age);
        let (level, text) = if let Some(e) = &state.error {
            (Level::Warn, t.read_error.replace("{err}", e))
        } else if age > patience {
            let secs = age.as_secs().to_string();
            (Level::Warn, t.stale.replace("{s}", &secs))
        } else if let Some(e) = &state.csv_error {
            (Level::Warn, t.csv_error.replace("{err}", e))
        } else if let Some(path) = &state.csv_path {
            let path = path.display().to_string();
            (Level::Ok, t.recording_to.replace("{path}", &path))
        } else {
            if self.settings.details {
                let secs = age.as_secs().to_string();
                small(ui, t.updated_ago.replace("{s}", &secs));
            }
            return;
        };
        ui.spacing_mut().item_spacing.x = 8.0;
        led(ui, level, 10.0);
        ui.add(egui::Label::new(RichText::new(&text).size(theme::SMALL)).truncate())
            .on_hover_text(text);
    }

    fn interval_picker(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let label = |ms: u64| format!("{} s", ms as f64 / 1000.0);
        egui::ComboBox::from_id_salt("interval")
            .width(72.0)
            .selected_text(label(self.settings.interval_ms))
            .show_ui(ui, |ui| {
                for ms in INTERVALS_MS {
                    if ui
                        .selectable_value(&mut self.settings.interval_ms, ms, label(ms))
                        .clicked()
                    {
                        self.sampler.set_interval(ms);
                    }
                }
            })
            .response
    }

    /// Only the nodes, in a small window that stays on top of the others.
    fn mini(&mut self, ui: &mut egui::Ui, t: &Texts, f: &Frame) {
        let ctx = ui.ctx().clone();
        let p = Palette::of(ui);
        let frame = egui::Frame::new().inner_margin(12.0).fill(p.ground);
        let content = egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            board::strip(ui, t, f.topo, f.sample);
            let (line, state) = live(f.topo, f.sample, &f.channels, self.live_state);
            self.live_state = state;
            // Always room for two lines, so the window does not jump.
            let size = vec2(ui.available_width(), 36.0);
            let right = Layout::right_to_left(Align::Center);
            let row = ui.allocate_ui_with_layout(size, right, |ui| {
                let back = icons::button(ui, icons::MINI_CLOSE, t.mini_close, SIDE);
                let Some(line) = &line else { return back };
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    led(ui, line.level, 10.0);
                    let (text, _) = describe_live(line, self.lang());
                    ui.add(egui::Label::new(RichText::new(text).size(theme::SMALL)).wrap());
                });
                back
            });
            if row.inner.clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.set_mini(&ctx, false);
            }
            row.response.rect.bottom() + 12.0 - ui.ctx().content_rect().top()
        });
        // As tall as what it shows, which depends on the number of nodes.
        let size = vec2(MINI_WIDTH, content.inner);
        let current = ctx.input(|i| i.viewport().inner_rect).map(|r| r.size());
        if self.settings.mini && current.is_some_and(|c| (c - size).length() > 2.0) {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context, t: &Texts) {
        let mut open = true;
        egui::Window::new(RichText::new(t.settings).font(bold(TITLE)))
            .id(egui::Id::unique("settings"))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let s = &mut self.settings;
                egui::Grid::new("settings_grid")
                    .num_columns(2)
                    .spacing([20.0, 10.0])
                    .show(ui, |ui| {
                        ui.label(t.language);
                        ui.horizontal(|ui| {
                            let before = s.lang;
                            ui.selectable_value(&mut s.lang, None, t.from_system);
                            ui.selectable_value(&mut s.lang, Some(Lang::Es), "Español");
                            ui.selectable_value(&mut s.lang, Some(Lang::En), "English");
                            // Choosing here beats the `--lang` of this session.
                            self.forced_lang &= before == s.lang;
                        });
                        ui.end_row();
                        ui.label(t.theme);
                        ui.horizontal(|ui| {
                            for (theme, name) in [
                                (ThemePreference::System, t.from_system),
                                (ThemePreference::Dark, t.theme_dark),
                                (ThemePreference::Light, t.theme_light),
                            ] {
                                ui.selectable_value(&mut s.theme, theme, name);
                            }
                        });
                        ui.end_row();
                        ui.label(t.node_colors);
                        node_colors(ui, t, &mut s.node_colors);
                        ui.end_row();
                        let label = ui.label(t.csv_folder);
                        let mut dir = s.csv_dir.display().to_string();
                        let edit = egui::TextEdit::singleline(&mut dir).desired_width(320.0);
                        if ui.add(edit).labelled_by(label.id).changed() {
                            s.csv_dir = dir.into();
                        }
                        ui.end_row();
                    });
                ui.separator();
                ui.label(RichText::new(format!("{} {VERSION}", t.app_title)).font(bold(BODY)));
                small(ui, t.about);
                ui.hyperlink_to(t.project_page, PROJECT_URL);
            });
        self.show_settings &= open;
    }
}

/// Over the nodes: what the colors mean, whether to say everything, and how to draw them.
fn nodes_bar(ui: &mut egui::Ui, t: &Texts, settings: &mut Settings, board: &Board) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = SMALL_SIDE;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let view = &mut settings.nodes_view;
            let views = [
                (NodesView::Board, icons::BOARD, t.view_board),
                (NodesView::Cards, icons::CARDS, t.view_cards),
            ];
            icons::switch(ui, view, views);
            let on = settings.details;
            if icons::toggle(ui, icons::INFO, t.details, SMALL_SIDE, on).clicked() {
                settings.details = !on;
            }
            let left = Layout::left_to_right(Align::Center).with_main_wrap(true);
            ui.with_layout(left, |ui| match view {
                NodesView::Board => board.legend(ui),
                NodesView::Cards => board::heat_legend(ui, t),
            });
        });
    });
}

/// Each choice with a sample of its colors.
fn node_colors(ui: &mut egui::Ui, t: &Texts, value: &mut NodeColors) {
    ui.horizontal(|ui| {
        for (colors, name) in [
            (NodeColors::Original, t.colors_original),
            (NodeColors::Windows, "Windows"),
        ] {
            ui.selectable_value(value, colors, name);
            let palette = Palette::with(ui.visuals().dark_mode, colors);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for id in 0..4 {
                    swatch(ui, palette.node(id));
                }
            });
            ui.add_space(8.0);
        }
    });
}

fn open_folder(dir: &Path) {
    // It may not exist yet. If it cannot be created, recording says why.
    let _ = std::fs::create_dir_all(dir);
    let program = if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    if let Ok(mut child) = std::process::Command::new(program).arg(dir).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MemoryInfo, MemoryUnavailable};
    use crate::provider::demo::DemoProvider;
    use crate::provider::NumaProvider;
    use eframe::egui::{pos2, Event, Pos2, RawInput, Rect, Shape};

    /// Draws a frame without a window and returns the texts in it. None of them may be cut by
    /// the right edge.
    fn frame(ctx: &egui::Context, app: &mut App, size: Vec2, pointer: Pos2) -> Vec<String> {
        press(ctx, app, size, vec![Event::PointerMoved(pointer)])
    }

    fn press(ctx: &egui::Context, app: &mut App, size: Vec2, events: Vec<Event>) -> Vec<String> {
        // The size of the window does not change with the zoom, but its points do.
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size / ctx.zoom_factor())),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        output.textures_delta.clear();
        let edge = ctx.content_rect().right() + 0.5;
        let mut texts = Vec::new();
        let mut shapes: Vec<Shape> = output.shapes.into_iter().map(|s| s.shape).collect();
        while let Some(shape) = shapes.pop() {
            match shape {
                Shape::Text(t) if !t.galley.text().is_empty() => {
                    let (text, right) = (t.galley.text(), t.visual_bounding_rect().right());
                    assert!(right <= edge, "{text:?} ends at {right} of {edge}");
                    texts.push(text.to_string());
                }
                Shape::Vec(inner) => shapes.extend(inner),
                _ => {}
            }
        }
        texts
    }

    fn app(ctx: &egui::Context, demo: DemoProfile, lang: Lang) -> App {
        let settings = Settings {
            interval_ms: 1,
            ..Settings::default()
        };
        let mut app = App::with(ctx, settings, Some(demo), Some(lang));
        while app.sampler.state().history.series(0).len() < 5 {
            std::thread::sleep(Duration::from_millis(5));
        }
        app.sampler.set_interval(60_000);
        app.show_detail = true;
        app
    }

    #[test]
    fn every_view_draws_with_the_pointer_anywhere() {
        for demo in [DemoProfile::Mixed, DemoProfile::Single, DemoProfile::Server] {
            for lang in [Lang::Es, Lang::En] {
                let ctx = egui::Context::default();
                let mut app = app(&ctx, demo, lang);
                let screens = [vec2(1920.0, 1040.0), vec2(5120.0, 1440.0)];
                for size in [FULL_SIZE, MIN_FULL_SIZE].into_iter().chain(screens) {
                    for (tab, view) in [
                        (Tab::Nodes, NodesView::Board),
                        (Tab::Nodes, NodesView::Cards),
                        (Tab::History, NodesView::Board),
                        (Tab::Modules, NodesView::Board),
                        (Tab::Programs, NodesView::Board),
                        (Tab::Traffic, NodesView::Board),
                    ] {
                        app.tab = tab;
                        app.settings.nodes_view = view;
                        let mut texts = Vec::new();
                        for i in 0..40 {
                            app.settings.details = i >= 20;
                            let at = pos2((i * 97 % 1000) as f32, (i * 53 % 740) as f32);
                            texts = frame(&ctx, &mut app, size, at);
                        }
                        assert!(texts.len() > 10, "{demo:?} {:?}", tab as u8);
                        let odd = texts.iter().find(|t| t.contains('{') || t.contains('}'));
                        assert_eq!(odd, None);
                    }
                }
            }
        }
    }

    /// What a screen reader finds, and where.
    fn names(ctx: &egui::Context, app: &mut App) -> Vec<(String, Pos2)> {
        ctx.enable_accesskit();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, FULL_SIZE)),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update;
        let nodes = update.expect("it is on").nodes.into_iter();
        let named = nodes.filter_map(|(_, node)| {
            let name = node.label().or(node.value())?.to_string();
            let at = node.bounds()?;
            let center = pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
            Some((name, center))
        });
        named.collect()
    }

    fn click(ctx: &egui::Context, app: &mut App, name: &str) -> Vec<String> {
        let names = names(ctx, app);
        let found = names.iter().find(|(n, _)| n == name);
        let (_, pos) = found.unwrap_or_else(|| panic!("no {name:?} in {names:?}"));
        for pressed in [true, false] {
            let button = Event::PointerButton {
                pos: *pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            press(ctx, app, FULL_SIZE, vec![Event::PointerMoved(*pos), button]);
        }
        frame(ctx, app, FULL_SIZE, *pos)
    }

    /// No buttons with text, but each one still has a name and does what it says.
    #[test]
    fn icons_have_a_name_and_work() {
        let ctx = egui::Context::default();
        let mut app = app(&ctx, DemoProfile::Mixed, Lang::En);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let names: Vec<String> = names(&ctx, &mut app).into_iter().map(|n| n.0).collect();
        for name in ["Record CSV", "Open folder", "Measure every", "Board"] {
            assert!(names.iter().any(|n| n == name), "{name:?} in {names:?}");
        }
        // The question mark of the memory-only node says it all, with no pointer.
        assert!(names.iter().any(|n| n.starts_with("It has no cores")));

        app.show_detail = false;
        assert!(click(&ctx, &mut app, "Copy report").contains(&"Report copied".into()));
        click(&ctx, &mut app, "What it means");
        assert!(app.show_detail);
        click(&ctx, &mut app, "Cards");
        assert_eq!(app.settings.nodes_view, NodesView::Cards);
        click(&ctx, &mut app, "More info");
        assert!(app.settings.details);
        click(&ctx, &mut app, "Always on top");
        assert!(app.settings.always_on_top);
        click(&ctx, &mut app, "Settings");
        assert!(app.show_settings);
        app.show_settings = false;
        click(&ctx, &mut app, "Mini view");
        assert!(app.settings.mini);
        click(&ctx, &mut app, "Full window");
        assert!(!app.settings.mini);
    }

    /// What is not needed all the time is a click away, or under the pointer. Never lost.
    #[test]
    fn the_details_of_a_node_are_at_hand() {
        const DETAILS: [&str; 5] = ["Available", "Cache", "Free", "Modified", "Peak"];
        let ctx = egui::Context::default();
        let mut app = app(&ctx, DemoProfile::Mixed, Lang::En);
        app.show_detail = false;
        ctx.all_styles_mut(|style| {
            style.animation_time = 0.0;
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let all = |texts: &[String]| DETAILS.iter().all(|d| texts.iter().any(|t| t == d));
        for view in [NodesView::Board, NodesView::Cards] {
            app.settings.nodes_view = view;
            app.settings.details = false;
            let look = |app: &mut App, at| {
                frame(&ctx, app, FULL_SIZE, at);
                frame(&ctx, app, FULL_SIZE, at)
            };
            let closed = look(&mut app, pos2(1.0, 1.0));
            assert!(!DETAILS.iter().any(|d| closed.iter().any(|t| t == d)));
            for wanted in [
                "AMD Ryzen 5 7600 6-Core Processor · Demo",
                "threads",
                "memory only",
                "GiB in use",
            ] {
                let found = closed.iter().any(|t| t.contains(wanted));
                assert!(found, "{wanted:?} in {view:?}: {closed:?}");
            }
            let mut points = (100..400).step_by(10).map(|y| pos2(400.0, y as f32));
            assert!(points.any(|at| all(&look(&mut app, at))), "{view:?}");

            app.settings.details = true;
            let open = look(&mut app, pos2(1.0, 1.0));
            // On the cards, the cache and the free memory are next to their colors.
            let open = open.iter().map(|t| match t {
                t if t.starts_with("cache ") => "Cache".to_string(),
                t if t.starts_with("free ") => "Free".to_string(),
                t => t.clone(),
            });
            let open: Vec<String> = open.collect();
            assert!(all(&open), "{view:?}: {open:?}");
            for wanted in ["-1:30", "Updated 0\u{a0}s ago"] {
                assert!(open.iter().any(|t| t == wanted), "{wanted:?} in {view:?}");
            }
        }
    }

    #[test]
    fn the_nodes_fill_up_without_changing_size() {
        let (_, sample) = machine(DemoProfile::Mixed);
        assert_eq!(part_of(&sample, 1.0), sample);
        let half = part_of(&sample, 0.5);
        for (part, whole) in half.nodes.iter().zip(&sample.nodes) {
            assert_eq!(part.mem.total, whole.mem.total);
            assert_eq!(part.mem.used(), whole.mem.used().map(|used| used / 2));
        }
    }

    #[test]
    fn everything_grows_with_the_window() {
        for (size, expected) in [
            (MIN_FULL_SIZE, 1.0),
            (FULL_SIZE, 1.0),
            // Wide but low: it grows only as much as both sides allow.
            (vec2(1900.0, 740.0), 1.0),
            (vec2(1100.0, 814.0), 1.1),
            (vec2(3840.0, 2160.0), MAX_FIT),
        ] {
            assert!((fit(size) - expected).abs() < 0.001, "{size:?}");
        }

        // The keys go on top of that, and the mini view only has the keys.
        let ctx = egui::Context::default();
        let mut app = app(&ctx, DemoProfile::Mixed, Lang::En);
        let large = vec2(1920.0, 1040.0);
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        press(&ctx, &mut app, large, vec![key(Key::Minus)]);
        for _ in 0..3 {
            frame(&ctx, &mut app, large, pos2(1.0, 1.0));
        }
        assert_eq!(app.settings.zoom, 0.9);
        assert!((ctx.zoom_factor() - 0.9 * MAX_FIT).abs() < 0.001);
        app.set_mini(&ctx, true);
        for _ in 0..3 {
            frame(&ctx, &mut app, vec2(MINI_WIDTH, 200.0), pos2(1.0, 1.0));
        }
        assert_eq!(ctx.zoom_factor(), 0.9);
        press(&ctx, &mut app, MIN_MINI_SIZE, vec![key(Key::Num0)]);
        assert_eq!(app.settings.zoom, 1.0);
    }

    #[test]
    fn mini_view_shows_every_node_and_goes_back() {
        let ctx = egui::Context::default();
        let mut app = app(&ctx, DemoProfile::Mixed, Lang::En);
        app.set_mini(&ctx, true);
        let texts = frame(&ctx, &mut app, vec2(MINI_WIDTH, 200.0), pos2(1.0, 1.0));
        assert!(["Node 0", "Node 1"]
            .iter()
            .all(|n| texts.contains(&n.to_string())));
        app.set_mini(&ctx, false);
        let texts = frame(&ctx, &mut app, FULL_SIZE, pos2(1.0, 1.0));
        assert!(texts.contains(&"RAM in use".to_string()));
    }

    /// A machine made up for a test.
    struct Fixed(Topology, Sample);

    impl NumaProvider for Fixed {
        fn topology(&self) -> anyhow::Result<Topology> {
            Ok(self.0.clone())
        }
        fn sample(&mut self) -> anyhow::Result<Sample> {
            Ok(self.1.clone())
        }
    }

    fn machine(profile: DemoProfile) -> (Topology, Sample) {
        let mut p = DemoProvider::new(profile, 1);
        (p.topology().unwrap(), p.sample().unwrap())
    }

    #[test]
    fn odd_machines_draw_in_every_view() {
        // Windows without its counters: only the available memory is known.
        let (topo, mut no_totals) = machine(DemoProfile::Mixed);
        for n in &mut no_totals.nodes {
            n.mem.total = None;
            n.mem.cached = None;
            n.mem.free = None;
        }
        let no_totals = (topo, no_totals);

        // Cores without memory, and a node that never sent a sample.
        let mut uneven = machine(DemoProfile::Server);
        uneven.0.nodes[1].has_memory = false;
        uneven.1.nodes[1].mem.total = Some(0);
        uneven.1.nodes.remove(3);

        // 384 threads, 1.5 TiB per node and 24 modules, some of them without data.
        let mut huge = machine(DemoProfile::Server);
        for (i, n) in huge.0.nodes.iter_mut().enumerate() {
            let first = i as u32 * 96;
            n.cpus = (first..first + 96).collect();
        }
        for n in &mut huge.1.nodes {
            n.mem.total = Some(1536 * crate::model::GIB);
        }
        if let MemoryInfo::Known { modules, .. } = &mut huge.0.memory {
            *modules = modules.iter().cycle().take(24).cloned().collect();
            modules[0].size = None;
            modules[0].size_unknown = true;
            modules[1].size = None;
            modules[2].bank_locator = String::new();
        }

        // Memory listed before the cores that use it, and a table that cannot be read.
        let mut backwards = machine(DemoProfile::Mixed);
        backwards.0.nodes.reverse();
        backwards.0.distances = None;
        backwards.0.memory = MemoryInfo::Unavailable {
            reason: MemoryUnavailable::NeedsRoot,
        };

        for (topo, sample) in [no_totals, uneven, huge, backwards] {
            let ctx = egui::Context::default();
            let mut app = app(&ctx, DemoProfile::Mixed, Lang::En);
            let open = move || -> anyhow::Result<Box<dyn NumaProvider>> {
                Ok(Box::new(Fixed(topo, sample)))
            };
            app.sampler = Sampler::start(open, 60_000, || {});
            while app.sampler.state().latest.is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
            for (tab, view) in [
                (Tab::Nodes, NodesView::Board),
                (Tab::Nodes, NodesView::Cards),
                (Tab::History, NodesView::Board),
                (Tab::Modules, NodesView::Board),
                (Tab::Programs, NodesView::Board),
                (Tab::Traffic, NodesView::Board),
            ] {
                app.tab = tab;
                app.settings.nodes_view = view;
                for (size, details) in [(FULL_SIZE, false), (MIN_FULL_SIZE, true)] {
                    app.settings.details = details;
                    let texts = frame(&ctx, &mut app, size, pos2(420.0, 220.0));
                    assert!(texts.len() > 10, "{:?}", tab as u8);
                }
            }
            app.set_mini(&ctx, true);
            frame(&ctx, &mut app, vec2(MINI_WIDTH, 200.0), pos2(1.0, 1.0));
        }
    }

    #[test]
    fn provider_error_is_shown() {
        let ctx = egui::Context::default();
        let mut app = app(&ctx, DemoProfile::Mixed, Lang::En);
        app.sampler = Sampler::start(|| anyhow::bail!("no counters"), 1000, || {});
        while app.sampler.state().error.is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let texts = frame(&ctx, &mut app, FULL_SIZE, pos2(1.0, 1.0));
        assert!(texts.contains(&"no counters".to_string()), "{texts:?}");
    }
}
