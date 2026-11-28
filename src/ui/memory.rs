//! Pestaña Memoria: módulos de RAM, reparto de canales y su explicación.

use eframe::egui::{self, Color32, RichText, Sense, Ui};

use super::theme::node_color;
use crate::channels::{layout, ChannelLayout, ChannelSplit};
use crate::i18n::{texts, Lang, Texts};
use crate::model::{MemoryInfo, MemoryModule, MemorySource, Sample, Topology};
use crate::report::{fmt_gib, memory_unavailable_text};

/// Explicación del reparto en 1–3 oraciones, sin afirmar nada que los datos no sostengan.
pub fn explanation(layout: &ChannelLayout, topo: &Topology, lang: Lang) -> String {
    let t = texts(lang);
    let cpu_node = topo.nodes.iter().find(|n| !n.cpus.is_empty()).map(|n| n.id);
    let mem_node = topo
        .nodes
        .iter()
        .find(|n| n.cpus.is_empty() && n.has_memory)
        .map(|n| n.id);
    let fill = |template: &str, sp: &ChannelSplit| {
        template
            .replace("{total}", &fmt_gib(sp.dual + sp.single))
            .replace("{dual}", &fmt_gib(sp.dual))
            .replace("{single}", &fmt_gib(sp.single))
    };
    match layout {
        ChannelLayout::TwoChannels(sp) if sp.single == 0 => fill(t.mem_expl_even, sp),
        ChannelLayout::TwoChannels(sp) => match (sp.matches_nodes, cpu_node, mem_node) {
            (true, Some(c), Some(m)) => fill(t.mem_expl_split, sp)
                .replace("{cpu_node}", &c.to_string())
                .replace("{mem_node}", &m.to_string()),
            _ if topo.nodes.len() == 1 => fill(t.mem_expl_numa_off, sp),
            _ if !sp.nodes_compared => fill(t.mem_expl_cannot_check, sp),
            _ => fill(t.mem_expl_mismatch, sp),
        },
        ChannelLayout::OneChannel { .. } => t.mem_expl_one_channel.to_string(),
        ChannelLayout::ManyChannels => t.mem_expl_many.to_string(),
        ChannelLayout::Unrecognized => t.mem_expl_unrecognized.to_string(),
    }
}

pub fn show(ui: &mut Ui, t: &Texts, lang: Lang, topo: &Topology, s: &Sample) {
    if let Some(why) = memory_unavailable_text(&topo.memory, lang) {
        ui.label(why);
        return;
    }
    let l = layout(&topo.memory, topo, Some(s));
    ui.label(explanation(&l, topo, lang));
    ui.add_space(12.0);
    if let ChannelLayout::TwoChannels(sp) = &l {
        channel_diagram(ui, t, topo, sp);
        ui.add_space(14.0);
    }
    if let MemoryInfo::Known { modules, source } = &topo.memory {
        module_table(ui, t, modules);
        ui.add_space(8.0);
        let src = match source {
            MemorySource::Smbios => t.mem_source_smbios,
            MemorySource::Udev => t.mem_source_udev,
            MemorySource::Demo => t.mem_source_demo,
        };
        ui.label(RichText::new(src).weak().small());
    }
}

/// Color del texto sobre un relleno: negro sobre colores claros, blanco sobre oscuros.
fn label_color(fill: Color32) -> Color32 {
    let luma =
        0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if luma >= 128.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// Una barra por canal: la parte en doble canal y la que sobra, en un solo canal.
fn channel_diagram(ui: &mut Ui, t: &Texts, topo: &Topology, sp: &ChannelSplit) {
    const LABEL_W: f32 = 120.0;
    const BAR_H: f32 = 26.0;
    let cpu_node = topo.nodes.iter().find(|n| !n.cpus.is_empty()).map(|n| n.id);
    let mem_node = topo
        .nodes
        .iter()
        .find(|n| n.cpus.is_empty() && n.has_memory)
        .map(|n| n.id);
    let gray = ui.visuals().widgets.inactive.bg_fill;
    let dual_color = cpu_node.map(node_color).unwrap_or(gray);
    let single_color = match (sp.matches_nodes, mem_node) {
        (true, Some(m)) => node_color(m),
        _ => gray,
    };
    let small = sp.dual / 2;
    let largest = sp
        .per_channel
        .iter()
        .map(|(_, b)| *b)
        .max()
        .unwrap_or(1)
        .max(1);
    let width = (ui.available_width() - LABEL_W - 8.0).max(120.0);
    for (name, bytes) in &sp.per_channel {
        ui.horizontal(|ui| {
            ui.add_sized(
                [LABEL_W, BAR_H],
                egui::Label::new(RichText::new(name).monospace()),
            );
            let total_w = width * (*bytes as f32 / largest as f32);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(total_w, BAR_H), Sense::hover());
            let dual_w = total_w * (small.min(*bytes) as f32 / (*bytes).max(1) as f32);
            let parts = [
                (small.min(*bytes), dual_w, dual_color, t.legend_dual),
                (
                    bytes.saturating_sub(small),
                    total_w - dual_w,
                    single_color,
                    t.legend_single,
                ),
            ];
            let mut x = rect.left();
            for (part_bytes, w, color, label) in parts {
                if part_bytes == 0 || w <= 0.0 {
                    continue;
                }
                let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, BAR_H));
                ui.painter().rect_filled(r.shrink(1.0), 5.0, color);
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{} {label}", fmt_gib(part_bytes)),
                    egui::FontId::proportional(13.0),
                    label_color(color),
                );
                x += w;
            }
        });
        ui.add_space(4.0);
    }
    ui.horizontal(|ui| {
        ui.add_space(LABEL_W + 8.0);
        let legend = [
            (sp.dual, dual_color, t.legend_dual),
            (sp.single, single_color, t.legend_single),
        ];
        for (_, color, label) in legend.into_iter().filter(|(bytes, _, _)| *bytes > 0) {
            let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
            ui.painter().rect_filled(r, 3.0, color);
            ui.label(RichText::new(label).small());
            ui.add_space(10.0);
        }
    });
}

fn module_table(ui: &mut Ui, t: &Texts, modules: &[MemoryModule]) {
    egui::Grid::new("memory_modules")
        .striped(true)
        .spacing([18.0, 6.0])
        .show(ui, |ui| {
            for h in [
                t.mem_col_channel,
                t.mem_col_slot,
                t.mem_col_size,
                t.mem_col_type,
                t.mem_col_speed,
                t.mem_col_maker,
                t.mem_col_model,
            ] {
                ui.label(RichText::new(h).strong());
            }
            ui.end_row();
            for m in modules {
                let cell = |ui: &mut Ui, text: String| {
                    let rt = RichText::new(text);
                    ui.label(if m.is_installed() { rt } else { rt.weak() });
                };
                cell(ui, m.bank_locator.clone());
                cell(ui, m.device_locator.clone());
                if !m.is_installed() {
                    cell(ui, t.mem_empty.to_string());
                    ui.end_row();
                    continue;
                }
                cell(
                    ui,
                    m.size
                        .map(fmt_gib)
                        .unwrap_or_else(|| t.mem_size_unknown.into()),
                );
                cell(ui, m.mem_type.clone().unwrap_or_default());
                cell(ui, speed_text(t, m));
                cell(ui, m.manufacturer.clone().unwrap_or_default());
                cell(ui, m.part_number.clone().unwrap_or_default());
                ui.end_row();
            }
        });
}

/// Velocidad a la que corre; si el firmware informa otra máxima, entre paréntesis.
fn speed_text(t: &Texts, m: &MemoryModule) -> String {
    match (m.configured_mts, m.speed_mts) {
        (Some(c), Some(max)) if c != max => format!(
            "{c} MT/s ({})",
            t.mem_speed_max.replace("{v}", &max.to_string())
        ),
        (Some(v), _) | (None, Some(v)) => format!("{v} MT/s"),
        (None, None) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channels::{layout, ChannelSplit};
    use crate::provider::demo::{DemoProfile, DemoProvider};
    use crate::provider::NumaProvider;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn demo(profile: DemoProfile) -> (Topology, ChannelLayout) {
        let mut p = DemoProvider::new(profile, 3);
        let t = p.topology().unwrap();
        let s = p.sample().unwrap();
        let l = layout(&t.memory, &t, Some(&s));
        (t, l)
    }

    #[test]
    fn explica_el_reparto_confirmado() {
        let (t, l) = demo(DemoProfile::Mixed);
        let e = explanation(&l, &t, Lang::Es);
        assert!(e.contains("32.0 GiB") && e.contains("16.0 GiB"), "{e}");
        assert!(e.contains("nodo 0") && e.contains("nodo 1"), "{e}");
    }

    #[test]
    fn numa_desactivado_y_no_coincide() {
        let (t, _) = demo(DemoProfile::Single);
        let split = |matches_nodes| {
            ChannelLayout::TwoChannels(ChannelSplit {
                per_channel: vec![("A".into(), 16 * GIB), ("B".into(), 32 * GIB)],
                dual: 32 * GIB,
                single: 16 * GIB,
                matches_nodes,
                nodes_compared: true,
            })
        };
        let off = explanation(&split(false), &t, Lang::Es);
        assert!(off.contains("NUMA"), "{off}");
        let (two_nodes, _) = demo(DemoProfile::Mixed);
        let mismatch = explanation(&split(false), &two_nodes, Lang::Es);
        assert!(mismatch.contains("no coinciden"), "{mismatch}");
        assert!(!mismatch.contains("nodo 1"), "{mismatch}");
    }

    #[test]
    fn sin_totales_no_dice_que_no_coinciden() {
        let (two_nodes, _) = demo(DemoProfile::Mixed);
        let l = ChannelLayout::TwoChannels(ChannelSplit {
            per_channel: vec![("A".into(), 16 * GIB), ("B".into(), 32 * GIB)],
            dual: 32 * GIB,
            single: 16 * GIB,
            matches_nodes: false,
            nodes_compared: false,
        });
        let e = explanation(&l, &two_nodes, Lang::Es);
        assert!(!e.contains("no coinciden"), "{e}");
        assert!(e.contains("no se pudo comparar"), "{e}");
    }

    #[test]
    fn etiqueta_legible_sobre_cualquier_relleno() {
        assert_eq!(
            label_color(Color32::from_rgb(0x3C, 0x3C, 0x3C)),
            Color32::WHITE
        );
        assert_eq!(
            label_color(Color32::from_rgb(0x4C, 0x9A, 0xFF)),
            Color32::BLACK
        );
        assert_eq!(
            label_color(Color32::from_rgb(0xF2, 0x8C, 0x28)),
            Color32::BLACK
        );
    }

    #[test]
    fn otros_casos_tienen_texto() {
        let (t, _) = demo(DemoProfile::Single);
        for l in [
            ChannelLayout::Unrecognized,
            ChannelLayout::OneChannel { total: GIB },
            ChannelLayout::ManyChannels,
        ] {
            for lang in [Lang::Es, Lang::En] {
                assert!(!explanation(&l, &t, lang).is_empty(), "{l:?}");
            }
        }
        let (t, l) = demo(DemoProfile::Single);
        assert!(explanation(&l, &t, Lang::En).contains("dual channel"));
    }
}
