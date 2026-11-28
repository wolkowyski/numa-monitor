//! Interfaz gráfica (egui).

pub mod cards;
pub mod history;
pub mod memory;
pub mod numastat;
pub mod settings;
pub mod theme;
pub mod topology;

use std::time::{Duration, Instant};

use eframe::egui::{self, RichText, ViewportCommand, WindowLevel};

use crate::cli::Renderer;
use crate::diagnose::{describe_live, live, LiveState};
use crate::i18n::{detect_lang, texts, Lang, Texts};
use crate::provider::create_provider;
use crate::provider::demo::DemoProfile;
use crate::report::to_markdown;
use crate::sampler::{Sampler, Shared};
use crate::verdict::{describe, evaluate, Level};
use settings::{Settings, HISTORY_WINDOWS, INTERVALS_MS};

const SETTINGS_KEY: &str = "settings";
pub const PROJECT_URL: &str = "https://github.com/wolkowyski/numa-monitor";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Summary,
    History,
    Topology,
    Memory,
    NumaStat,
}

pub fn run_gui(demo: Option<DemoProfile>, renderer: Renderer) -> anyhow::Result<()> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1000.0, 680.0])
        .with_min_inner_size([720.0, 480.0])
        .with_title(texts(detect_lang()).app_title)
        .with_app_id("numa-monitor");
    if let Some(icon) = icon {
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
        Box::new(move |cc| Ok(Box::new(App::new(cc, demo)))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn native_renderer(r: Renderer) -> eframe::Renderer {
    match r {
        #[cfg(windows)]
        Renderer::Wgpu => eframe::Renderer::Wgpu,
        // wgpu solo se incluye en Windows; en Linux siempre OpenGL.
        _ => eframe::Renderer::Glow,
    }
}

struct App {
    settings: Settings,
    /// Idioma del sistema, detectado una sola vez al abrir.
    system_lang: Lang,
    sampler: Option<Sampler>,
    shared: Option<Shared>,
    start_error: Option<String>,
    tab: Tab,
    show_settings: bool,
    show_detail: bool,
    copied_at: Option<Instant>,
    applied_on_top: Option<bool>,
    /// Estado de la línea "Ahora mismo" (histéresis entre muestras).
    live_state: LiveState,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, demo: Option<DemoProfile>) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, SETTINGS_KEY))
            .unwrap_or_default();
        let settings = settings.sanitized();
        theme::apply(&cc.egui_ctx, settings.dark);

        let ctx = cc.egui_ctx.clone();
        let started = create_provider(demo).and_then(|p| {
            Sampler::start(
                p,
                settings.interval_ms,
                Box::new(move || ctx.request_repaint()),
            )
        });
        let (sampler, start_error) = match started {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(format!("{e:#}"))),
        };
        let shared = sampler.as_ref().map(|s| s.shared());
        Self {
            settings,
            system_lang: detect_lang(),
            sampler,
            shared,
            start_error,
            tab: Tab::Summary,
            show_settings: false,
            show_detail: false,
            copied_at: None,
            applied_on_top: None,
            live_state: LiveState::default(),
        }
    }

    fn lang(&self) -> Lang {
        self.settings.lang.unwrap_or(self.system_lang)
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SETTINGS_KEY, &self.settings);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let t = texts(self.lang());

        if self.applied_on_top != Some(self.settings.always_on_top) {
            let level = if self.settings.always_on_top {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            self.applied_on_top = Some(self.settings.always_on_top);
        }
        // Para que "Actualizado hace x s" avance aunque no lleguen datos nuevos.
        ctx.request_repaint_after(Duration::from_secs(1));

        let Some(shared) = self.shared.clone() else {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.heading(t.start_error);
                    ui.add_space(8.0);
                    ui.label(self.start_error.as_deref().unwrap_or_default());
                });
            });
            return;
        };

        // Copia de lo necesario: el lock no se mantiene mientras se dibuja.
        // El historial también se copia para dibujar los gráficos sin el lock.
        let (topology, latest, history, error, csv_path, csv_error) = {
            let st = shared.lock().unwrap_or_else(|e| e.into_inner());
            (
                st.topology.clone(),
                st.latest.clone(),
                // Solo hace falta el historial en las pestañas con gráficos.
                matches!(self.tab, Tab::Summary | Tab::History).then(|| st.history.clone()),
                st.error.clone(),
                st.csv_path.clone(),
                st.csv_error.clone(),
            )
        };
        let findings = describe(&evaluate(&topology), self.lang());
        let channels = crate::channels::layout(&topology.memory, &topology, latest.as_ref());
        let live_line = latest.as_ref().and_then(|s| {
            let (line, state) = live(&topology, s, &channels, self.live_state);
            self.live_state = state;
            line
        });

        egui::Panel::top("verdict").show(ui, |ui| {
            ui.add_space(6.0);
            for (i, (level, title, detail)) in findings.iter().enumerate() {
                let (fill, stroke) = theme::level_colors(*level, self.settings.dark);
                egui::Frame::new()
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, stroke))
                    .corner_radius(8.0)
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (dot, _) = ui
                                .allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 6.0, stroke);
                            ui.label(RichText::new(title).strong().size(17.0).color(stroke));
                            if i == 0 {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button(t.copy_report).clicked() {
                                            if let Some(s) = &latest {
                                                ctx.copy_text(to_markdown(
                                                    &topology,
                                                    s,
                                                    self.lang(),
                                                ));
                                                self.copied_at = Some(Instant::now());
                                            }
                                        }
                                        let label = if self.show_detail {
                                            t.detail_hide
                                        } else {
                                            t.detail_show
                                        };
                                        if ui.small_button(label).clicked() {
                                            self.show_detail = !self.show_detail;
                                        }
                                    },
                                );
                            }
                        });
                        let now = live_line
                            .as_ref()
                            .filter(|_| i == 0)
                            .map(|l| (l.level, describe_live(l, self.lang())));
                        if let Some((now_level, (now_title, _))) = &now {
                            let now_color = theme::level_colors(*now_level, self.settings.dark).1;
                            ui.horizontal(|ui| {
                                ui.add_space(3.0);
                                let (dot, _) = ui.allocate_exact_size(
                                    egui::vec2(8.0, 8.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(dot.center(), 4.0, now_color);
                                let text = RichText::new(now_title);
                                ui.label(if *now_level == Level::Warn {
                                    text.color(now_color)
                                } else {
                                    text
                                });
                            });
                        }
                        if self.show_detail || *level == Level::Warn {
                            ui.label(detail);
                        }
                        if let Some((_, (_, Some(now_detail)))) = &now {
                            if self.show_detail {
                                ui.label(now_detail);
                            }
                        }
                    });
                ui.add_space(4.0);
            }
            if self
                .copied_at
                .is_some_and(|c| c.elapsed() < Duration::from_secs(3))
            {
                ui.label(RichText::new(t.copied).weak());
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::report::cpu_label(&topology, self.lang())).weak());
                ui.label(RichText::new("·").weak());
                ui.label(RichText::new(&topology.os).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(t.settings).clicked() {
                        self.show_settings = !self.show_settings;
                    }
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Summary, t.tab_summary);
                ui.selectable_value(&mut self.tab, Tab::History, t.tab_history);
                ui.selectable_value(&mut self.tab, Tab::Topology, t.tab_topology);
                ui.selectable_value(&mut self.tab, Tab::Memory, t.tab_memory);
                let has_numastat = latest
                    .as_ref()
                    .is_some_and(|s| s.nodes.iter().any(|n| n.numastat.is_some()));
                if has_numastat {
                    ui.selectable_value(&mut self.tab, Tab::NumaStat, t.tab_numastat);
                } else if self.tab == Tab::NumaStat {
                    self.tab = Tab::Summary;
                }
            });
            ui.add_space(4.0);
        });

        egui::Panel::bottom("controls").show(ui, |ui| {
            ui.add_space(4.0);
            self.controls(ui, t, csv_path.as_deref());
            ui.horizontal(|ui| {
                let status = if let Some(e) = &error {
                    RichText::new(t.read_error.replace("{err}", e))
                        .color(ui.visuals().warn_fg_color)
                } else if let Some(e) = &csv_error {
                    RichText::new(t.csv_error.replace("{err}", e)).color(ui.visuals().warn_fg_color)
                } else if let Some(p) = &csv_path {
                    RichText::new(t.recording_to.replace("{path}", &p.display().to_string()))
                } else if let Some(s) = &latest {
                    let secs = (chrono::Local::now() - s.at).num_seconds().max(0);
                    RichText::new(t.updated_ago.replace("{s}", &secs.to_string())).weak()
                } else {
                    RichText::new(t.waiting).weak()
                };
                ui.label(status);
            });
            ui.add_space(4.0);
        });

        let lang = self.lang();
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| match (&latest, self.tab) {
                    (None, _) => {
                        ui.label(t.waiting);
                    }
                    (Some(s), Tab::Summary) => {
                        cards::node_cards(ui, t, &topology, s);
                        ui.add_space(12.0);
                        if let Some(h) = &history {
                            history::short_chart(ui, t, &topology, h, 120.0);
                        }
                    }
                    (Some(_), Tab::History) => {
                        if let Some(h) = &history {
                            history::full_chart(
                                ui,
                                t,
                                &topology,
                                h,
                                &mut self.settings.history_secs,
                            );
                        }
                    }
                    (Some(s), Tab::Topology) => topology::show(ui, t, &topology, s),
                    (Some(s), Tab::Memory) => memory::show(ui, t, lang, &topology, s),
                    (Some(s), Tab::NumaStat) => numastat::show(ui, t, &topology, s),
                });
        });

        if self.show_settings {
            self.settings_window(&ctx, t);
        }
    }
}

impl App {
    fn controls(&mut self, ui: &mut egui::Ui, t: &Texts, csv_path: Option<&std::path::Path>) {
        ui.horizontal_wrapped(|ui| {
            ui.label(t.interval);
            let fmt = |ms: u64| {
                if ms < 1000 {
                    format!("{:.1} s", ms as f64 / 1000.0)
                } else {
                    format!("{} s", ms / 1000)
                }
            };
            egui::ComboBox::from_id_salt("interval")
                .selected_text(fmt(self.settings.interval_ms))
                .show_ui(ui, |ui| {
                    for ms in INTERVALS_MS {
                        if ui
                            .selectable_value(&mut self.settings.interval_ms, ms, fmt(ms))
                            .clicked()
                        {
                            if let Some(s) = &self.sampler {
                                s.set_interval(ms);
                            }
                        }
                    }
                });
            ui.separator();
            ui.checkbox(&mut self.settings.always_on_top, t.always_on_top);
            ui.separator();
            match csv_path {
                None => {
                    if ui.button(t.record_csv).clicked() {
                        if let Some(s) = &self.sampler {
                            if let Err(e) = s.start_csv(&self.settings.csv_dir) {
                                if let Some(sh) = &self.shared {
                                    sh.lock().unwrap_or_else(|e| e.into_inner()).csv_error =
                                        Some(format!("{e:#}"));
                                }
                            }
                        }
                    }
                    ui.label(t.csv_folder);
                    let mut dir = self.settings.csv_dir.display().to_string();
                    if ui
                        .add(egui::TextEdit::singleline(&mut dir).desired_width(260.0))
                        .changed()
                    {
                        self.settings.csv_dir = dir.into();
                    }
                }
                Some(_) => {
                    if ui.button(t.stop_csv).clicked() {
                        if let Some(s) = &self.sampler {
                            s.stop_csv();
                        }
                    }
                }
            }
            if ui.button(t.open_folder).clicked() {
                let _ = std::fs::create_dir_all(&self.settings.csv_dir);
                open_folder(&self.settings.csv_dir);
            }
        });
    }

    fn settings_window(&mut self, ctx: &egui::Context, t: &Texts) {
        let mut open = true;
        egui::Window::new(t.settings)
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("settings_grid")
                    .num_columns(2)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(t.language);
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.settings.lang, None, t.lang_auto);
                            ui.selectable_value(&mut self.settings.lang, Some(Lang::Es), "Español");
                            ui.selectable_value(&mut self.settings.lang, Some(Lang::En), "English");
                        });
                        ui.end_row();
                        ui.label(t.theme);
                        ui.horizontal(|ui| {
                            let before = self.settings.dark;
                            ui.selectable_value(&mut self.settings.dark, true, t.theme_dark);
                            ui.selectable_value(&mut self.settings.dark, false, t.theme_light);
                            if before != self.settings.dark {
                                theme::apply(ctx, self.settings.dark);
                            }
                        });
                        ui.end_row();
                        ui.label(t.history_window);
                        ui.horizontal(|ui| {
                            for s in HISTORY_WINDOWS {
                                let label = t.minutes_n.replace("{n}", &(s / 60).to_string());
                                ui.selectable_value(&mut self.settings.history_secs, s, label);
                            }
                        });
                        ui.end_row();
                    });
                ui.separator();
                ui.label(
                    RichText::new(format!("{} {}", t.app_title, env!("CARGO_PKG_VERSION")))
                        .strong(),
                );
                ui.label(t.about);
                ui.hyperlink_to(t.project_page, PROJECT_URL);
            });
        if !open {
            self.show_settings = false;
        }
    }
}

fn open_folder(dir: &std::path::Path) {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(not(windows))]
    let program = "xdg-open";
    let _ = std::process::Command::new(program).arg(dir).spawn();
}
