//! The nodes as cards, the first tab of version 1: a bar for the memory and a square for each
//! thread.

use eframe::egui::{self, vec2, Align2, Color32, Rect, RichText, Sense, Ui};

use super::board::{cells, facts, usage, usage_text};
use super::icons;
use super::theme::{bold, regular, Palette, BODY, SMALL};
use super::widgets::{describe_drawing, fact_columns, fact_list, small, text_at, text_width};
use crate::history::History;
use crate::i18n::Texts;
use crate::model::{Node, NodeMem, Sample, Topology};
use crate::report::fmt_gib;

const MIN_WIDTH: f32 = 330.0;
const APART: f32 = 10.0;
/// A thread, with the gap to the next one.
const CELL: f32 = 25.0;

pub struct Cards<'a> {
    pub t: &'a Texts,
    pub topo: &'a Topology,
    pub sample: &'a Sample,
    pub history: &'a History,
    pub details: bool,
}

impl Cards<'_> {
    pub fn show(&self, ui: &mut Ui) {
        ui.spacing_mut().interact_size.y = 20.0;
        let nodes = &self.topo.nodes;
        let fit = ((ui.available_width() + APART) / (MIN_WIDTH + APART)) as usize;
        let columns = fit.clamp(1, nodes.len().clamp(1, 4));
        for (i, row) in nodes.chunks(columns).enumerate() {
            // The cards of a row are as tall as the tallest one was in the last frame.
            let id = ui.scope_id().with(("cards", i));
            let tallest: f32 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = APART;
                let heights = ui.columns(columns, |ui| {
                    let cards = ui.iter_mut().zip(row);
                    let heights = cards.map(|(ui, node)| self.card(ui, node, tallest));
                    heights.fold(0.0, f32::max)
                });
                ui.data_mut(|d| d.insert_temp(id, heights));
            });
            ui.add_space(APART - 6.0);
        }
    }

    /// Returns the height of what is inside.
    fn card(&self, ui: &mut Ui, node: &Node, height: f32) -> f32 {
        let p = Palette::of(ui);
        let frame = egui::Frame::new()
            .fill(p.panel)
            .stroke(egui::Stroke::new(1.0, p.line))
            .corner_radius(8.0)
            .inner_margin(12.0);
        let content = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(12.0, 2.0);
            let content = ui.vertical(|ui| {
                self.heading(ui, node);
                ui.add_space(4.0);
                ui.label(RichText::new("RAM").font(bold(BODY)));
                let mem = self.sample.node(node.id).map(|n| &n.mem);
                match mem.filter(|_| node.has_memory) {
                    Some(mem) => self.memory(ui, node, mem),
                    None => {
                        small(ui, self.t.no_memory);
                    }
                }
                ui.add_space(6.0);
                ui.label(RichText::new("CPU").font(bold(BODY)));
                self.threads(ui, node);
            });
            let used = content.response.rect.height();
            ui.add_space((height - used).max(0.0));
            used
        });
        content.inner
    }

    fn heading(&self, ui: &mut Ui, node: &Node) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
            let color = Palette::of(ui).node(node.id);
            ui.painter().circle_filled(rect.center(), 6.0, color);
            let name = format!("{} {}", self.t.label_node, node.id);
            ui.label(RichText::new(name).font(bold(18.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                small(ui, self.tag(node));
            });
        });
    }

    fn tag(&self, node: &Node) -> String {
        match node.cpus.len() {
            0 => self.t.memory_only.into(),
            n => self.t.threads_count.replace("{n}", &n.to_string()),
        }
    }

    fn memory(&self, ui: &mut Ui, node: &Node, mem: &NodeMem) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            usage(ui, self.t, mem);
        });
        let (Some(total), Some(used)) = (mem.total, mem.used()) else {
            small(ui, self.t.total_unknown);
            return;
        };
        let p = Palette::of(ui);
        let color = p.node(node.id);
        ui.add_space(2.0);
        let size = vec2(ui.available_width(), 16.0);
        let (bar, response) = ui.allocate_exact_size(size, Sense::hover());
        let part = |bytes: u64| {
            let share = (bytes as f64 / total as f64).min(1.0) as f32;
            Rect::from_min_size(bar.min, vec2(bar.width() * share, bar.height()))
        };
        // Each one covers the start of the one before.
        ui.painter().rect_filled(bar, 4.0, p.chip);
        let cached = mem.cached.unwrap_or(0);
        for (rect, color) in [(part(used + cached), p.cache(color)), (part(used), color)] {
            ui.painter().rect_filled(rect, 4.0, color);
        }
        let facts = facts(self.t, self.history, node, mem);
        describe_drawing(&response, &usage_text(self.t, mem));
        response.on_hover_ui_at_pointer(|ui| fact_list(ui, &facts, &[]));

        let amounts = [
            (Some(used), color, self.t.legend_used),
            (mem.cached, p.cache(color), self.t.legend_cache),
            (mem.free, p.chip, self.t.legend_free),
        ];
        ui.horizontal_wrapped(|ui| {
            for (bytes, color, label) in amounts {
                if let Some(bytes) = bytes {
                    amount(ui, color, &format!("{label} {}", fmt_gib(bytes)));
                }
            }
        });
        if self.details {
            ui.add_space(4.0);
            // The cache and the free memory are already next to their colors.
            let named = [self.t.col_cached, self.t.col_free];
            let rest = facts.into_iter().filter(|(name, _)| !named.contains(name));
            fact_columns(ui, &rest.collect::<Vec<_>>());
        }
    }

    fn threads(&self, ui: &mut Ui, node: &Node) {
        if node.cpus.is_empty() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                small(ui, self.t.no_cores);
                icons::help(ui, self.t.memory_only_help);
            });
            return;
        }
        let columns = ((ui.available_width() + 3.0) / CELL).max(1.0) as usize;
        let rows = node.cpus.len().div_ceil(columns) as f32;
        let size = vec2(ui.available_width(), rows * CELL - 3.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let grid = (rect.min, columns, vec2(CELL, CELL));
        let pointer = response.hover_pos();
        let hovered = cells(ui, self.t, self.sample, node, grid, false, pointer);
        let average = self.sample.node_cpu_avg(node);
        let average = average.map_or("—".into(), |pct| format!("{pct:.0} %"));
        let average = self.t.cpu_average.replace("{pct}", &average);
        describe_drawing(&response, &format!("{}. {average}", self.tag(node)));
        if let Some(text) = hovered {
            response.on_hover_text_at_pointer(text);
        }
        small(ui, average);
    }
}

/// A square of a color and what it stands for, always together in the same line.
fn amount(ui: &mut Ui, color: Color32, text: &str) {
    let size = vec2(16.0 + text_width(ui, text, regular(SMALL)), 18.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let square = Rect::from_center_size(rect.left_center() + vec2(5.0, 0.0), vec2(10.0, 10.0));
    ui.painter().rect_filled(square, 2.0, color);
    let (at, ink) = (
        rect.left_center() + vec2(16.0, 0.0),
        Palette::of(ui).silk_dim,
    );
    text_at(ui, at, Align2::LEFT_CENTER, text, SMALL, ink);
    describe_drawing(&response, text);
}
