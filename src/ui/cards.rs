//! Tarjetas de nodo de la pestaña Resumen.

use eframe::egui::{self, Color32, RichText, Sense, Ui};

use super::theme::{heat, node_color};
use crate::i18n::Texts;
use crate::model::{Node, NodeSample, Sample, Topology};
use crate::report::fmt_gib;

const CARD_MIN_WIDTH: f32 = 330.0;

pub fn node_cards(ui: &mut Ui, t: &Texts, topo: &Topology, s: &Sample) {
    let n = topo.nodes.len().max(1);
    let cols = ((ui.available_width() / CARD_MIN_WIDTH).floor() as usize).clamp(1, n.min(4));
    for row in topo.nodes.chunks(cols) {
        ui.columns(cols, |columns| {
            for (col, node) in columns.iter_mut().zip(row) {
                card(col, t, node, s.node(node.id), s);
            }
        });
        ui.add_space(8.0);
    }
}

fn card(ui: &mut Ui, t: &Texts, node: &Node, ns: Option<&NodeSample>, s: &Sample) {
    let color = node_color(node.id);
    egui::Frame::group(ui.style())
        .corner_radius(10.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 6.0, color);
                ui.label(
                    RichText::new(format!("{} {}", t.label_node, node.id))
                        .strong()
                        .size(18.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let tag = if node.cpus.is_empty() {
                        t.memory_only.to_string()
                    } else {
                        t.threads_n.replace("{n}", &node.cpus.len().to_string())
                    };
                    ui.label(RichText::new(tag).weak());
                });
            });
            ui.add_space(6.0);

            ui.label(RichText::new("RAM").strong());
            match ns {
                Some(ns) => mem_section(ui, t, ns, color),
                None => {
                    ui.label(RichText::new("—").weak());
                }
            }
            ui.add_space(8.0);

            ui.label(RichText::new("CPU").strong());
            if node.cpus.is_empty() {
                ui.label(RichText::new(t.memory_only_card).italics().weak());
            } else {
                cpu_grid(ui, t, node, s);
            }
        });
}

fn mem_section(ui: &mut Ui, t: &Texts, ns: &NodeSample, color: Color32) {
    let m = &ns.mem;
    let Some(total) = m.total.filter(|&x| x > 0) else {
        ui.label(format!("{} {}", fmt_gib(m.available), t.legend_available));
        ui.label(RichText::new(t.total_unknown).weak().small());
        return;
    };
    let used = m.used().unwrap_or(0);
    let cached = m.cached.unwrap_or(0).min(total.saturating_sub(used));
    let pct = m.used_pct().unwrap_or(0.0);
    ui.label(
        RichText::new(format!(
            "{} / {}  ({pct:.0} %)",
            fmt_gib(used),
            fmt_gib(total)
        ))
        .size(16.0)
        .monospace(),
    );

    // Barra apilada: en uso | caché | resto disponible.
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 16.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let frac = |b: u64| (b as f64 / total as f64) as f32 * width;
    let used_w = frac(used);
    let used_rect = egui::Rect::from_min_size(rect.min, egui::vec2(used_w, rect.height()));
    p.rect_filled(used_rect, 4.0, color);
    let cache_rect = egui::Rect::from_min_size(
        rect.min + egui::vec2(used_w, 0.0),
        egui::vec2(frac(cached), rect.height()),
    );
    p.rect_filled(cache_rect, 0.0, color.gamma_multiply(0.35));
    resp.on_hover_text(format!(
        "{}: {}\n{}: {}\n{}: {}",
        t.legend_used,
        fmt_gib(used),
        t.legend_cache,
        fmt_gib(cached),
        t.legend_available,
        fmt_gib(m.available)
    ));

    ui.horizontal_wrapped(|ui| {
        legend(ui, color, t.legend_used, used);
        if let Some(c) = m.cached {
            legend(ui, color.gamma_multiply(0.35), t.legend_cache, c);
        }
        if let Some(f) = m.free {
            legend(ui, ui.visuals().extreme_bg_color, t.legend_free, f);
        }
        if let Some(md) = m.modified {
            ui.label(
                RichText::new(format!("{} {}", t.legend_modified, fmt_gib(md)))
                    .weak()
                    .small(),
            );
        }
    });
}

fn legend(ui: &mut Ui, color: Color32, label: &str, bytes: u64) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
    ui.painter().rect_filled(r, 2.0, color);
    ui.label(RichText::new(format!("{label} {}", fmt_gib(bytes))).small());
}

fn cpu_grid(ui: &mut Ui, t: &Texts, node: &Node, s: &Sample) {
    const CELL: f32 = 22.0;
    const GAP: f32 = 3.0;
    let per_row = (((ui.available_width() + GAP) / (CELL + GAP)).floor() as usize).max(1);
    for chunk in node.cpus.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for &cpu in chunk {
                let usage = s
                    .cpus
                    .iter()
                    .find(|c| c.cpu == cpu)
                    .and_then(|c| c.usage_pct);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(CELL, CELL), Sense::hover());
                let fill = usage.map(heat).unwrap_or(ui.visuals().extreme_bg_color);
                ui.painter().rect_filled(rect, 4.0, fill);
                let pct = usage
                    .map(|u| format!("{u:.0} %"))
                    .unwrap_or_else(|| "—".into());
                resp.on_hover_text(
                    t.cpu_tooltip
                        .replace("{n}", &cpu.to_string())
                        .replace("{pct}", &pct),
                );
            }
        });
        ui.add_space(GAP);
    }
    let avg = s
        .node_cpu_avg(node)
        .map(|a| format!("{a:.0} %"))
        .unwrap_or_else(|| "—".into());
    ui.label(format!("{}: {avg}", t.cpu_avg));
}
