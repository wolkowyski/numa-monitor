//! Diagnóstico en vivo: una línea que explica qué está pasando ahora con los nodos
//! y la RAM. Usa histéresis para no parpadear cuando un valor ronda un umbral.

use serde::Serialize;

use crate::channels::ChannelLayout;
use crate::i18n::{texts, Lang};
use crate::model::{Sample, Topology};
use crate::verdict::Level;

/// El nodo con CPUs entra en "casi lleno" a este % de uso…
pub const FULL_ENTER_PCT: f32 = 90.0;
/// …y sale cuando baja de este.
pub const FULL_EXIT_PCT: f32 = 85.0;
/// El nodo de solo memoria cuenta como "en uso" por encima de esto…
pub const IN_USE_ENTER: u64 = 1 << 30;
/// …y deja de contar debajo de esto.
pub const IN_USE_EXIT: u64 = 768 << 20;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LiveState {
    pub cpu_node_full: bool,
    pub mem_only_in_use: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind")]
pub enum LiveKind {
    AllFast {
        cpu_node: u32,
        cpu_pct: f32,
        mem_node: u32,
        mem_used: u64,
    },
    MemOnlyInUse {
        cpu_node: u32,
        cpu_pct: f32,
        mem_node: u32,
        mem_used: u64,
    },
    CpuNodeFull {
        cpu_node: u32,
        cpu_pct: f32,
        mem_node: u32,
    },
    Spilling {
        cpu_node: u32,
        cpu_pct: f32,
        mem_node: u32,
        mem_used: u64,
    },
    MixedNumaOff {
        small: u64,
        large: u64,
        dual: u64,
        single: u64,
    },
    EvenChannels,
    OneChannel,
    BusiestNode {
        node: u32,
        pct: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LiveLine {
    pub level: Level,
    pub kind: LiveKind,
    /// El reparto de canales confirmó que el nodo de solo memoria es la parte de un solo canal.
    pub single_channel: bool,
}

/// La línea de mayor prioridad para la muestra actual y el estado para la próxima.
/// Si faltan datos para decidir, no hay línea y el estado no cambia.
pub fn live(
    topo: &Topology,
    sample: &Sample,
    layout: &ChannelLayout,
    prev: LiveState,
) -> (Option<LiveLine>, LiveState) {
    let line = |level, kind| LiveLine {
        level,
        kind,
        single_channel: false,
    };
    if topo.nodes.len() < 2 {
        let found = match layout {
            ChannelLayout::TwoChannels(s) if s.single > 0 => {
                let sizes = s.per_channel.iter().map(|(_, b)| *b);
                let kind = LiveKind::MixedNumaOff {
                    small: sizes.clone().min().unwrap_or(0),
                    large: sizes.max().unwrap_or(0),
                    dual: s.dual,
                    single: s.single,
                };
                Some(line(Level::Info, kind))
            }
            ChannelLayout::TwoChannels(_) => Some(line(Level::Ok, LiveKind::EvenChannels)),
            ChannelLayout::OneChannel { .. } => Some(line(Level::Info, LiveKind::OneChannel)),
            _ => None,
        };
        return (found, prev);
    }

    let mem = |id: u32| sample.node(id).map(|n| &n.mem);
    let (cpu_nodes, mem_nodes): (Vec<_>, Vec<_>) =
        topo.nodes.iter().partition(|n| !n.cpus.is_empty());
    let mem_nodes: Vec<_> = mem_nodes.into_iter().filter(|n| n.has_memory).collect();

    // El nodo con CPUs más cargado; si a alguno le falta el dato, no se decide.
    let Some(cpu_pcts) = cpu_nodes
        .iter()
        .map(|n| mem(n.id).and_then(|m| m.used_pct()).map(|p| (n.id, p)))
        .collect::<Option<Vec<_>>>()
    else {
        return (None, prev);
    };
    let Some((cpu_node, cpu_pct)) = cpu_pcts.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return (None, prev);
    };

    if mem_nodes.is_empty() {
        let kind = LiveKind::BusiestNode {
            node: cpu_node,
            pct: cpu_pct,
        };
        return (Some(line(Level::Ok, kind)), prev);
    }

    let Some(mem_used) = mem_nodes
        .iter()
        .map(|n| mem(n.id).and_then(|m| m.used()).map(|u| (n.id, u)))
        .collect::<Option<Vec<_>>>()
    else {
        return (None, prev);
    };
    let Some((mem_node, mem_used)) = mem_used.into_iter().max_by_key(|&(_, u)| u) else {
        return (None, prev);
    };

    let state = LiveState {
        cpu_node_full: if prev.cpu_node_full {
            cpu_pct >= FULL_EXIT_PCT
        } else {
            cpu_pct >= FULL_ENTER_PCT
        },
        mem_only_in_use: if prev.mem_only_in_use {
            mem_used >= IN_USE_EXIT
        } else {
            mem_used > IN_USE_ENTER
        },
    };
    let (level, kind) = match (state.cpu_node_full, state.mem_only_in_use) {
        (false, false) => (
            Level::Ok,
            LiveKind::AllFast {
                cpu_node,
                cpu_pct,
                mem_node,
                mem_used,
            },
        ),
        (false, true) => (
            Level::Info,
            LiveKind::MemOnlyInUse {
                cpu_node,
                cpu_pct,
                mem_node,
                mem_used,
            },
        ),
        (true, false) => (
            Level::Info,
            LiveKind::CpuNodeFull {
                cpu_node,
                cpu_pct,
                mem_node,
            },
        ),
        (true, true) => (
            Level::Warn,
            LiveKind::Spilling {
                cpu_node,
                cpu_pct,
                mem_node,
                mem_used,
            },
        ),
    };
    let single_channel = matches!(layout, ChannelLayout::TwoChannels(s) if s.matches_nodes);
    (
        Some(LiveLine {
            level,
            kind,
            single_channel,
        }),
        state,
    )
}

/// GB con un decimal (coma en español), sin ",0" en los valores redondos.
fn fmt_gb(bytes: u64, lang: Lang) -> String {
    let v = format!("{:.1}", bytes as f64 / (1024.0 * 1024.0 * 1024.0));
    let v = v.strip_suffix(".0").unwrap_or(&v).to_string();
    let v = match lang {
        Lang::Es => v.replace('.', ","),
        Lang::En => v,
    };
    format!("{v} GB")
}

/// Titular y detalle opcional, en el idioma pedido.
pub fn describe_live(line: &LiveLine, lang: Lang) -> (String, Option<String>) {
    let t = texts(lang);
    let pct = |p: f32| format!("{p:.0} %");
    let mem_desc = if line.single_channel {
        t.live_desc_single_channel
    } else {
        t.live_desc_memory_only
    };
    let fill = |template: &str, cpu_node: u32, p: f32, mem_node: u32, used: u64| {
        template
            .replace("{cpu_node}", &cpu_node.to_string())
            .replace("{pct}", &pct(p))
            .replace("{mem_node}", &mem_node.to_string())
            .replace("{used}", &fmt_gb(used, lang))
            .replace("{mem_desc}", mem_desc)
    };
    match &line.kind {
        LiveKind::AllFast {
            cpu_node,
            cpu_pct,
            mem_node,
            mem_used,
        } => (
            fill(t.live_all_fast, *cpu_node, *cpu_pct, *mem_node, *mem_used),
            None,
        ),
        LiveKind::MemOnlyInUse {
            cpu_node,
            cpu_pct,
            mem_node,
            mem_used,
        } => (
            fill(
                t.live_mem_only_in_use,
                *cpu_node,
                *cpu_pct,
                *mem_node,
                *mem_used,
            ),
            None,
        ),
        LiveKind::CpuNodeFull {
            cpu_node,
            cpu_pct,
            mem_node,
        } => (
            fill(t.live_cpu_full, *cpu_node, *cpu_pct, *mem_node, 0),
            None,
        ),
        LiveKind::Spilling {
            cpu_node,
            cpu_pct,
            mem_node,
            mem_used,
        } => (
            fill(t.live_spilling, *cpu_node, *cpu_pct, *mem_node, *mem_used),
            Some(fill(
                t.live_spilling_detail,
                *cpu_node,
                *cpu_pct,
                *mem_node,
                *mem_used,
            )),
        ),
        LiveKind::MixedNumaOff {
            small,
            large,
            dual,
            single,
        } => (
            t.live_mixed_numa_off
                .replace("{small}", &fmt_gb(*small, lang))
                .replace("{large}", &fmt_gb(*large, lang))
                .replace("{dual}", &fmt_gb(*dual, lang))
                .replace("{single}", &fmt_gb(*single, lang)),
            Some(t.live_mixed_numa_off_detail.to_string()),
        ),
        LiveKind::EvenChannels => (t.live_even.to_string(), None),
        LiveKind::OneChannel => (t.live_one_channel.to_string(), None),
        LiveKind::BusiestNode { node, pct: p } => (
            t.live_busiest
                .replace("{node}", &node.to_string())
                .replace("{pct}", &pct(*p)),
            None,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channels::ChannelSplit;
    use crate::model::{MemoryInfo, MemoryUnavailable, Node, NodeMem, NodeSample};

    const GIB: u64 = 1024 * 1024 * 1024;

    fn gib(v: f64) -> u64 {
        (v * GIB as f64) as u64
    }

    /// `nodes`: (id, CPUs, total GiB, en uso GiB; `None` = sin total).
    fn build(nodes: &[(u32, u32, Option<f64>, f64)]) -> (Topology, Sample) {
        let mut next = 0;
        let mut tn = Vec::new();
        let mut sn = Vec::new();
        for &(id, ncpu, total, used) in nodes {
            tn.push(Node {
                id,
                cpus: (next..next + ncpu).collect(),
                has_memory: true,
            });
            next += ncpu;
            sn.push(NodeSample {
                node: id,
                mem: NodeMem {
                    total: total.map(gib),
                    available: total.map(|t| gib(t - used)).unwrap_or(gib(1.0)),
                    cached: None,
                    free: None,
                    modified: None,
                },
                numastat: None,
            });
        }
        let t = Topology {
            os: "x".into(),
            cpu_model: "y".into(),
            logical_cpus: next,
            nodes: tn,
            distances: None,
            memory: MemoryInfo::Unavailable {
                reason: MemoryUnavailable::NotSupported,
            },
        };
        let s = Sample {
            at: chrono::Local::now(),
            nodes: sn,
            cpus: vec![],
        };
        (t, s)
    }

    /// PC con RAM mezclada: nodo 0 de 32 GiB con CPUs, nodo 1 de 16 GiB de solo memoria.
    fn mixed(node0_pct: f64, node1_used_gib: f64) -> (Topology, Sample) {
        build(&[
            (0, 12, Some(32.0), 32.0 * node0_pct / 100.0),
            (1, 0, Some(16.0), node1_used_gib),
        ])
    }

    fn split(dual: u64, single: u64, matches_nodes: bool) -> ChannelLayout {
        let small = dual / 2;
        ChannelLayout::TwoChannels(ChannelSplit {
            per_channel: vec![
                ("P0 CHANNEL A".into(), small),
                ("P0 CHANNEL B".into(), small + single),
            ],
            dual,
            single,
            matches_nodes,
        })
    }

    fn run(
        t: &Topology,
        s: &Sample,
        layout: &ChannelLayout,
        prev: LiveState,
    ) -> (LiveLine, LiveState) {
        let (line, state) = live(t, s, layout, prev);
        (line.expect("se esperaba una línea"), state)
    }

    #[test]
    fn todo_rapido() {
        let (t, s) = mixed(49.0, 0.4);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(matches!(
            line.kind,
            LiveKind::AllFast {
                cpu_node: 0,
                mem_node: 1,
                ..
            }
        ));
        assert_eq!(line.level, Level::Ok);
        let (title, _) = describe_live(&line, Lang::Es);
        assert!(title.contains("49 %"), "{title}");
        assert!(title.contains("0,4 GB"), "{title}");
        let (title_en, _) = describe_live(&line, Lang::En);
        assert!(title_en.contains("0.4 GB"), "{title_en}");
    }

    #[test]
    fn nodo1_en_uso_sin_lleno() {
        let (t, s) = mixed(49.0, 3.2);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(matches!(line.kind, LiveKind::MemOnlyInUse { .. }));
        assert_eq!(line.level, Level::Info);
        assert!(describe_live(&line, Lang::Es).0.contains("3,2 GB"));
    }

    #[test]
    fn lleno_sin_derrame() {
        let (t, s) = mixed(93.0, 0.4);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(matches!(line.kind, LiveKind::CpuNodeFull { .. }));
        assert_eq!(line.level, Level::Info);
    }

    #[test]
    fn derrame() {
        let (t, s) = mixed(93.0, 3.2);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(matches!(line.kind, LiveKind::Spilling { .. }));
        assert_eq!(line.level, Level::Warn);
        let (title, detail) = describe_live(&line, Lang::Es);
        assert!(
            title.contains("93 %") && title.contains("3,2 GB"),
            "{title}"
        );
        assert!(detail.is_some());
    }

    #[test]
    fn un_solo_canal_solo_si_esta_confirmado() {
        let (t, s) = mixed(93.0, 3.2);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(!line.single_channel);
        assert!(!describe_live(&line, Lang::Es).0.contains("un solo canal"));
        let confirmed = split(32 * GIB, 16 * GIB, true);
        let (line, _) = run(&t, &s, &confirmed, LiveState::default());
        assert!(line.single_channel);
        assert!(describe_live(&line, Lang::Es).0.contains("un solo canal"));
    }

    #[test]
    fn histeresis_no_parpadea() {
        let layout = ChannelLayout::Unrecognized;
        let mut state = LiveState::default();
        for pct in [91.0, 89.0, 91.0, 89.0] {
            let (t, s) = mixed(pct, 3.2);
            let (line, next) = run(&t, &s, &layout, state);
            assert!(matches!(line.kind, LiveKind::Spilling { .. }), "a {pct} %");
            state = next;
        }
        let (t, s) = mixed(84.0, 3.2);
        let (line, next) = run(&t, &s, &layout, state);
        assert!(matches!(line.kind, LiveKind::MemOnlyInUse { .. }));
        state = next;

        for used in [1.1, 0.9, 1.1] {
            let (t, s) = mixed(49.0, used);
            let (line, next) = run(&t, &s, &layout, state);
            assert!(
                matches!(line.kind, LiveKind::MemOnlyInUse { .. }),
                "con {used} GiB"
            );
            state = next;
        }
        let (t, s) = mixed(49.0, 0.7);
        let (line, _) = run(&t, &s, &layout, state);
        assert!(matches!(line.kind, LiveKind::AllFast { .. }));

        // Desde cero, 89 % y 0,9 GiB todavía no cuentan.
        let (t, s) = mixed(89.0, 0.9);
        let (line, _) = run(&t, &s, &layout, LiveState::default());
        assert!(matches!(line.kind, LiveKind::AllFast { .. }));
    }

    #[test]
    fn numa_apagado_mezclada() {
        let (t, s) = build(&[(0, 12, Some(47.6), 20.0)]);
        let (line, _) = run(
            &t,
            &s,
            &split(32 * GIB, 16 * GIB, false),
            LiveState::default(),
        );
        assert_eq!(
            line.kind,
            LiveKind::MixedNumaOff {
                small: 16 * GIB,
                large: 32 * GIB,
                dual: 32 * GIB,
                single: 16 * GIB
            }
        );
        assert_eq!(line.level, Level::Info);
        let (title, detail) = describe_live(&line, Lang::Es);
        assert!(title.contains("16 GB + 32 GB"), "{title}");
        let detail = detail.unwrap();
        assert!(detail.contains("AM5"), "{detail}");
        assert!(
            detail.contains("Mixed DIMM config extended NUMA domain"),
            "{detail}"
        );
    }

    #[test]
    fn un_nodo_segun_canales() {
        let (t, s) = build(&[(0, 12, Some(32.0), 10.0)]);
        let even = run(&t, &s, &split(32 * GIB, 0, false), LiveState::default()).0;
        assert_eq!((even.kind, even.level), (LiveKind::EvenChannels, Level::Ok));
        let one = run(
            &t,
            &s,
            &ChannelLayout::OneChannel { total: 32 * GIB },
            LiveState::default(),
        )
        .0;
        assert_eq!((one.kind, one.level), (LiveKind::OneChannel, Level::Info));
        assert_eq!(
            live(&t, &s, &ChannelLayout::Unrecognized, LiveState::default()).0,
            None
        );
        assert_eq!(
            live(&t, &s, &ChannelLayout::ManyChannels, LiveState::default()).0,
            None
        );
    }

    #[test]
    fn servidor() {
        let (t, s) = build(&[
            (0, 16, Some(64.0), 20.0),
            (1, 16, Some(64.0), 30.0),
            (2, 16, Some(64.0), 49.92),
            (3, 16, Some(64.0), 10.0),
        ]);
        let (line, _) = run(&t, &s, &ChannelLayout::ManyChannels, LiveState::default());
        assert!(
            matches!(line.kind, LiveKind::BusiestNode { node: 2, .. }),
            "{line:?}"
        );
        assert!(describe_live(&line, Lang::Es).0.contains("78 %"));
    }

    #[test]
    fn sin_totales_sin_linea() {
        let (t, s) = build(&[(0, 12, None, 0.0), (1, 0, None, 0.0)]);
        let prev = LiveState {
            cpu_node_full: true,
            mem_only_in_use: false,
        };
        assert_eq!(
            live(&t, &s, &ChannelLayout::Unrecognized, prev),
            (None, prev)
        );
    }
}
