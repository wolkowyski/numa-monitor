//! The Programs view: which programs have memory on each node.

use std::time::Duration;

use eframe::egui::{self, vec2, Rect, Sense, Ui};

use super::icons::skeleton;
use super::theme::{bold, Palette, TITLE};
use super::widgets::{describe_drawing, paragraph, small, swatch};
use crate::i18n::Texts;
use crate::model::Topology;
use crate::programs::{ProgramScan, Scanner};
use crate::report::fmt_mib;

/// How often to measure while the view is open.
const EVERY: Duration = Duration::from_secs(10);
/// Rows shown. The rest are tiny and only make the list longer.
const MOST: usize = 40;

pub fn show(ui: &mut Ui, t: &Texts, topo: &Topology, scanner: &Scanner) {
    let ctx = ui.ctx().clone();
    scanner.refresh(EVERY, move || ctx.request_repaint());
    ui.ctx().request_repaint_after(EVERY);

    let intro = t.prog_intro.replace("{s}", &EVERY.as_secs().to_string());
    match scanner.last() {
        None => {
            paragraph(ui, intro);
            small(ui, t.prog_scanning);
            ui.add_space(8.0);
            skeleton(ui, 8, 24.0);
        }
        Some(Err(e)) => paragraph(ui, t.prog_error.replace("{err}", &e)),
        Some(Ok(scan)) => {
            headline(ui, t, topo, &scan);
            paragraph(ui, intro);
            ui.add_space(8.0);
            table(ui, t, topo, &scan);
            if scan.unreadable > 0 {
                ui.add_space(8.0);
                let count = scan.unreadable.to_string();
                small(ui, t.prog_unreadable.replace("{n}", &count));
            }
        }
    }
}

/// The answer most people come for: is anything on the memory-only node?
fn headline(ui: &mut Ui, t: &Texts, topo: &Topology, scan: &ProgramScan) {
    let Some(node) = topo.first_memory_only() else {
        return;
    };
    let used: u64 = scan.programs.iter().map(|p| p.on(node)).sum();
    let text = if used > 0 {
        t.prog_on_node.replace("{used}", &fmt_mib(used))
    } else {
        t.prog_none_on_node.to_string()
    };
    let text = text.replace("{node}", &node.to_string());
    ui.label(egui::RichText::new(text).font(bold(TITLE)));
}

fn table(ui: &mut Ui, t: &Texts, topo: &Topology, scan: &ProgramScan) {
    let p = Palette::of(ui);
    let nodes: Vec<u32> = topo
        .nodes
        .iter()
        .filter(|n| n.has_memory)
        .map(|n| n.id)
        .collect();
    let largest = scan.programs.first().map_or(1, |p| p.total().max(1));
    let bar_w = (ui.available_width() - 260.0 - 92.0 * (nodes.len() + 1) as f32).max(80.0);
    let right = egui::Layout::right_to_left(egui::Align::Center);
    let number = |ui: &mut Ui, bytes: u64| {
        ui.with_layout(right, |ui| match bytes {
            0 => ui.colored_label(p.silk_dim, "—"),
            _ => ui.label(fmt_mib(bytes)),
        });
    };
    egui::Grid::new("programs")
        .spacing([18.0, 4.0])
        .min_col_width(72.0)
        .show(ui, |ui| {
            small(ui, t.prog_name);
            for &id in &nodes {
                ui.with_layout(right, |ui| {
                    small(ui, format!("{} {id}", t.label_node));
                    swatch(ui, p.node(id));
                });
            }
            ui.with_layout(right, |ui| small(ui, t.col_total));
            ui.end_row();
            for program in scan.programs.iter().take(MOST) {
                ui.horizontal(|ui| {
                    ui.set_max_width(220.0);
                    ui.add(egui::Label::new(&program.name).truncate());
                    if program.processes > 1 {
                        small(ui, format!("× {}", program.processes));
                    }
                });
                for &id in &nodes {
                    number(ui, program.on(id));
                }
                number(ui, program.total());
                let (rect, response) = ui.allocate_exact_size(vec2(bar_w, 14.0), Sense::hover());
                let mut left = rect.left();
                for &id in &nodes {
                    let width = rect.width() * (program.on(id) as f64 / largest as f64) as f32;
                    if width > 0.0 {
                        let part = Rect::from_min_size(
                            egui::pos2(left, rect.top()),
                            vec2(width.max(2.0), rect.height()),
                        );
                        ui.painter().rect_filled(part, 2.0, p.node(id));
                        left = part.right() + 2.0;
                    }
                }
                describe_drawing(&response, &program.name);
                ui.end_row();
            }
        });
}
