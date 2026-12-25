//! Report of the PC as text, Markdown (for forums and issues) and JSON.

use std::fmt::Write;

use crate::channels::{layout, ChannelLayout};
use crate::diagnose::{describe_live, live, LiveLine, LiveState};
use crate::i18n::{texts, Lang};
use crate::model::{MemoryInfo, MemoryModule, MemoryUnavailable, Sample, Topology};
use crate::verdict::{describe, evaluate, Level};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `[0,1,2,3,8]` → `0-3,8`.
pub fn fmt_list(ids: &[u32]) -> String {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < ids.len() {
        let start = ids[i];
        let mut end = start;
        while i + 1 < ids.len() && ids[i + 1] == end + 1 {
            i += 1;
            end = ids[i];
        }
        parts.push(if start == end {
            start.to_string()
        } else {
            format!("{start}-{end}")
        });
        i += 1;
    }
    parts.join(",")
}

/// Bytes → `16.0 GiB`.
pub fn fmt_gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
}

/// CPU model, or "Unknown" if the system does not report it.
pub fn cpu_label(t: &Topology, lang: Lang) -> &str {
    if t.cpu_model.trim().is_empty() {
        texts(lang).unknown
    } else {
        &t.cpu_model
    }
}

fn opt_gib(b: Option<u64>) -> String {
    b.map(fmt_gib).unwrap_or_else(|| "—".into())
}

fn symbol(l: Level) -> &'static str {
    match l {
        Level::Ok => "✓",
        Level::Info => "i",
        Level::Warn => "!",
    }
}

/// The "right now" line for a one-off report (no previous state).
fn live_line(t: &Topology, s: &Sample) -> Option<LiveLine> {
    live(t, s, &layout(&t.memory, t, Some(s)), LiveState::default()).0
}

/// A slot in one line: `P0 CHANNEL A / DIMM 1: 16.0 GiB DDR5 6400 MT/s Kingston KF556C40-16`.
pub fn fmt_module(m: &MemoryModule, lang: Lang) -> String {
    let tx = texts(lang);
    let details = if !m.is_installed() {
        tx.mem_empty.to_string()
    } else {
        let size = m
            .size
            .map(fmt_gib)
            .unwrap_or_else(|| tx.mem_size_unknown.into());
        let speed = m
            .configured_mts
            .or(m.speed_mts)
            .map(|v| format!("{v} MT/s"));
        [
            Some(size),
            m.mem_type.clone(),
            speed,
            m.manufacturer.clone(),
            m.part_number.clone(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
    };
    format!("{} / {}: {details}", m.bank_locator, m.device_locator)
}

/// Why there are no modules, or `None` if they could be read.
pub fn memory_unavailable_text(memory: &MemoryInfo, lang: Lang) -> Option<String> {
    let tx = texts(lang);
    match memory {
        MemoryInfo::Known { .. } => None,
        MemoryInfo::Unavailable { reason } => Some(match reason {
            MemoryUnavailable::NeedsRoot => tx.mem_needs_root.to_string(),
            MemoryUnavailable::NotSupported => tx.mem_not_supported.to_string(),
            MemoryUnavailable::Error(e) => tx.mem_error.replace("{err}", e),
        }),
    }
}

/// `Dual channel: 32.0 GiB · Single channel: 16.0 GiB`, only when the split holds: it
/// matches the nodes, or there is a single node (NUMA disabled) and the RAM is mixed.
pub fn split_text(t: &Topology, s: &Sample, lang: Lang) -> Option<String> {
    match layout(&t.memory, t, Some(s)) {
        ChannelLayout::TwoChannels(sp)
            if sp.single > 0 && (sp.matches_nodes || t.nodes.len() == 1) =>
        {
            Some(
                texts(lang)
                    .mem_split
                    .replace("{dual}", &fmt_gib(sp.dual))
                    .replace("{single}", &fmt_gib(sp.single)),
            )
        }
        _ => None,
    }
}

fn modules(memory: &MemoryInfo) -> &[MemoryModule] {
    match memory {
        MemoryInfo::Known { modules, .. } => modules,
        MemoryInfo::Unavailable { .. } => &[],
    }
}

/// One row per node, already formatted.
struct Row {
    id: u32,
    threads: String,
    total: String,
    used: String,
    available: String,
    cached: String,
    cpu: String,
}

fn rows(t: &Topology, s: &Sample, lang: Lang) -> Vec<Row> {
    let tx = texts(lang);
    t.nodes
        .iter()
        .map(|n| {
            let ns = s.node(n.id);
            let mem = ns.map(|x| &x.mem);
            let used = mem.and_then(|m| m.used()).map(fmt_gib);
            let pct = mem
                .and_then(|m| m.used_pct())
                .map(|p| format!(" ({p:.0} %)"));
            Row {
                id: n.id,
                threads: if n.cpus.is_empty() {
                    tx.memory_only.to_string()
                } else {
                    format!("{} ({})", fmt_list(&n.cpus), n.cpus.len())
                },
                total: opt_gib(mem.and_then(|m| m.total)),
                used: format!(
                    "{}{}",
                    used.unwrap_or_else(|| "—".into()),
                    pct.unwrap_or_default()
                ),
                available: opt_gib(mem.map(|m| m.available)),
                cached: opt_gib(mem.and_then(|m| m.cached)),
                cpu: s
                    .node_cpu_avg(n)
                    .map(|c| format!("{c:.0} %"))
                    .unwrap_or_else(|| "—".into()),
            }
        })
        .collect()
}

pub fn to_text(t: &Topology, s: &Sample, lang: Lang) -> String {
    let tx = texts(lang);
    let mut o = String::new();
    let _ = writeln!(o, "{}", tx.report_title);
    let _ = writeln!(o, "{}: {}", tx.label_os, t.os);
    let _ = writeln!(o, "{}: {}", tx.label_cpu, cpu_label(t, lang));
    let _ = writeln!(o, "{}: {}", tx.label_threads, t.logical_cpus);
    let _ = writeln!(o);
    for (level, title, detail) in describe(&evaluate(t), lang) {
        let _ = writeln!(o, "[{}] {title}", symbol(level));
        let _ = writeln!(o, "    {detail}");
    }
    if let Some(line) = live_line(t, s) {
        let (title, detail) = describe_live(&line, lang);
        let _ = writeln!(o, "[{}] {title}", symbol(line.level));
        if let Some(d) = detail {
            let _ = writeln!(o, "    {d}");
        }
    }
    for r in rows(t, s, lang) {
        let _ = writeln!(o);
        let _ = writeln!(o, "{} {}", tx.label_node, r.id);
        let _ = writeln!(o, "  {}: {}", tx.col_threads, r.threads);
        let _ = writeln!(o, "  {}: {}", tx.col_total, r.total);
        let _ = writeln!(o, "  {}: {}", tx.col_used, r.used);
        let _ = writeln!(o, "  {}: {}", tx.col_available, r.available);
        let _ = writeln!(o, "  {}: {}", tx.col_cached, r.cached);
        let _ = writeln!(o, "  {}: {}", tx.col_cpu, r.cpu);
    }
    if let Some(d) = &t.distances {
        let _ = writeln!(o);
        let _ = writeln!(o, "{}", tx.label_distances);
        for (n, row) in t.nodes.iter().zip(d) {
            let cells: Vec<String> = row.iter().map(|v| format!("{v:>4}")).collect();
            let _ = writeln!(o, "  {:>3}:{}", n.id, cells.join(""));
        }
    }
    let _ = writeln!(o);
    let _ = writeln!(o, "{}", tx.mem_title);
    match memory_unavailable_text(&t.memory, lang) {
        Some(why) => {
            let _ = writeln!(o, "  {why}");
        }
        None => {
            for m in modules(&t.memory) {
                let _ = writeln!(o, "  {}", fmt_module(m, lang));
            }
            if let Some(split) = split_text(t, s, lang) {
                let _ = writeln!(o, "  {split}");
            }
        }
    }
    let _ = writeln!(o);
    let _ = writeln!(o, "{} {VERSION}", tx.generated_by);
    o
}

pub fn to_markdown(t: &Topology, s: &Sample, lang: Lang) -> String {
    let tx = texts(lang);
    let mut o = String::new();
    let _ = writeln!(o, "### {}", tx.report_title);
    let _ = writeln!(o);
    let _ = writeln!(o, "- **{}:** {}", tx.label_os, t.os);
    let _ = writeln!(o, "- **{}:** {}", tx.label_cpu, cpu_label(t, lang));
    let _ = writeln!(o, "- **{}:** {}", tx.label_threads, t.logical_cpus);
    for (level, title, detail) in describe(&evaluate(t), lang) {
        let _ = writeln!(
            o,
            "- **{}:** {} {title}. {detail}",
            tx.label_verdict,
            symbol(level)
        );
    }
    if let Some(line) = live_line(t, s) {
        let (title, detail) = describe_live(&line, lang);
        let detail = detail.map(|d| format!(" {d}")).unwrap_or_default();
        let _ = writeln!(o, "- {} {title}{detail}", symbol(line.level));
    }
    let _ = writeln!(o);
    let _ = writeln!(
        o,
        "| {} | {} | {} | {} | {} | {} | {} |",
        tx.label_node,
        tx.col_threads,
        tx.col_total,
        tx.col_used,
        tx.col_available,
        tx.col_cached,
        tx.col_cpu
    );
    let _ = writeln!(o, "|---|---|---|---|---|---|---|");
    for r in rows(t, s, lang) {
        let _ = writeln!(
            o,
            "| {} | {} | {} | {} | {} | {} | {} |",
            r.id, r.threads, r.total, r.used, r.available, r.cached, r.cpu
        );
    }
    if let Some(d) = &t.distances {
        let _ = writeln!(o);
        let _ = writeln!(o, "{}:", tx.label_distances);
        let _ = writeln!(o);
        let _ = writeln!(o, "```");
        for (n, row) in t.nodes.iter().zip(d) {
            let cells: Vec<String> = row.iter().map(|v| format!("{v:>4}")).collect();
            let _ = writeln!(o, "{:>3}:{}", n.id, cells.join(""));
        }
        let _ = writeln!(o, "```");
    }
    let _ = writeln!(o);
    let _ = writeln!(o, "**{}**", tx.mem_title);
    let _ = writeln!(o);
    match memory_unavailable_text(&t.memory, lang) {
        Some(why) => {
            let _ = writeln!(o, "{why}");
        }
        None => {
            let _ = writeln!(
                o,
                "| {} | {} | {} | {} | {} | {} | {} |",
                tx.mem_col_channel,
                tx.mem_col_slot,
                tx.mem_col_size,
                tx.mem_col_type,
                tx.mem_col_speed,
                tx.mem_col_maker,
                tx.mem_col_model
            );
            let _ = writeln!(o, "|---|---|---|---|---|---|---|");
            for m in modules(&t.memory) {
                let size = if !m.is_installed() {
                    tx.mem_empty.to_string()
                } else {
                    m.size
                        .map(fmt_gib)
                        .unwrap_or_else(|| tx.mem_size_unknown.into())
                };
                let speed = m
                    .configured_mts
                    .or(m.speed_mts)
                    .map(|v| format!("{v} MT/s"))
                    .unwrap_or_default();
                let _ = writeln!(
                    o,
                    "| {} | {} | {size} | {} | {speed} | {} | {} |",
                    m.bank_locator,
                    m.device_locator,
                    m.mem_type.as_deref().unwrap_or(""),
                    m.manufacturer.as_deref().unwrap_or(""),
                    m.part_number.as_deref().unwrap_or("")
                );
            }
            if let Some(split) = split_text(t, s, lang) {
                let _ = writeln!(o);
                let _ = writeln!(o, "{split}");
            }
        }
    }
    let _ = writeln!(o);
    let _ = writeln!(o, "_{} {VERSION}_", tx.generated_by);
    o
}

pub fn to_json(t: &Topology, s: &Sample) -> String {
    let live = live_line(t, s).map(|line| {
        let mut v = serde_json::to_value(&line).unwrap_or_default();
        if let Some(obj) = v.as_object_mut() {
            obj.insert("text".into(), describe_live(&line, Lang::En).0.into());
        }
        v
    });
    let v = serde_json::json!({
        "version": VERSION,
        "topology": t,
        "sample": s,
        "verdict": evaluate(t),
        "channels": layout(&t.memory, t, Some(s)),
        "live": live,
    });
    serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::demo::{DemoProfile, DemoProvider};
    use crate::provider::NumaProvider;

    fn demo(profile: DemoProfile) -> (Topology, Sample) {
        let mut p = DemoProvider::new(profile, 5);
        (p.topology().unwrap(), p.sample().unwrap())
    }

    #[test]
    fn compact_lists() {
        assert_eq!(fmt_list(&[0, 1, 2, 3, 8]), "0-3,8");
        assert_eq!(fmt_list(&[5]), "5");
        assert_eq!(fmt_list(&[]), "");
        assert_eq!(fmt_list(&[0, 2, 3]), "0,2-3");
    }

    #[test]
    fn gibibytes() {
        assert_eq!(fmt_gib(16 * 1024 * 1024 * 1024), "16.0 GiB");
        assert_eq!(fmt_gib(1536 * 1024 * 1024), "1.5 GiB");
    }

    #[test]
    fn text_of_the_mixed_profile() {
        let (t, s) = demo(DemoProfile::Mixed);
        let r = to_text(&t, &s, Lang::Es);
        assert!(r.contains("solo memoria"), "{r}");
        assert!(r.contains("Nodo 1"), "{r}");
        assert!(r.contains("16.0 GiB"), "{r}");
        assert!(r.contains("0-11"), "{r}");
        assert!(r.contains("AMD Ryzen 5 7600"), "{r}");
        assert!(r.contains(VERSION), "{r}");
    }

    #[test]
    fn unknown_cpu_in_the_language_of_the_report() {
        let (mut t, s) = demo(DemoProfile::Single);
        t.cpu_model = String::new();
        assert!(to_text(&t, &s, Lang::Es).contains("Procesador: Desconocido"));
        assert!(to_text(&t, &s, Lang::En).contains("Processor: Unknown"));
        assert!(to_markdown(&t, &s, Lang::En).contains("Unknown"));
    }

    #[test]
    fn text_in_english() {
        let (t, s) = demo(DemoProfile::Mixed);
        let r = to_text(&t, &s, Lang::En);
        assert!(
            r.contains("memory-only") || r.contains("memory only"),
            "{r}"
        );
        assert!(r.contains("Node 1"), "{r}");
    }

    #[test]
    fn markdown_has_table_and_distances() {
        let (t, s) = demo(DemoProfile::Server);
        let r = to_markdown(&t, &s, Lang::Es);
        assert!(r.contains("| Nodo |"), "{r}");
        assert!(r.contains("|---"), "{r}");
        assert!(r.contains("Distancias"), "{r}");
        assert_eq!(r.matches("\n| 3 |").count(), 1, "{r}");
    }

    #[test]
    fn text_lists_the_modules() {
        let (t, s) = demo(DemoProfile::Mixed);
        let r = to_text(&t, &s, Lang::Es);
        assert!(r.contains("P0 CHANNEL B / DIMM 1: 32.0 GiB DDR5"), "{r}");
        assert!(r.contains("P0 CHANNEL A / DIMM 0: vacío"), "{r}");
        assert!(
            r.contains("Doble canal: 32.0 GiB · Un solo canal: 16.0 GiB"),
            "{r}"
        );
        assert!(r.contains("Ahora:"), "{r}");
    }

    #[test]
    fn markdown_has_the_module_table() {
        let (t, s) = demo(DemoProfile::Mixed);
        let r = to_markdown(&t, &s, Lang::Es);
        assert!(r.contains("| P0 CHANNEL A | DIMM 1 | 16.0 GiB |"), "{r}");
        assert_eq!(r.matches("| P0 CHANNEL").count(), 4, "{r}");
    }

    #[test]
    fn json_has_memory_and_live_line() {
        let (t, s) = demo(DemoProfile::Mixed);
        let v: serde_json::Value = serde_json::from_str(&to_json(&t, &s)).unwrap();
        assert_eq!(v["topology"]["memory"]["status"], "Known");
        assert_eq!(v["channels"]["kind"], "TwoChannels");
        assert!(v["live"]["kind"].is_object(), "{v:#}");
        assert!(v["live"]["text"].as_str().unwrap().contains("Now:"));
    }

    #[test]
    fn report_without_module_data() {
        let (mut t, s) = demo(DemoProfile::Mixed);
        t.memory = crate::model::MemoryInfo::Unavailable {
            reason: crate::model::MemoryUnavailable::NeedsRoot,
        };
        let r = to_text(&t, &s, Lang::Es);
        assert!(r.contains("sudo numa-monitor --report"), "{r}");
        assert!(!r.contains("Doble canal"), "{r}");
        assert!(to_markdown(&t, &s, Lang::En).contains("sudo numa-monitor --report"));
    }

    #[test]
    fn json_has_the_verdict() {
        let (t, s) = demo(DemoProfile::Mixed);
        let v: serde_json::Value = serde_json::from_str(&to_json(&t, &s)).unwrap();
        assert_eq!(v["verdict"]["verdict"]["kind"], "MemoryOnly");
        assert_eq!(v["version"], VERSION);
        assert_eq!(
            v["topology"]["nodes"][1]["cpus"].as_array().unwrap().len(),
            0
        );
        assert!(v["sample"]["nodes"][0]["mem"]["total"].as_u64().unwrap() > 0);
    }
}
