//! The Modules view: the RAM sticks in their slots, with the part of each one that runs in
//! dual channel, and what that means.

use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Stroke, StrokeKind, Ui};

use super::theme::Palette;
use super::widgets::{
    chip, chip_level, chip_size, describe_drawing, paragraph, small, swatch, title,
};
use crate::channels::{channel_of, ChannelLayout, ChannelSplit};
use crate::i18n::{texts, Lang, Texts};
use crate::model::{MemoryInfo, MemoryModule, MemorySource, Topology};
use crate::report::{fmt_gib, fmt_round, memory_unavailable_text, module_cells, module_headers};

/// With more slots than this (servers), a table reads better than the drawing.
const MAX_STICKS: usize = 8;
const CHIPS_PER_ROW: u64 = 16;

/// What the split means in one to three sentences, without claiming more than the data does.
fn explanation(layout: &ChannelLayout, topo: &Topology, t: &Texts) -> String {
    let fill = |template: &str, sp: &ChannelSplit| {
        template
            .replace("{total}", &fmt_gib(sp.dual + sp.single))
            .replace("{dual}", &fmt_gib(sp.dual))
            .replace("{single}", &fmt_gib(sp.single))
    };
    match layout {
        ChannelLayout::TwoChannels(sp) if sp.single == 0 => fill(t.mem_expl_even, sp),
        ChannelLayout::TwoChannels(sp) => match claimed_nodes(sp, topo) {
            Some((cpu, mem)) => fill(t.mem_expl_split, sp)
                .replace("{cpu_node}", &cpu.to_string())
                .replace("{mem_node}", &mem.to_string()),
            None if topo.nodes.len() == 1 => fill(t.mem_expl_numa_off, sp),
            None if !sp.nodes_compared => fill(t.mem_expl_cannot_check, sp),
            None => fill(t.mem_expl_mismatch, sp),
        },
        ChannelLayout::OneChannel { .. } => t.mem_expl_one_channel.to_string(),
        ChannelLayout::ManyChannels => t.mem_expl_many.to_string(),
        ChannelLayout::Unrecognized => t.mem_expl_unrecognized.to_string(),
    }
}

/// The nodes of the dual and the single part, if the split matches them.
fn claimed_nodes(sp: &ChannelSplit, topo: &Topology) -> Option<(u32, u32)> {
    if !sp.matches_nodes {
        return None;
    }
    Some((topo.first_with_cpus()?, topo.first_memory_only()?))
}

/// How to paint the chips: the first `dual_per_channel` bytes of each channel in one color
/// and the rest in another.
struct Colors {
    dual: Color32,
    single: Color32,
    dual_per_channel: u64,
}

pub fn show(ui: &mut Ui, lang: Lang, topo: &Topology, layout: &ChannelLayout) {
    let t = texts(lang);
    let MemoryInfo::Known { modules, source } = &topo.memory else {
        title(ui, t.mem_title);
        paragraph(
            ui,
            memory_unavailable_text(&topo.memory, lang).unwrap_or_default(),
        );
        return;
    };
    paragraph(ui, explanation(layout, topo, t));
    ui.add_space(8.0);
    if modules.len() <= MAX_STICKS {
        sticks(ui, t, topo, layout, modules);
    } else {
        table(ui, t, modules);
    }
    ui.add_space(8.0);
    small(
        ui,
        match source {
            MemorySource::Smbios => t.mem_source_smbios,
            MemorySource::Demo => t.mem_source_demo,
        },
    );
}

fn sticks(
    ui: &mut Ui,
    t: &Texts,
    topo: &Topology,
    layout: &ChannelLayout,
    modules: &[MemoryModule],
) {
    let p = Palette::of(ui);
    let colors = match layout {
        ChannelLayout::TwoChannels(sp) => {
            let nodes = claimed_nodes(sp, topo).map(|(cpu, mem)| (p.node(cpu), p.node(mem)));
            // Without a node to name, the single-channel part is only paler.
            let (dual, single) = nodes.unwrap_or((p.silk_dim, p.line));
            Colors {
                dual,
                single,
                dual_per_channel: sp.dual / 2,
            }
        }
        _ => Colors {
            dual: p.silk_dim,
            single: p.silk_dim,
            dual_per_channel: 0,
        },
    };
    let largest = modules.iter().filter_map(|m| m.size).max().unwrap_or(0);
    let size = chip_size(largest, 2 * CHIPS_PER_ROW);
    ui.horizontal(|ui| {
        small(ui, t.legend_chip.replace("{size}", &fmt_round(size)));
        if let ChannelLayout::TwoChannels(sp) = layout {
            for (bytes, color, label) in [
                (sp.dual, colors.dual, t.dual_channel),
                (sp.single, colors.single, t.single_channel),
            ] {
                if bytes > 0 {
                    ui.add_space(6.0);
                    swatch(ui, color);
                    small(ui, format!("{} {label}", fmt_gib(bytes)));
                }
            }
        }
    });
    ui.add_space(4.0);

    // Bytes of the channel that earlier sticks already took.
    let mut before = 0;
    for (i, m) in modules.iter().enumerate() {
        let channel = channel_of(&m.bank_locator);
        if i == 0 || channel != channel_of(&modules[i - 1].bank_locator) {
            before = 0;
            if !m.bank_locator.is_empty() {
                ui.add_space(8.0);
                title(ui, channel_name(t, m));
            }
        }
        stick(ui, t, m, &colors, size, before);
        before += m.size.unwrap_or(0);
    }
}

/// `Channel A` for the only socket of a PC; anything else, as the firmware says it.
fn channel_name(t: &Texts, m: &MemoryModule) -> String {
    let channel = channel_of(&m.bank_locator);
    match channel
        .as_deref()
        .and_then(|c| c.strip_prefix("P0 CHANNEL "))
    {
        Some(letter) => format!("{} {letter}", t.mem_col_channel),
        None => m.bank_locator.clone(),
    }
}

fn stick(ui: &mut Ui, t: &Texts, m: &MemoryModule, colors: &Colors, size: u64, before: u64) {
    let p = Palette::of(ui);
    let [_, slot, details @ ..] = module_cells(m, t);
    let details: Vec<String> = details.into_iter().filter(|d| !d.is_empty()).collect();
    let details = details.join("  ");
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        let width = (ui.available_width() * 0.6).clamp(260.0, 620.0);
        // Every stick is as tall as the ones with two rows of chips; an empty slot is flat.
        let height = if m.is_installed() { 68.0 } else { 14.0 };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let painter = ui.painter();
        let border = Stroke::new(1.0, p.line);
        if m.is_installed() {
            painter.rect(rect, 3.0, p.board, border, StrokeKind::Inside);
            fingers(ui, rect);
            let area = Rect::from_min_max(rect.min + vec2(10.0, 9.0), rect.max - vec2(10.0, 13.0));
            let chips = m.size.unwrap_or(0).div_ceil(size);
            // A single row sits in the middle, with taller chips.
            let rows = chips.div_ceil(CHIPS_PER_ROW).max(1);
            let pitch = vec2(
                (area.width() + 4.0) / CHIPS_PER_ROW as f32,
                ((area.height() + 4.0) / rows as f32).min(34.0),
            );
            let top = area.center().y - (rows as f32 * pitch.y - 4.0) / 2.0;
            for i in 0..chips {
                let at = vec2(
                    (i % CHIPS_PER_ROW) as f32 * pitch.x,
                    (i / CHIPS_PER_ROW) as f32 * pitch.y,
                );
                let body = Rect::from_min_size(pos2(area.left(), top) + at, pitch - vec2(4.0, 4.0));
                let dual = colors.dual_per_channel.saturating_sub(before);
                let color = if colors.dual_per_channel == 0 || chip_level(i, size, dual) > 0.0 {
                    colors.dual
                } else {
                    colors.single
                };
                chip(ui, body, color, 1.0, 0.0);
            }
        } else {
            // The slot with nothing in it: two latches and the contacts.
            painter.rect(rect, 2.0, p.chip, border, StrokeKind::Inside);
            let y = rect.center().y;
            painter.hline(rect.shrink(8.0).x_range(), y, border);
        }
        describe_drawing(&response, &format!("{slot}: {details}"));
        if !m.is_installed() {
            small(ui, format!("{slot}: {details}"));
            return;
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(slot);
            small(ui, details);
        });
    });
}

/// The contacts along the bottom edge, with the notch that keeps a stick from going in
/// backwards.
fn fingers(ui: &Ui, rect: Rect) {
    let p = Palette::of(ui);
    let gold = p.node(0);
    let (from, to) = (rect.left() + 10.0, rect.right() - 10.0);
    let notch = rect.left() + rect.width() * 0.53;
    let mut x = from;
    while x < to {
        if (x - notch).abs() > 7.0 {
            let y = rect.bottom() - 7.0..=rect.bottom() - 1.5;
            ui.painter().vline(x, y, Stroke::new(2.0, gold));
        }
        x += 5.0;
    }
    let cut = Rect::from_center_size(pos2(notch, rect.bottom() - 2.0), vec2(6.0, 7.0));
    ui.painter().rect_filled(cut, 2.0, p.ground);
}

fn table(ui: &mut Ui, t: &Texts, modules: &[MemoryModule]) {
    let p = Palette::of(ui);
    egui::Grid::new("modules")
        .spacing([22.0, 8.0])
        .show(ui, |ui| {
            for header in module_headers(t) {
                small(ui, header);
            }
            ui.end_row();
            for m in modules {
                let color = if m.is_installed() { p.silk } else { p.silk_dim };
                for cell in module_cells(m, t) {
                    ui.colored_label(color, cell);
                }
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channels::layout;
    use crate::model::GIB;
    use crate::provider::demo::{DemoProfile, DemoProvider};
    use crate::provider::NumaProvider;

    fn demo(profile: DemoProfile) -> (Topology, ChannelLayout) {
        let mut p = DemoProvider::new(profile, 3);
        let t = p.topology().unwrap();
        let s = p.sample().unwrap();
        let l = layout(&t.memory, &t, Some(&s));
        (t, l)
    }

    fn mixed_split(matches_nodes: bool, nodes_compared: bool) -> ChannelLayout {
        ChannelLayout::TwoChannels(ChannelSplit {
            per_channel: vec![("A".into(), 16 * GIB), ("B".into(), 32 * GIB)],
            dual: 32 * GIB,
            single: 16 * GIB,
            matches_nodes,
            nodes_compared,
        })
    }

    #[test]
    fn explains_the_confirmed_split() {
        let (t, l) = demo(DemoProfile::Mixed);
        let e = explanation(&l, &t, texts(Lang::En));
        assert!(e.contains("32.0 GiB") && e.contains("16.0 GiB"), "{e}");
        assert!(e.contains("node 0") && e.contains("node 1"), "{e}");
    }

    #[test]
    fn never_names_a_node_without_confirmation() {
        let en = texts(Lang::En);
        let (single, _) = demo(DemoProfile::Single);
        let (mixed, _) = demo(DemoProfile::Mixed);
        let off = explanation(&mixed_split(false, true), &single, en);
        assert!(off.contains("NUMA disabled"), "{off}");
        let mismatch = explanation(&mixed_split(false, true), &mixed, en);
        assert!(mismatch.contains("do not match"), "{mismatch}");
        let unknown = explanation(&mixed_split(false, false), &mixed, en);
        assert!(unknown.contains("could not be compared"), "{unknown}");
        for text in [off, mismatch, unknown] {
            assert!(!text.contains("node 1"), "{text}");
        }
    }
}
