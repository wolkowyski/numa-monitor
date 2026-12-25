//! The Accesses view, only on Linux: NUMA statistics and distances between nodes.

use eframe::egui::{self, vec2, Align2, Sense, Ui};

use super::theme::{Palette, BODY};
use super::widgets::{paragraph, small, swatch, text_at, title};
use crate::i18n::Texts;
use crate::model::{NumaStat, Sample, Topology};

/// Share of the memory of a node that its own programs use.
fn local_pct(ns: &NumaStat) -> Option<f64> {
    let total = ns.local + ns.other;
    (total > 0.0).then_some(ns.local * 100.0 / total)
}

/// Pages per second, in thousands from ten thousand up.
fn fmt_rate(v: f64) -> String {
    if v >= 10_000.0 {
        format!("{:.1} k", v / 1000.0)
    } else {
        format!("{v:.0}")
    }
}

/// Is there anything to show on this system?
pub fn available(topo: &Topology, sample: &Sample) -> bool {
    topo.distances.is_some() || sample.nodes.iter().any(|n| n.numastat.is_some())
}

pub fn show(ui: &mut Ui, t: &Texts, topo: &Topology, sample: &Sample) {
    if sample.nodes.iter().any(|n| n.numastat.is_some()) {
        paragraph(ui, t.numastat_intro);
        ui.add_space(8.0);
        statistics(ui, t, topo, sample);
        ui.add_space(20.0);
    }
    if let Some(distances) = &topo.distances {
        title(ui, t.label_distances);
        paragraph(ui, t.distances_hint);
        ui.add_space(8.0);
        matrix(ui, topo, distances);
    }
}

fn node_name(ui: &mut Ui, id: u32, name: &str) {
    ui.horizontal(|ui| {
        swatch(ui, Palette::of(ui).node(id));
        ui.label(format!("{name} {id}"));
    });
}

fn statistics(ui: &mut Ui, t: &Texts, topo: &Topology, sample: &Sample) {
    let columns = [
        (t.ns_hit, t.ns_hit_help),
        (t.ns_miss, t.ns_miss_help),
        (t.ns_other, t.ns_other_help),
        (t.ns_local, t.ns_local_help),
    ];
    egui::Grid::new("numastat")
        .spacing([28.0, 8.0])
        .show(ui, |ui| {
            small(ui, t.label_node);
            for (name, _) in columns {
                small(ui, name);
            }
            ui.end_row();
            for node in &topo.nodes {
                let Some(ns) = sample.node(node.id).and_then(|n| n.numastat.as_ref()) else {
                    continue;
                };
                node_name(ui, node.id, t.label_node);
                ui.label(fmt_rate(ns.hit));
                ui.label(fmt_rate(ns.miss));
                ui.label(fmt_rate(ns.other));
                ui.label(local_pct(ns).map_or("—".into(), |p| format!("{p:.1} %")));
                ui.end_row();
            }
        });
    ui.add_space(8.0);
    for (name, help) in columns {
        small(ui, format!("{name}: {help}"));
    }
}

/// The farther a node, the brighter its cell: from 10, the memory of the node itself, to 32,
/// what a server usually reports for the farthest one. The number says the rest.
fn matrix(ui: &mut Ui, topo: &Topology, distances: &[Vec<u32>]) {
    let p = Palette::of(ui);
    egui::Grid::new("distances")
        .spacing([4.0, 4.0])
        .show(ui, |ui| {
            ui.label("");
            for n in &topo.nodes {
                node_name(ui, n.id, "");
            }
            ui.end_row();
            for (n, row) in topo.nodes.iter().zip(distances) {
                node_name(ui, n.id, "");
                for &d in row {
                    let (rect, _) = ui.allocate_exact_size(vec2(64.0, 32.0), Sense::hover());
                    let far = (d.clamp(10, 32) - 10) as f32 / 22.0;
                    let fill = p.board.lerp_to_gamma(p.silk, far * 0.85);
                    let ink = if far > 0.45 { p.ground } else { p.silk };
                    ui.painter().rect_filled(rect, 2.0, fill);
                    text_at(
                        ui,
                        rect.center(),
                        Align2::CENTER_CENTER,
                        &d.to_string(),
                        BODY,
                        ink,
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
    fn local_share() {
        let ns = |local, other| NumaStat {
            hit: 0.0,
            miss: 0.0,
            foreign: 0.0,
            local,
            other,
        };
        assert_eq!(local_pct(&ns(90.0, 10.0)), Some(90.0));
        assert_eq!(local_pct(&ns(0.0, 5.0)), Some(0.0));
        assert_eq!(local_pct(&ns(0.0, 0.0)), None);
    }

    #[test]
    fn rates() {
        assert_eq!(fmt_rate(9_999.4), "9999");
        assert_eq!(fmt_rate(12_345.0), "12.3 k");
    }
}
