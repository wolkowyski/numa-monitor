//! El veredicto: ¿NUMA está activo y qué tipo de configuración es?

use serde::Serialize;

use crate::i18n::{texts, Lang};
use crate::model::Topology;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Level {
    Ok,
    Info,
    Warn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind")]
pub enum Verdict {
    /// Hay nodos con memoria y sin CPUs (RAM mezclada con la opción de BIOS, por ejemplo).
    MemoryOnly {
        nodes: Vec<u32>,
        total: usize,
    },
    /// Varios nodos, todos con CPUs.
    MultiNode {
        total: usize,
    },
    SingleNode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind")]
pub enum Warning {
    CpusWithoutMemory { nodes: Vec<u32> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerdictReport {
    pub verdict: Verdict,
    pub warnings: Vec<Warning>,
}

pub fn evaluate(t: &Topology) -> VerdictReport {
    let total = t.nodes.len();
    let memory_only: Vec<u32> = t
        .nodes
        .iter()
        .filter(|n| n.cpus.is_empty() && n.has_memory)
        .map(|n| n.id)
        .collect();
    let cpus_no_mem: Vec<u32> = t
        .nodes
        .iter()
        .filter(|n| !n.cpus.is_empty() && !n.has_memory)
        .map(|n| n.id)
        .collect();
    let verdict = if total < 2 {
        Verdict::SingleNode
    } else if !memory_only.is_empty() {
        Verdict::MemoryOnly {
            nodes: memory_only,
            total,
        }
    } else {
        Verdict::MultiNode { total }
    };
    let mut warnings = Vec::new();
    if !cpus_no_mem.is_empty() {
        warnings.push(Warning::CpusWithoutMemory { nodes: cpus_no_mem });
    }
    VerdictReport { verdict, warnings }
}

fn join(ids: &[u32]) -> String {
    ids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn fill(template: &str, n: usize, nodes: &[u32]) -> String {
    template
        .replace("{n}", &n.to_string())
        .replace("{nodes}", &join(nodes))
}

/// Titular y detalle de cada hallazgo, primero el veredicto y después las advertencias.
pub fn describe(r: &VerdictReport, lang: Lang) -> Vec<(Level, String, String)> {
    let t = texts(lang);
    let mut out = Vec::new();
    out.push(match &r.verdict {
        Verdict::MemoryOnly { nodes, total } => {
            let title = if nodes.len() == 1 {
                t.verdict_memory_only_one
            } else {
                t.verdict_memory_only_many
            };
            (
                Level::Ok,
                fill(title, *total, nodes),
                fill(t.verdict_memory_only_detail, *total, nodes),
            )
        }
        Verdict::MultiNode { total } => (
            Level::Ok,
            fill(t.verdict_multi, *total, &[]),
            fill(t.verdict_multi_detail, *total, &[]),
        ),
        Verdict::SingleNode => (
            Level::Info,
            t.verdict_single.to_string(),
            t.verdict_single_detail.to_string(),
        ),
    });
    for w in &r.warnings {
        match w {
            Warning::CpusWithoutMemory { nodes } => out.push((
                Level::Warn,
                fill(t.warn_cpus_no_memory, 0, nodes),
                t.warn_cpus_no_memory_detail.to_string(),
            )),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Node;

    fn topo(nodes: &[(u32, usize, bool)]) -> Topology {
        let mut next = 0;
        let nodes = nodes
            .iter()
            .map(|&(id, ncpu, has_memory)| {
                let cpus = (next..next + ncpu as u32).collect();
                next += ncpu as u32;
                Node {
                    id,
                    cpus,
                    has_memory,
                }
            })
            .collect();
        Topology {
            os: "x".into(),
            cpu_model: "y".into(),
            logical_cpus: next,
            nodes,
            distances: None,
            memory: crate::model::MemoryInfo::Unavailable {
                reason: crate::model::MemoryUnavailable::NotSupported,
            },
        }
    }

    #[test]
    fn mixed_es_solo_memoria() {
        let r = evaluate(&topo(&[(0, 12, true), (1, 0, true)]));
        assert_eq!(
            r.verdict,
            Verdict::MemoryOnly {
                nodes: vec![1],
                total: 2
            }
        );
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn server_es_multinodo() {
        let r = evaluate(&topo(&[
            (0, 8, true),
            (1, 8, true),
            (2, 8, true),
            (3, 8, true),
        ]));
        assert_eq!(r.verdict, Verdict::MultiNode { total: 4 });
    }

    #[test]
    fn un_nodo() {
        assert_eq!(
            evaluate(&topo(&[(0, 8, true)])).verdict,
            Verdict::SingleNode
        );
    }

    #[test]
    fn nodo_con_cpus_sin_memoria_advierte() {
        let r = evaluate(&topo(&[(0, 8, true), (1, 8, false)]));
        assert_eq!(r.verdict, Verdict::MultiNode { total: 2 });
        assert_eq!(
            r.warnings,
            vec![Warning::CpusWithoutMemory { nodes: vec![1] }]
        );
    }

    #[test]
    fn describe_sin_placeholders_en_ambos_idiomas() {
        let casos = [
            evaluate(&topo(&[(0, 12, true), (1, 0, true)])),
            evaluate(&topo(&[(0, 4, true), (1, 0, true), (2, 0, true)])),
            evaluate(&topo(&[(0, 8, true), (1, 8, false)])),
            evaluate(&topo(&[(0, 8, true)])),
        ];
        for lang in [Lang::Es, Lang::En] {
            for r in &casos {
                let d = describe(r, lang);
                assert_eq!(d.len(), 1 + r.warnings.len());
                for (_, title, detail) in &d {
                    assert!(!title.is_empty() && !detail.is_empty());
                    assert!(
                        !title.contains('{') && !detail.contains('{'),
                        "{title} / {detail}"
                    );
                }
            }
        }
    }

    #[test]
    fn describe_textos_exactos_es() {
        let d = describe(&evaluate(&topo(&[(0, 12, true), (1, 0, true)])), Lang::Es);
        assert_eq!(d[0].0, Level::Ok);
        assert_eq!(d[0].1, "NUMA activo: el nodo 1 es de solo memoria");
        let d = describe(
            &evaluate(&topo(&[(0, 4, true), (1, 0, true), (2, 0, true)])),
            Lang::Es,
        );
        assert_eq!(d[0].1, "NUMA activo: los nodos 1, 2 son de solo memoria");
        let d = describe(&evaluate(&topo(&[(0, 8, true), (1, 8, true)])), Lang::Es);
        assert_eq!(d[0].1, "NUMA activo: 2 nodos con CPU y memoria");
        let d = describe(&evaluate(&topo(&[(0, 8, true)])), Lang::Es);
        assert_eq!(d[0].0, Level::Info);
        assert_eq!(d[0].1, "El sistema ve un solo nodo");
        assert!(d[0].2.contains("Mixed DIMM config extended NUMA domain"));
        let d = describe(&evaluate(&topo(&[(0, 8, true), (1, 8, false)])), Lang::Es);
        assert_eq!(d[1].0, Level::Warn);
    }

    #[test]
    fn json_lleva_kind() {
        let r = evaluate(&topo(&[(0, 12, true), (1, 0, true)]));
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["verdict"]["kind"], "MemoryOnly");
        assert_eq!(v["verdict"]["nodes"][0], 1);
    }
}
