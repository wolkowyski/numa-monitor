//! Live diagnosis: one line that says what is going on right now with the nodes and
//! the RAM. Hysteresis keeps it from flickering when a value sits on a threshold.

use serde::Serialize;

use crate::channels::ChannelLayout;
use crate::i18n::{texts, Lang};
use crate::model::{Sample, Topology};
use crate::report::fmt_gib;
use crate::verdict::Level;

/// The node with CPUs becomes "almost full" at this % of use…
pub const FULL_ENTER_PCT: f32 = 90.0;
/// …and stops being so below this one.
pub const FULL_EXIT_PCT: f32 = 85.0;
/// The memory-only node counts as "in use" above this…
pub const IN_USE_ENTER: u64 = 1 << 30;
/// …and stops counting below this.
pub const IN_USE_EXIT: u64 = 768 << 20;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LiveState {
    pub cpu_node_full: bool,
    pub mem_only_in_use: bool,
}

/// The busiest node with CPUs and the busiest memory-only one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pair {
    pub cpu_node: u32,
    pub cpu_pct: f32,
    pub mem_node: u32,
    pub mem_used: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind")]
pub enum LiveKind {
    AllFast(Pair),
    MemOnlyInUse(Pair),
    CpuNodeFull(Pair),
    Spilling(Pair),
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
    /// The channel split confirmed that the memory-only node is the single-channel part.
    pub single_channel: bool,
}

/// The line with the highest priority for this sample, and the state for the next one.
/// If data is missing there is no line and the state does not change.
pub fn live(
    topo: &Topology,
    sample: &Sample,
    layout: &ChannelLayout,
    prev: LiveState,
) -> (Option<LiveLine>, LiveState) {
    if topo.nodes.len() < 2 {
        return (one_node(layout), prev);
    }

    // A node without memory has nothing to fill: it does not take part.
    let (cpu_nodes, mem_nodes): (Vec<_>, Vec<_>) = topo
        .nodes
        .iter()
        .filter(|n| n.has_memory)
        .partition(|n| !n.cpus.is_empty());
    let mem = |id: u32| sample.node(id).map(|n| &n.mem);

    // The busiest node with CPUs; if one of them has no figure, nothing is decided.
    let cpu_pcts: Option<Vec<_>> = cpu_nodes
        .iter()
        .map(|n| Some((n.id, mem(n.id)?.used_pct()?)))
        .collect();
    let busiest = cpu_pcts
        .into_iter()
        .flatten()
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((cpu_node, cpu_pct)) = busiest else {
        return (None, prev);
    };

    if mem_nodes.is_empty() {
        let line = LiveLine {
            level: Level::Ok,
            kind: LiveKind::BusiestNode {
                node: cpu_node,
                pct: cpu_pct,
            },
            single_channel: false,
        };
        return (Some(line), prev);
    }

    let mem_used: Option<Vec<_>> = mem_nodes
        .iter()
        .map(|n| Some((n.id, mem(n.id)?.used()?)))
        .collect();
    let Some((mem_node, mem_used)) = mem_used.into_iter().flatten().max_by_key(|&(_, u)| u) else {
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
    let pair = Pair {
        cpu_node,
        cpu_pct,
        mem_node,
        mem_used,
    };
    let (level, kind) = match (state.cpu_node_full, state.mem_only_in_use) {
        (false, false) => (Level::Ok, LiveKind::AllFast(pair)),
        (false, true) => (Level::Info, LiveKind::MemOnlyInUse(pair)),
        (true, false) => (Level::Info, LiveKind::CpuNodeFull(pair)),
        (true, true) => (Level::Warn, LiveKind::Spilling(pair)),
    };
    let line = LiveLine {
        level,
        kind,
        single_channel: matches!(layout, ChannelLayout::TwoChannels(s) if s.matches_nodes),
    };
    (Some(line), state)
}

/// With a single node all there is to say comes from the modules.
fn one_node(layout: &ChannelLayout) -> Option<LiveLine> {
    let (level, kind) = match layout {
        ChannelLayout::TwoChannels(s) if s.single > 0 => (
            Level::Info,
            LiveKind::MixedNumaOff {
                small: s.dual / 2,
                large: s.dual / 2 + s.single,
                dual: s.dual,
                single: s.single,
            },
        ),
        ChannelLayout::TwoChannels(_) => (Level::Ok, LiveKind::EvenChannels),
        ChannelLayout::OneChannel { .. } => (Level::Info, LiveKind::OneChannel),
        ChannelLayout::ManyChannels | ChannelLayout::Unrecognized => return None,
    };
    Some(LiveLine {
        level,
        kind,
        single_channel: false,
    })
}

/// Headline and optional detail, in the given language.
pub fn describe_live(line: &LiveLine, lang: Lang) -> (String, Option<String>) {
    let t = texts(lang);
    let pct = |p: f32| format!("{p:.0} %");
    let about = |template: &str, p: &Pair| {
        template
            .replace("{cpu_node}", &p.cpu_node.to_string())
            .replace("{pct}", &pct(p.cpu_pct))
            .replace("{mem_node}", &p.mem_node.to_string())
            .replace("{used}", &fmt_gib(p.mem_used))
            .replace(
                "{mem_desc}",
                if line.single_channel {
                    t.live_desc_single_channel
                } else {
                    t.live_desc_memory_only
                },
            )
    };
    match &line.kind {
        // Only a confirmed split allows calling one part "the fast one".
        LiveKind::AllFast(p) if line.single_channel => (about(t.live_all_fast, p), None),
        LiveKind::AllFast(p) => (about(t.live_all_near, p), None),
        LiveKind::MemOnlyInUse(p) => (about(t.live_mem_only_in_use, p), None),
        LiveKind::CpuNodeFull(p) => (about(t.live_cpu_full, p), None),
        LiveKind::Spilling(p) => (
            about(t.live_spilling, p),
            Some(about(t.live_spilling_detail, p)),
        ),
        LiveKind::MixedNumaOff {
            small,
            large,
            dual,
            single,
        } => (
            t.live_mixed_numa_off
                .replace("{small}", &fmt_gib(*small))
                .replace("{large}", &fmt_gib(*large))
                .replace("{dual}", &fmt_gib(*dual))
                .replace("{single}", &fmt_gib(*single)),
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
    use crate::model::{MemoryInfo, MemoryUnavailable, Node, NodeMem, NodeSample, GIB};

    fn gib(v: f64) -> u64 {
        (v * GIB as f64) as u64
    }

    /// `nodes`: (id, CPUs, total GiB, GiB in use; `None` = no total).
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

    /// PC with mixed RAM: node 0 with 32 GiB and the CPUs, node 1 with 16 GiB and no CPUs.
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
            nodes_compared: true,
        })
    }

    fn run(
        t: &Topology,
        s: &Sample,
        layout: &ChannelLayout,
        prev: LiveState,
    ) -> (LiveLine, LiveState) {
        let (line, state) = live(t, s, layout, prev);
        (line.expect("expected a line"), state)
    }

    #[test]
    fn everything_fits() {
        let (t, s) = mixed(49.0, 0.4);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(matches!(
            line.kind,
            LiveKind::AllFast(Pair {
                cpu_node: 0,
                mem_node: 1,
                ..
            })
        ));
        assert_eq!(line.level, Level::Ok);
        let (title, _) = describe_live(&line, Lang::Es);
        assert!(title.contains("49 %"), "{title}");
        assert!(title.contains("0.4 GiB"), "{title}");
        let (title_en, _) = describe_live(&line, Lang::En);
        assert!(title_en.contains("0.4 GiB"), "{title_en}");
    }

    #[test]
    fn node_1_in_use_without_pressure() {
        let (t, s) = mixed(49.0, 3.2);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(matches!(line.kind, LiveKind::MemOnlyInUse(_)));
        assert_eq!(line.level, Level::Info);
        assert!(describe_live(&line, Lang::Es).0.contains("3.2 GiB"));
    }

    #[test]
    fn full_without_spilling() {
        let (t, s) = mixed(93.0, 0.4);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(matches!(line.kind, LiveKind::CpuNodeFull(_)));
        assert_eq!(line.level, Level::Info);
    }

    #[test]
    fn spilling() {
        let (t, s) = mixed(93.0, 3.2);
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(matches!(line.kind, LiveKind::Spilling(_)));
        assert_eq!(line.level, Level::Warn);
        let (title, detail) = describe_live(&line, Lang::Es);
        assert!(
            title.contains("93 %") && title.contains("3.2 GiB"),
            "{title}"
        );
        assert!(detail.is_some());
    }

    #[test]
    fn single_channel_only_when_confirmed() {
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
    fn hysteresis_does_not_flicker() {
        let layout = ChannelLayout::Unrecognized;
        let mut state = LiveState::default();
        for pct in [91.0, 89.0, 91.0, 89.0] {
            let (t, s) = mixed(pct, 3.2);
            let (line, next) = run(&t, &s, &layout, state);
            assert!(matches!(line.kind, LiveKind::Spilling(_)), "at {pct} %");
            state = next;
        }
        let (t, s) = mixed(84.0, 3.2);
        let (line, next) = run(&t, &s, &layout, state);
        assert!(matches!(line.kind, LiveKind::MemOnlyInUse(_)));
        state = next;

        for used in [1.1, 0.9, 1.1] {
            let (t, s) = mixed(49.0, used);
            let (line, next) = run(&t, &s, &layout, state);
            assert!(
                matches!(line.kind, LiveKind::MemOnlyInUse(_)),
                "with {used} GiB"
            );
            state = next;
        }
        let (t, s) = mixed(49.0, 0.7);
        let (line, _) = run(&t, &s, &layout, state);
        assert!(matches!(line.kind, LiveKind::AllFast(_)));

        // From scratch, 89 % and 0.9 GiB do not count yet.
        let (t, s) = mixed(89.0, 0.9);
        let (line, _) = run(&t, &s, &layout, LiveState::default());
        assert!(matches!(line.kind, LiveKind::AllFast(_)));
    }

    #[test]
    fn mixed_ram_with_numa_off() {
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
        assert!(title.contains("16.0 GiB + 32.0 GiB"), "{title}");
        let detail = detail.unwrap();
        assert!(detail.contains("AM5"), "{detail}");
        assert!(
            detail.contains("Mixed DIMM config extended NUMA domain"),
            "{detail}"
        );
    }

    #[test]
    fn one_node_by_channels() {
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
    fn server() {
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
    fn no_totals_no_line() {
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

    #[test]
    fn node_without_memory_does_not_hide_the_line() {
        let (mut t, s) = build(&[(0, 8, Some(32.0), 8.0), (1, 8, Some(0.0), 0.0)]);
        t.nodes[1].has_memory = false;
        let (line, _) = run(&t, &s, &ChannelLayout::Unrecognized, LiveState::default());
        assert!(
            matches!(line.kind, LiveKind::BusiestNode { node: 0, .. }),
            "{line:?}"
        );
    }

    #[test]
    fn calls_it_fast_only_when_the_split_is_confirmed() {
        let (t, s) = mixed(49.0, 0.4);
        let title = |layout| {
            let (line, _) = run(&t, &s, &layout, LiveState::default());
            describe_live(&line, Lang::En).0
        };
        assert!(!title(ChannelLayout::Unrecognized).contains("fast"));
        assert!(title(split(32 * GIB, 16 * GIB, true)).contains("fast"));
    }
}
