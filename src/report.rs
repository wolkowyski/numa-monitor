//! Reporte de la PC en texto, Markdown (para foros/issues) y JSON.

use std::fmt::Write;

use crate::i18n::{texts, Lang};
use crate::model::{Sample, Topology};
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

/// Modelo de CPU, o "Desconocido"/"Unknown" si el sistema no lo informa.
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

/// Una fila por nodo con los datos ya formateados.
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
    let _ = writeln!(o, "_{} {VERSION}_", tx.generated_by);
    o
}

pub fn to_json(t: &Topology, s: &Sample) -> String {
    let v = serde_json::json!({
        "version": VERSION,
        "topology": t,
        "sample": s,
        "verdict": evaluate(t),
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
    fn listas_compactas() {
        assert_eq!(fmt_list(&[0, 1, 2, 3, 8]), "0-3,8");
        assert_eq!(fmt_list(&[5]), "5");
        assert_eq!(fmt_list(&[]), "");
        assert_eq!(fmt_list(&[0, 2, 3]), "0,2-3");
    }

    #[test]
    fn gib() {
        assert_eq!(fmt_gib(16 * 1024 * 1024 * 1024), "16.0 GiB");
        assert_eq!(fmt_gib(1536 * 1024 * 1024), "1.5 GiB");
    }

    #[test]
    fn texto_mixed_es() {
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
    fn modelo_desconocido_en_el_idioma_del_reporte() {
        let (mut t, s) = demo(DemoProfile::Single);
        t.cpu_model = String::new();
        assert!(to_text(&t, &s, Lang::Es).contains("Procesador: Desconocido"));
        assert!(to_text(&t, &s, Lang::En).contains("Processor: Unknown"));
        assert!(to_markdown(&t, &s, Lang::En).contains("Unknown"));
    }

    #[test]
    fn texto_en_ingles() {
        let (t, s) = demo(DemoProfile::Mixed);
        let r = to_text(&t, &s, Lang::En);
        assert!(
            r.contains("memory-only") || r.contains("memory only"),
            "{r}"
        );
        assert!(r.contains("Node 1"), "{r}");
    }

    #[test]
    fn markdown_tiene_tabla_y_distancias() {
        let (t, s) = demo(DemoProfile::Server);
        let r = to_markdown(&t, &s, Lang::Es);
        assert!(r.contains("| Nodo |"), "{r}");
        assert!(r.contains("|---"), "{r}");
        assert!(r.contains("Distancias"), "{r}");
        assert_eq!(r.matches("\n| 3 |").count(), 1, "{r}");
    }

    #[test]
    fn json_valido_con_veredicto() {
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
