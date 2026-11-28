//! Estadísticas NUMA de Linux (`/sys/devices/system/node/nodeN/numastat`).

use eframe::egui::{self, RichText, Ui};

use super::theme::node_color;

use crate::i18n::Texts;
use crate::model::{NumaStat, Sample, Topology};

/// Porcentaje de memoria que se sirvió desde el propio nodo del proceso.
pub fn local_pct(ns: &NumaStat) -> Option<f64> {
    let total = ns.local + ns.other;
    (total > 0.0).then(|| ns.local * 100.0 / total)
}

pub fn show(ui: &mut Ui, t: &Texts, topo: &Topology, s: &Sample) {
    ui.label(t.numastat_intro);
    ui.add_space(8.0);
    egui::Grid::new("numastat")
        .striped(true)
        .spacing([28.0, 8.0])
        .show(ui, |ui| {
            ui.label(RichText::new(t.label_node).strong());
            ui.label(RichText::new(t.ns_hit).strong())
                .on_hover_text(t.ns_hit_help);
            ui.label(RichText::new(t.ns_miss).strong())
                .on_hover_text(t.ns_miss_help);
            ui.label(RichText::new(t.ns_other).strong())
                .on_hover_text(t.ns_other_help);
            ui.label(RichText::new(t.ns_local).strong())
                .on_hover_text(t.ns_local_help);
            ui.end_row();
            for node in &topo.nodes {
                let Some(ns) = s.node(node.id).and_then(|n| n.numastat.as_ref()) else {
                    continue;
                };
                ui.horizontal(|ui| {
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(r.center(), 5.0, node_color(node.id));
                    ui.label(node.id.to_string());
                });
                ui.monospace(fmt_rate(ns.hit));
                ui.monospace(fmt_rate(ns.miss));
                ui.monospace(fmt_rate(ns.other));
                ui.monospace(
                    local_pct(ns)
                        .map(|p| format!("{p:.1} %"))
                        .unwrap_or_else(|| "—".into()),
                );
                ui.end_row();
            }
        });
    ui.add_space(10.0);
    for (name, help) in [
        (t.ns_hit, t.ns_hit_help),
        (t.ns_miss, t.ns_miss_help),
        (t.ns_other, t.ns_other_help),
        (t.ns_local, t.ns_local_help),
    ] {
        ui.label(RichText::new(format!("{name}: {help}")).weak().small());
    }
}

/// Páginas por segundo con separador de miles simple.
fn fmt_rate(v: f64) -> String {
    if v >= 10_000.0 {
        format!("{:.1} k", v / 1000.0)
    } else {
        format!("{v:.0}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ns(local: f64, other: f64) -> NumaStat {
        NumaStat {
            hit: 0.0,
            miss: 0.0,
            foreign: 0.0,
            local,
            other,
        }
    }

    #[test]
    fn porcentaje_local() {
        assert_eq!(local_pct(&ns(90.0, 10.0)), Some(90.0));
        assert_eq!(local_pct(&ns(0.0, 5.0)), Some(0.0));
        assert_eq!(local_pct(&ns(0.0, 0.0)), None);
    }
}
