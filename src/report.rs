//! Report of the PC as text, Markdown (for forums and issues) and JSON.

use std::fmt::Write;

use crate::channels::{layout, ChannelLayout};
use crate::diagnose::{describe_live, live, LiveLine, LiveState};
use crate::i18n::{texts, Lang, Texts};
use crate::model::{MemoryInfo, MemoryModule, MemoryUnavailable, Sample, Topology, GIB};
use crate::programs::ProgramScan;
use crate::verdict::{describe, evaluate, Level};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `[0,1,2,3,8]` → `0-3,8`.
pub fn fmt_list(ids: &[u32]) -> String {
    ids.chunk_by(|a, b| *b == a + 1)
        .map(|run| match run {
            [one] => one.to_string(),
            _ => format!("{}-{}", run[0], run[run.len() - 1]),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Bytes → `16.0 GiB`.
pub fn fmt_gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / GIB as f64)
}

/// CPU model, or "Unknown" if the system does not report it.
pub fn cpu_label(t: &Topology, lang: Lang) -> &str {
    if t.cpu_model.trim().is_empty() {
        texts(lang).unknown
    } else {
        &t.cpu_model
    }
}

fn or_dash(value: Option<String>) -> String {
    value.unwrap_or_else(|| "—".into())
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

/// The columns of the module table, in the order of [`module_cells`].
pub fn module_headers(tx: &Texts) -> [&'static str; 7] {
    [
        tx.mem_col_channel,
        tx.mem_col_slot,
        tx.mem_col_size,
        tx.mem_col_type,
        tx.mem_col_speed,
        tx.mem_col_maker,
        tx.mem_col_model,
    ]
}

/// Channel, slot, size, type, speed, maker and model. What is not known stays empty.
pub fn module_cells(m: &MemoryModule, tx: &Texts) -> [String; 7] {
    let size = match m.size {
        _ if !m.is_installed() => tx.mem_empty.into(),
        Some(bytes) => fmt_gib(bytes),
        None => tx.mem_size_unknown.into(),
    };
    let speed = match (m.configured_mts, m.speed_mts) {
        // The speed it runs at, and the top one if it is a different one.
        (Some(now), Some(max)) if now != max => {
            let max = tx.mem_speed_max.replace("{v}", &max.to_string());
            format!("{now} MT/s ({max})")
        }
        (Some(v), _) | (None, Some(v)) => format!("{v} MT/s"),
        (None, None) => String::new(),
    };
    let text = |v: &Option<String>| v.clone().unwrap_or_default();
    [
        m.bank_locator.clone(),
        m.device_locator.clone(),
        size,
        text(&m.mem_type),
        speed,
        text(&m.manufacturer),
        text(&m.part_number),
    ]
}

/// Why there are no modules, or `None` if they could be read.
pub fn memory_unavailable_text(memory: &MemoryInfo, lang: Lang) -> Option<String> {
    let tx = texts(lang);
    match memory {
        MemoryInfo::Known { .. } => None,
        MemoryInfo::Unavailable { reason } => Some(match reason {
            MemoryUnavailable::NeedsRoot => tx.mem_needs_root.to_string(),
            MemoryUnavailable::NotSupported => tx.mem_not_supported.to_string(),
            MemoryUnavailable::NoModules => tx.mem_no_modules.to_string(),
            MemoryUnavailable::Error(e) => tx.mem_error.replace("{err}", e),
        }),
    }
}

/// `Dual channel: 32.0 GiB · Single channel: 16.0 GiB`, only when the split holds: it
/// matches the nodes, or there is a single node (NUMA disabled) and the RAM is mixed.
fn split_text(t: &Topology, s: &Sample, tx: &Texts) -> Option<String> {
    match layout(&t.memory, t, Some(s)) {
        ChannelLayout::TwoChannels(sp)
            if sp.single > 0 && (sp.matches_nodes || t.nodes.len() == 1) =>
        {
            Some(
                tx.mem_split
                    .replace("{dual}", &fmt_gib(sp.dual))
                    .replace("{single}", &fmt_gib(sp.single)),
            )
        }
        _ => None,
    }
}

/// Verdict, warnings and the "right now" line: symbol, headline and detail.
fn findings(t: &Topology, s: &Sample, lang: Lang) -> Vec<(&'static str, String, Option<String>)> {
    let mut out: Vec<_> = describe(&evaluate(t), lang)
        .into_iter()
        .map(|(level, title, detail)| (symbol(level), title, Some(detail)))
        .collect();
    out.extend(live_line(t, s).map(|line| {
        let (title, detail) = describe_live(&line, lang);
        (symbol(line.level), title, detail)
    }));
    out
}

fn node_headers(tx: &Texts) -> [&'static str; 7] {
    [
        tx.label_node,
        tx.col_threads,
        tx.col_total,
        tx.col_used,
        tx.col_available,
        tx.col_cached,
        tx.col_cpu,
    ]
}

/// One row per node, in the order of [`node_headers`].
fn node_rows(t: &Topology, s: &Sample, tx: &Texts) -> Vec<[String; 7]> {
    let row = |n: &crate::model::Node| {
        let mem = s.node(n.id).map(|x| &x.mem);
        let gib = |bytes: Option<u64>| or_dash(bytes.map(fmt_gib));
        let used = gib(mem.and_then(|m| m.used()));
        [
            n.id.to_string(),
            if n.cpus.is_empty() {
                tx.memory_only.to_string()
            } else {
                format!("{} ({})", fmt_list(&n.cpus), n.cpus.len())
            },
            gib(mem.and_then(|m| m.total)),
            match mem.and_then(|m| m.used_pct()) {
                Some(pct) => format!("{used} ({pct:.0} %)"),
                None => used,
            },
            gib(mem.map(|m| m.available)),
            gib(mem.and_then(|m| m.cached)),
            or_dash(s.node_cpu_avg(n).map(|c| format!("{c:.0} %"))),
        ]
    };
    t.nodes.iter().map(row).collect()
}

fn distance_lines(t: &Topology) -> Vec<String> {
    let rows = t.nodes.iter().zip(t.distances.iter().flatten());
    rows.map(|(n, row)| {
        let cells: String = row.iter().map(|v| format!("{v:>4}")).collect();
        format!("{:>3}:{cells}", n.id)
    })
    .collect()
}

fn markdown_table<const N: usize>(headers: [&str; N], rows: &[[String; N]]) -> String {
    let mut o = format!("| {} |\n|{}\n", headers.join(" | "), "---|".repeat(N));
    for row in rows {
        let _ = writeln!(o, "| {} |", row.join(" | "));
    }
    o
}

pub fn to_text(t: &Topology, s: &Sample, lang: Lang) -> String {
    let tx = texts(lang);
    let mut o = format!(
        "{}\n{}: {}\n{}: {}\n{}: {}\n\n",
        tx.report_title,
        tx.label_os,
        t.os,
        tx.label_cpu,
        cpu_label(t, lang),
        tx.label_threads,
        t.logical_cpus
    );
    for (symbol, title, detail) in findings(t, s, lang) {
        let _ = writeln!(o, "[{symbol}] {title}");
        if let Some(detail) = detail {
            let _ = writeln!(o, "    {detail}");
        }
    }
    for row in node_rows(t, s, tx) {
        let _ = writeln!(o, "\n{} {}", tx.label_node, row[0]);
        for (header, value) in node_headers(tx).iter().zip(&row).skip(1) {
            let _ = writeln!(o, "  {header}: {value}");
        }
    }
    if t.distances.is_some() {
        let _ = writeln!(o, "\n{}", tx.label_distances);
        for line in distance_lines(t) {
            let _ = writeln!(o, "  {line}");
        }
    }
    let _ = writeln!(o, "\n{}", tx.mem_title);
    if let Some(why) = memory_unavailable_text(&t.memory, lang) {
        let _ = writeln!(o, "  {why}");
    }
    for m in t.memory.modules() {
        let [channel, slot, details @ ..] = module_cells(m, tx);
        let details: Vec<String> = details.into_iter().filter(|d| !d.is_empty()).collect();
        let _ = writeln!(o, "  {channel} / {slot}: {}", details.join(" "));
    }
    if let Some(split) = split_text(t, s, tx) {
        let _ = writeln!(o, "  {split}");
    }
    let _ = writeln!(o, "\n{} {VERSION}", tx.generated_by);
    o
}

pub fn to_markdown(t: &Topology, s: &Sample, lang: Lang) -> String {
    let tx = texts(lang);
    let mut o = format!(
        "### {}\n\n- **{}:** {}\n- **{}:** {}\n- **{}:** {}\n",
        tx.report_title,
        tx.label_os,
        t.os,
        tx.label_cpu,
        cpu_label(t, lang),
        tx.label_threads,
        t.logical_cpus
    );
    for (symbol, title, detail) in findings(t, s, lang) {
        let detail = detail.map(|d| format!(" {d}")).unwrap_or_default();
        let stop = if title.ends_with('.') { "" } else { "." };
        let _ = writeln!(o, "- {symbol} **{title}{stop}**{detail}");
    }
    let nodes = markdown_table(node_headers(tx), &node_rows(t, s, tx));
    let _ = write!(o, "\n{nodes}");
    if t.distances.is_some() {
        let lines = distance_lines(t).join("\n");
        let _ = writeln!(o, "\n{}:\n\n```\n{lines}\n```", tx.label_distances);
    }
    let _ = writeln!(o, "\n**{}**\n", tx.mem_title);
    match memory_unavailable_text(&t.memory, lang) {
        Some(why) => {
            let _ = writeln!(o, "{why}");
        }
        None => {
            let modules: Vec<_> = t
                .memory
                .modules()
                .iter()
                .map(|m| module_cells(m, tx))
                .collect();
            let _ = write!(o, "{}", markdown_table(module_headers(tx), &modules));
        }
    }
    if let Some(split) = split_text(t, s, tx) {
        let _ = writeln!(o, "\n{split}");
    }
    let _ = writeln!(o, "\n_{} {VERSION}_", tx.generated_by);
    o
}

/// The programs as a table for the terminal, with a column per node.
pub fn programs_to_text(t: &Topology, scan: &ProgramScan, lang: Lang) -> String {
    let tx = texts(lang);
    let nodes: Vec<u32> = t.nodes.iter().map(|n| n.id).collect();
    let mut o = format!("{:<32}{:>10}", tx.prog_name, tx.prog_processes);
    for id in &nodes {
        let _ = write!(o, "{:>14}", format!("{} {id}", tx.label_node));
    }
    let _ = writeln!(o, "{:>14}", tx.col_total);
    for p in &scan.programs {
        // Longer names would push the columns out of place.
        let name: String = p.name.chars().take(31).collect();
        let _ = write!(o, "{name:<32}{:>10}", p.processes);
        for &id in &nodes {
            let _ = write!(o, "{:>14}", fmt_mib(p.on(id)));
        }
        let _ = writeln!(o, "{:>14}", fmt_mib(p.total()));
    }
    if scan.unreadable > 0 {
        let note = tx
            .prog_unreadable
            .replace("{n}", &scan.unreadable.to_string());
        let _ = writeln!(o, "\n{note}");
    }
    o
}

/// A round size, as the ones of a module: `512 MiB`, `16 GiB`.
pub fn fmt_round(bytes: u64) -> String {
    if bytes >= GIB {
        format!("{} GiB", bytes / GIB)
    } else {
        format!("{} MiB", bytes >> 20)
    }
}

/// Bytes → `512 MiB`, or `1.5 GiB` from one GiB up.
pub fn fmt_mib(bytes: u64) -> String {
    if bytes >= GIB {
        fmt_gib(bytes)
    } else {
        format!("{} MiB", bytes.div_ceil(1 << 20))
    }
}

pub fn to_json(t: &Topology, s: &Sample) -> anyhow::Result<String> {
    let live = match live_line(t, s) {
        Some(line) => {
            let mut v = serde_json::to_value(&line)?;
            v["text"] = describe_live(&line, Lang::En).0.into();
            v
        }
        None => serde_json::Value::Null,
    };
    let report = serde_json::json!({
        "version": VERSION,
        "topology": t,
        "sample": s,
        "verdict": evaluate(t),
        "channels": layout(&t.memory, t, Some(s)),
        "live": live,
    });
    Ok(serde_json::to_string_pretty(&report)?)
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
        assert!(r.contains("Todo entra en"), "{r}");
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
        let v: serde_json::Value = serde_json::from_str(&to_json(&t, &s).unwrap()).unwrap();
        assert_eq!(v["topology"]["memory"]["status"], "Known");
        assert_eq!(v["channels"]["kind"], "TwoChannels");
        assert!(v["live"]["kind"].is_object(), "{v:#}");
        assert!(v["live"]["text"]
            .as_str()
            .unwrap()
            .contains("Everything fits"));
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
        let v: serde_json::Value = serde_json::from_str(&to_json(&t, &s).unwrap()).unwrap();
        assert_eq!(v["verdict"]["verdict"]["kind"], "MemoryOnly");
        assert_eq!(v["version"], VERSION);
        assert_eq!(
            v["topology"]["nodes"][1]["cpus"].as_array().unwrap().len(),
            0
        );
        assert!(v["sample"]["nodes"][0]["mem"]["total"].as_u64().unwrap() > 0);
    }

    #[test]
    fn module_speed_shows_the_top_one_only_when_it_differs() {
        let (t, _) = demo(DemoProfile::Single);
        let mut m = t.memory.modules()[0].clone();
        assert_eq!(module_cells(&m, texts(Lang::En))[4], "6000 MT/s");
        m.configured_mts = Some(4800);
        assert_eq!(module_cells(&m, texts(Lang::En))[4], "4800 MT/s (max 6000)");
        m.speed_mts = None;
        m.configured_mts = None;
        assert_eq!(module_cells(&m, texts(Lang::En))[4], "");
    }

    #[test]
    fn programs_table_has_a_column_per_node() {
        let (t, _) = demo(DemoProfile::Mixed);
        let scan = ProgramScan::new(
            [(
                "a-program-with-a-name-longer-than-its-column".to_string(),
                [(0, 3 * GIB), (1, 200 << 20)].into(),
            )],
            2,
        );
        let r = programs_to_text(&t, &scan, Lang::En);
        let lines: Vec<&str> = r.lines().collect();
        assert!(lines[0].contains("Node 0") && lines[0].contains("Node 1"));
        assert!(lines[1].contains("3.0 GiB") && lines[1].contains("200 MiB"));
        assert_eq!(lines[0].chars().count(), lines[1].chars().count());
        assert!(r.contains('2'), "{r}");
    }
}
