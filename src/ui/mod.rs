//! The window (egui).

mod board;
mod cards;
mod chart;
mod modules;
mod programs;
mod settings;
mod theme;
mod traffic;
mod widgets;

use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, vec2, Align, Key, Layout, Modifiers, RichText, ThemePreference, Vec2, ViewportCommand,
    WindowLevel,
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
use settings::{NodesView, Settings, HISTORY_WINDOWS, INTERVALS_MS};
use theme::{bold, Palette, BODY, HEADING, TITLE};
use widgets::{led, paragraph, small, text_width};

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
            }
        }
    });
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
                if ui.button(t.settings).clicked() {
                    self.show_settings = !self.show_settings;
                }
                if ui.button(t.mini_open).clicked() {
                    self.set_mini(&ctx, true);
                }
                self.copy_button(ui, t, f);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    text(ui, HEADING);
                });
            });
        });
    }

    /// What is going on right now, and the link to what it all means.
    fn now_line(&mut self, ui: &mut egui::Ui, t: &Texts, now: Option<(Level, &str)>) {
        let link = if self.show_detail {
            t.detail_hide
        } else {
            t.detail_show
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            let mut size = BODY;
            if let Some((level, text)) = now {
                // In a narrow window, a smaller letter keeps it all in one line.
                let whole = text_width(ui, &format!("{text}{link}"), theme::regular(size));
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
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let link = ui.link(RichText::new(link).size(size).underline());
            if link.clicked() {
                self.show_detail = !self.show_detail;
            }
        });
    }

    fn copy_button(&mut self, ui: &mut egui::Ui, t: &Texts, f: &Frame) {
        const FEEDBACK: Duration = Duration::from_secs(2);
        let copied = self.copied_at.is_some_and(|at| at.elapsed() < FEEDBACK);
        let label = if copied { t.copied } else { t.copy_report };
        if ui.button(label).clicked() {
            ui.ctx()
                .copy_text(to_markdown(f.topo, f.sample, self.lang()));
            self.copied_at = Some(Instant::now());
            ui.ctx().request_repaint_after(FEEDBACK);
        }
    }

    fn content(&mut self, ui: &mut egui::Ui, t: &Texts, f: &Frame) {
        let history = &f.state.history;
        let chart = |ui: &mut egui::Ui, metric, window, height| {
            chart::show(ui, t, f.topo, history, metric, window, height);
        };
        match self.tab {
            Tab::Nodes => self.nodes(ui, t, f),
            Tab::History => {
                ui.horizontal(|ui| {
                    small(ui, t.chart_window);
                    for secs in HISTORY_WINDOWS {
                        let label = t.minutes.replace("{n}", &(secs / 60).to_string());
                        ui.selectable_value(&mut self.settings.history_secs, secs, label);
                    }
                });
                ui.add_space(8.0);
                let window = self.settings.history_secs;
                let height = ((ui.available_height() - 90.0) / 2.0).max(130.0);
                chart(ui, Metric::Mem, window, height);
                ui.add_space(8.0);
                chart(ui, Metric::Cpu, window, height);
            }
            Tab::Modules => modules::show(ui, self.lang(), f.topo, &f.channels),
            Tab::Programs => programs::show(ui, t, f.topo, &self.scanner),
            Tab::Traffic => traffic::show(ui, t, f.topo, f.sample),
        }
    }

    /// The nodes, as a board or as cards, and the chart of their memory.
    fn nodes(&mut self, ui: &mut egui::Ui, t: &Texts, f: &Frame) {
        let history = &f.state.history;
        let board = Board {
            t,
            topo: f.topo,
            sample: f.sample,
            history,
            channels: &f.channels,
        };
        let view = &mut self.settings.nodes_view;
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.scope(|ui| {
                    ui.spacing_mut().button_padding = vec2(10.0, 3.0);
                    ui.selectable_value(view, NodesView::Cards, t.view_cards);
                    ui.selectable_value(view, NodesView::Board, t.view_board);
                });
                let left = Layout::left_to_right(Align::Center).with_main_wrap(true);
                ui.with_layout(left, |ui| match view {
                    NodesView::Board => board.legend(ui),
                    NodesView::Cards => board::heat_legend(ui, t),
                });
            });
        });
        ui.add_space(2.0);

        let chart = |ui: &mut egui::Ui, metric, height| {
            chart::show(ui, t, f.topo, history, metric, HISTORY_WINDOWS[0], height);
        };
        let space = ui.available_size();
        // As flat as in the normal window, not more.
        let lowest = (space.x / 10.0).clamp(MIN_CHART, 240.0);
        if self.settings.nodes_view == NodesView::Cards {
            Cards {
                t,
                topo: f.topo,
                sample: f.sample,
                history,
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
            if state.csv_path.is_some() {
                if ui.button(t.stop_csv).clicked() {
                    self.sampler.stop_csv();
                }
            } else if ui.button(t.record_csv).clicked() {
                self.sampler.start_csv(&self.settings.csv_dir);
            }
            if ui.button(t.open_folder).clicked() {
                open_folder(&self.settings.csv_dir);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let picker = self.interval_picker(ui);
                let label = small(ui, t.interval);
                picker.labelled_by(label.id);
                ui.add_space(8.0);
                ui.checkbox(&mut self.settings.always_on_top, t.always_on_top);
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
            let secs = age.as_secs().to_string();
            small(ui, t.updated_ago.replace("{s}", &secs));
            return;
        };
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
            if let Some(line) = &line {
                ui.horizontal_top(|ui| {
                    // Always room for two lines, so the window does not jump.
                    ui.set_min_height(34.0);
                    led(ui, line.level, 10.0);
                    let (text, _) = describe_live(line, self.lang());
                    ui.add(egui::Label::new(RichText::new(text).size(theme::SMALL)).wrap());
                });
            }
            let back = ui.link(RichText::new(t.mini_close).underline());
            if back.clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.set_mini(&ctx, false);
            }
            back.rect.bottom() + 12.0 - ui.ctx().content_rect().top()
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

    /// What version 1 had in sight and version 2.0 lost: it stays, in both views.
    #[test]
    fn the_details_of_a_node_are_always_in_sight() {
        let ctx = egui::Context::default();
        let mut app = app(&ctx, DemoProfile::Mixed, Lang::En);
        app.show_detail = false;
        for view in [NodesView::Board, NodesView::Cards] {
            app.tab = Tab::Nodes;
            app.settings.nodes_view = view;
            frame(&ctx, &mut app, FULL_SIZE, pos2(1.0, 1.0));
            let texts = frame(&ctx, &mut app, FULL_SIZE, pos2(1.0, 1.0));
            for wanted in [
                "AMD Ryzen 5 7600 6-Core Processor · Demo",
                "threads",
                "memory only",
                "GiB available",
                "MiB modified",
                "It has no cores of its own",
                // The scale of the chart.
                "-1:30",
                "Updated 0\u{a0}s ago",
            ] {
                let found = texts.iter().any(|t| t.contains(wanted));
                assert!(found, "{wanted:?} in {view:?}: {texts:?}");
            }
        }
        app.tab = Tab::History;
        let texts = frame(&ctx, &mut app, FULL_SIZE, pos2(1.0, 1.0));
        assert!(texts.contains(&"5 min".to_string()));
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
        assert!(texts.contains(&"Record CSV".to_string()));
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
                for size in [FULL_SIZE, MIN_FULL_SIZE] {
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
