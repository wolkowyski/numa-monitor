//! Vista de topología: nodos, hilos, memoria y distancias.

use eframe::egui::{self, Color32, RichText, Sense, Stroke, Ui};

use super::theme::{heat, node_color};
use crate::i18n::Texts;
use crate::model::{Node, Sample, Topology};
use crate::report::{fmt_gib, fmt_list};

/// Color de una distancia NUMA: 10 (local) verde, más alta más cálida, 32+ rojo.
pub fn distance_color(d: u32) -> Color32 {
    let k = (d.clamp(10, 32) - 10) as f32 / 22.0;
    let (g, a, r) = (
        [62.0, 180.0, 110.0],
        [232.0, 170.0, 40.0],
        [222.0, 60.0, 50.0],
    );
    let (from, to, f) = if k < 0.5 {
        (g, a, k * 2.0)
    } else {
        (a, r, (k - 0.5) * 2.0)
    };
    let mix = |i: usize| (from[i] + (to[i] - from[i]) * f).round() as u8;
    Color32::from_rgb(mix(0), mix(1), mix(2))
}

pub fn show(ui: &mut Ui, t: &Texts, topo: &Topology, s: &Sample) {
    ui.label(t.topo_hint);
    ui.add_space(10.0);
    const GAP: f32 = 12.0;
    const MIN_BOX: f32 = 250.0;
    let avail = ui.available_width();
    let n = topo.nodes.len().max(1);
    let cols = (((avail + GAP) / (MIN_BOX + GAP)).floor() as usize).clamp(1, n);
    // Ancho interno: se descuentan los márgenes (12 × 2) y el borde del recuadro.
    let width = (avail - GAP * (cols as f32 - 1.0)) / cols as f32 - 27.0;
    for row in topo.nodes.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for node in row {
                node_box(ui, t, node, s, width);
            }
        });
        ui.add_space(GAP);
    }
    ui.add_space(16.0);
    ui.label(RichText::new(t.label_distances).strong());
    match &topo.distances {
        Some(d) if d.len() == topo.nodes.len() => distance_matrix(ui, topo, d),
        _ => {
            ui.label(RichText::new(t.no_distances).weak());
        }
    }
    if topo.distances.is_some() {
        ui.label(RichText::new(t.distances_hint).weak().small());
    }
}

fn node_box(ui: &mut Ui, t: &Texts, node: &Node, s: &Sample, width: f32) {
    let color = node_color(node.id);
    let frame = egui::Frame::new()
        .corner_radius(10.0)
        .inner_margin(12.0)
        .stroke(Stroke::new(1.5, color));
    let resp = frame.show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.label(
                RichText::new(format!("{} {}", t.label_node, node.id))
                    .strong()
                    .size(16.0)
                    .color(color),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(t.topo_threads).small().weak());
            if node.cpus.is_empty() {
                ui.label(RichText::new(t.memory_only).italics());
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                    for &cpu in &node.cpus {
                        let usage = s
                            .cpus
                            .iter()
                            .find(|c| c.cpu == cpu)
                            .and_then(|c| c.usage_pct);
                        let (r, resp) =
                            ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                        ui.painter().rect_filled(
                            r,
                            3.0,
                            usage.map(heat).unwrap_or(ui.visuals().extreme_bg_color),
                        );
                        resp.on_hover_text(format!("CPU {cpu}"));
                    }
                });
                ui.label(RichText::new(fmt_list(&node.cpus)).monospace().small());
            }
            ui.add_space(6.0);
            ui.label(RichText::new(t.topo_memory).small().weak());
            let mem = s.node(node.id).map(|n| &n.mem);
            let text = match mem.and_then(|m| m.total) {
                Some(total) => fmt_gib(total),
                None => mem
                    .map(|m| format!("{} {}", fmt_gib(m.available), t.legend_available))
                    .unwrap_or("—".into()),
            };
            ui.label(RichText::new(text).monospace());
        })
    });
    if node.cpus.is_empty() {
        // Borde punteado para los nodos de solo memoria.
        let rect = resp.response.rect;
        let painter = ui.painter();
        painter.rect_stroke(
            rect,
            10.0,
            Stroke::new(3.0, ui.visuals().panel_fill),
            egui::StrokeKind::Middle,
        );
        for side in [
            [rect.left_top(), rect.right_top()],
            [rect.right_top(), rect.right_bottom()],
            [rect.right_bottom(), rect.left_bottom()],
            [rect.left_bottom(), rect.left_top()],
        ] {
            painter.extend(egui::Shape::dashed_line(
                &side,
                Stroke::new(1.5, color),
                6.0,
                4.0,
            ));
        }
    }
}

fn distance_matrix(ui: &mut Ui, topo: &Topology, d: &[Vec<u32>]) {
    egui::Grid::new("distances")
        .spacing([4.0, 4.0])
        .show(ui, |ui| {
            ui.label("");
            for n in &topo.nodes {
                ui.label(
                    RichText::new(n.id.to_string())
                        .color(node_color(n.id))
                        .strong(),
                );
            }
            ui.end_row();
            for (n, row) in topo.nodes.iter().zip(d) {
                ui.label(
                    RichText::new(n.id.to_string())
                        .color(node_color(n.id))
                        .strong(),
                );
                for &v in row {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(44.0, 26.0), Sense::hover());
                    ui.painter()
                        .rect_filled(r, 4.0, distance_color(v).gamma_multiply(0.85));
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        v.to_string(),
                        egui::FontId::monospace(14.0),
                        Color32::BLACK,
                    );
                }
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_verde_lejos_rojo() {
        let local = distance_color(10);
        assert!(local.g() > local.r(), "{local:?}");
        let far = distance_color(32);
        assert!(far.r() > far.g(), "{far:?}");
        assert!(distance_color(16).r() <= distance_color(21).r());
        assert_eq!(distance_color(255), distance_color(32));
        assert_eq!(distance_color(0), distance_color(10));
    }
}
