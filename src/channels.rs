//! How much RAM runs in dual channel and how much in single channel, from the modules.
//!
//! Only the AMD channel format is understood (`"P0 CHANNEL A"`), because it was
//! confirmed with a real table. Any other gives no split: guessing the channel
//! could end up as wrong advice.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::{MemoryInfo, Sample, Topology};

/// Margin to accept that the split matches the nodes.
pub const SPLIT_TOLERANCE: f64 = 0.05;

/// `"P0 CHANNEL A"` (any spacing or case) → `Some("P0 CHANNEL A")`.
pub fn channel_of(bank_locator: &str) -> Option<String> {
    let words: Vec<String> = bank_locator
        .split_whitespace()
        .map(str::to_ascii_uppercase)
        .collect();
    let [socket, channel, letter] = words.as_slice() else {
        return None;
    };
    let socket_ok = socket
        .strip_prefix('P')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let letter_ok = letter.len() == 1 && letter.bytes().all(|b| b.is_ascii_uppercase());
    (socket_ok && channel == "CHANNEL" && letter_ok).then(|| format!("{socket} CHANNEL {letter}"))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChannelSplit {
    /// Capacity of each channel, sorted by channel name.
    pub per_channel: Vec<(String, u64)>,
    /// Bytes in dual channel (twice the smaller channel).
    pub dual: u64,
    /// Bytes left over in the larger channel, in single channel.
    pub single: u64,
    /// The split matches a memory-only node and the rest of the nodes.
    pub matches_nodes: bool,
    /// There was a sample with the total of every node to compare against.
    pub nodes_compared: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind")]
pub enum ChannelLayout {
    /// No modules, unknown sizes or channels that are not recognized.
    Unrecognized,
    OneChannel {
        total: u64,
    },
    TwoChannels(ChannelSplit),
    ManyChannels,
}

pub fn layout(memory: &MemoryInfo, topo: &Topology, sample: Option<&Sample>) -> ChannelLayout {
    let installed = memory.installed();
    if installed.is_empty() {
        return ChannelLayout::Unrecognized;
    }
    let mut per_channel: BTreeMap<String, u64> = BTreeMap::new();
    for m in installed {
        let (Some(size), Some(channel)) = (m.size, channel_of(&m.bank_locator)) else {
            return ChannelLayout::Unrecognized;
        };
        *per_channel.entry(channel).or_default() += size;
    }
    let per_channel: Vec<(String, u64)> = per_channel.into_iter().collect();
    match per_channel.as_slice() {
        [(_, total)] => ChannelLayout::OneChannel { total: *total },
        // Two channels on different sockets are not dual channel.
        [(ca, _), (cb, _)] if socket(ca) != socket(cb) => ChannelLayout::ManyChannels,
        [(_, a), (_, b)] => {
            let (small, large) = ((*a).min(*b), (*a).max(*b));
            let (dual, single) = (2 * small, large - small);
            let compared = compare_nodes(topo, sample, dual, single);
            ChannelLayout::TwoChannels(ChannelSplit {
                matches_nodes: single > 0 && compared == Some(true),
                nodes_compared: compared.is_some(),
                per_channel,
                dual,
                single,
            })
        }
        _ => ChannelLayout::ManyChannels,
    }
}

/// `"P0 CHANNEL A"` → `"P0"`.
fn socket(channel: &str) -> &str {
    channel.split_whitespace().next().unwrap_or("")
}

/// Is there a memory-only node the size of the single part, with the rest adding up to the dual one?
/// `None` if it cannot be compared: the sample or the total of some node is missing.
fn compare_nodes(topo: &Topology, sample: Option<&Sample>, dual: u64, single: u64) -> Option<bool> {
    let sample = sample?;
    let near = |value: u64, expected: u64| {
        (value as f64 - expected as f64).abs() <= expected as f64 * SPLIT_TOLERANCE
    };
    let total_of = |id: u32| sample.node(id).and_then(|n| n.mem.total);
    let totals = topo
        .nodes
        .iter()
        .map(|n| total_of(n.id).map(|t| (n, t)))
        .collect::<Option<Vec<_>>>()?;
    Some(totals.iter().any(|&(node, total)| {
        node.cpus.is_empty()
            && node.has_memory
            && near(total, single)
            && near(
                totals
                    .iter()
                    .filter(|(other, _)| other.id != node.id)
                    .map(|(_, t)| t)
                    .sum(),
                dual,
            )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MemoryModule, MemorySource, MemoryUnavailable, Node, NodeMem, NodeSample};

    const GIB: u64 = 1024 * 1024 * 1024;

    fn gib(v: f64) -> u64 {
        (v * GIB as f64) as u64
    }

    fn module(bank: &str, size: Option<u64>) -> MemoryModule {
        MemoryModule {
            device_locator: "DIMM 1".into(),
            bank_locator: bank.into(),
            size,
            size_unknown: false,
            mem_type: Some("DDR5".into()),
            speed_mts: None,
            configured_mts: None,
            manufacturer: None,
            part_number: None,
        }
    }

    fn known(modules: Vec<MemoryModule>) -> MemoryInfo {
        MemoryInfo::Known {
            modules,
            source: MemorySource::Smbios,
        }
    }

    /// `nodes`: (id, number of CPUs).
    fn topo(nodes: &[(u32, u32)]) -> Topology {
        let mut next = 0;
        let nodes = nodes
            .iter()
            .map(|&(id, n)| {
                let cpus = (next..next + n).collect();
                next += n;
                Node {
                    id,
                    cpus,
                    has_memory: true,
                }
            })
            .collect();
        Topology {
            os: "x".into(),
            cpu_model: "y".into(),
            logical_cpus: next,
            nodes,
            distances: None,
            memory: MemoryInfo::Unavailable {
                reason: MemoryUnavailable::NotSupported,
            },
        }
    }

    fn sample(totals: &[(u32, Option<u64>)]) -> Sample {
        Sample {
            at: chrono::Local::now(),
            nodes: totals
                .iter()
                .map(|&(node, total)| NodeSample {
                    node,
                    mem: NodeMem {
                        total,
                        available: 0,
                        cached: None,
                        free: None,
                        modified: None,
                    },
                    numastat: None,
                })
                .collect(),
            cpus: vec![],
        }
    }

    /// The modules of the reference PC: 16 GB on channel A and 32 GB on B.
    fn mixed_modules() -> MemoryInfo {
        known(vec![
            module("P0 CHANNEL A", None),
            module("P0 CHANNEL A", Some(16 * GIB)),
            module("P0 CHANNEL B", None),
            module("P0 CHANNEL B", Some(32 * GIB)),
        ])
    }

    fn two(l: ChannelLayout) -> ChannelSplit {
        match l {
            ChannelLayout::TwoChannels(s) => s,
            other => panic!("se esperaban dos canales: {other:?}"),
        }
    }

    #[test]
    fn amd_channel() {
        assert_eq!(
            channel_of(" p0 channel a ").as_deref(),
            Some("P0 CHANNEL A")
        );
        assert_eq!(
            channel_of("P1  CHANNEL   B").as_deref(),
            Some("P1 CHANNEL B")
        );
        assert_eq!(channel_of("Controller0-ChannelA-DIMM1"), None);
        assert_eq!(channel_of("BANK 0"), None);
        assert_eq!(channel_of("ChannelA"), None);
        assert_eq!(channel_of("P0 CHANNEL AB"), None);
        assert_eq!(channel_of(""), None);
    }

    #[test]
    fn mixed_ram_matches_the_nodes() {
        let t = topo(&[(0, 12), (1, 0)]);
        let s = sample(&[(0, Some(gib(31.6))), (1, Some(gib(16.0)))]);
        assert_eq!(
            layout(&mixed_modules(), &t, Some(&s)),
            ChannelLayout::TwoChannels(ChannelSplit {
                per_channel: vec![
                    ("P0 CHANNEL A".into(), 16 * GIB),
                    ("P0 CHANNEL B".into(), 32 * GIB)
                ],
                dual: 32 * GIB,
                single: 16 * GIB,
                matches_nodes: true,
                nodes_compared: true,
            })
        );
    }

    #[test]
    fn numa_disabled() {
        let t = topo(&[(0, 12)]);
        let s = sample(&[(0, Some(gib(47.6)))]);
        let split = two(layout(&mixed_modules(), &t, Some(&s)));
        assert_eq!((split.single, split.matches_nodes), (16 * GIB, false));
    }

    #[test]
    fn balanced_ram() {
        let m = known(vec![
            module("P0 CHANNEL A", Some(16 * GIB)),
            module("P0 CHANNEL B", Some(16 * GIB)),
        ]);
        let split = two(layout(&m, &topo(&[(0, 12)]), None));
        assert_eq!(
            (split.dual, split.single, split.matches_nodes),
            (32 * GIB, 0, false)
        );
    }

    #[test]
    fn one_channel() {
        let m = known(vec![
            module("P0 CHANNEL A", Some(16 * GIB)),
            module("P0 CHANNEL A", Some(16 * GIB)),
        ]);
        assert_eq!(
            layout(&m, &topo(&[(0, 12)]), None),
            ChannelLayout::OneChannel { total: 32 * GIB }
        );
    }

    #[test]
    fn many_channels() {
        let m = known(
            "ABCD"
                .chars()
                .map(|c| module(&format!("P0 CHANNEL {c}"), Some(32 * GIB)))
                .collect(),
        );
        assert_eq!(
            layout(&m, &topo(&[(0, 16), (1, 16)]), None),
            ChannelLayout::ManyChannels
        );
    }

    #[test]
    fn intel_format_is_not_recognized() {
        let m = known(vec![
            module("P0 CHANNEL A", Some(16 * GIB)),
            module("Controller1-ChannelA-DIMM1", Some(16 * GIB)),
        ]);
        assert_eq!(
            layout(&m, &topo(&[(0, 12)]), None),
            ChannelLayout::Unrecognized
        );
    }

    #[test]
    fn unknown_size_gives_no_split() {
        let mut unknown = module("P0 CHANNEL B", None);
        unknown.size_unknown = true;
        let m = known(vec![module("P0 CHANNEL A", Some(16 * GIB)), unknown]);
        assert_eq!(
            layout(&m, &topo(&[(0, 12)]), None),
            ChannelLayout::Unrecognized
        );
    }

    #[test]
    fn no_modules_or_not_available() {
        let none = MemoryInfo::Unavailable {
            reason: MemoryUnavailable::NeedsRoot,
        };
        assert_eq!(
            layout(&none, &topo(&[(0, 12)]), None),
            ChannelLayout::Unrecognized
        );
        let empty = known(vec![module("P0 CHANNEL A", None)]);
        assert_eq!(
            layout(&empty, &topo(&[(0, 12)]), None),
            ChannelLayout::Unrecognized
        );
    }

    #[test]
    fn no_totals_no_claim() {
        let t = topo(&[(0, 12), (1, 0)]);
        let s = sample(&[(0, None), (1, None)]);
        assert!(!two(layout(&mixed_modules(), &t, Some(&s))).matches_nodes);
        assert!(!two(layout(&mixed_modules(), &t, None)).matches_nodes);
    }

    #[test]
    fn no_totals_means_not_compared() {
        let t = topo(&[(0, 12), (1, 0)]);
        let s = sample(&[(0, None), (1, None)]);
        let split = two(layout(&mixed_modules(), &t, Some(&s)));
        assert!(!split.nodes_compared);
        assert!(!two(layout(&mixed_modules(), &t, None)).nodes_compared);
        let s = sample(&[(0, Some(gib(31.6))), (1, Some(gib(8.0)))]);
        assert!(two(layout(&mixed_modules(), &t, Some(&s))).nodes_compared);
    }

    #[test]
    fn two_sockets_are_not_dual_channel() {
        let m = known(vec![
            module("P0 CHANNEL A", Some(32 * GIB)),
            module("P1 CHANNEL A", Some(32 * GIB)),
        ]);
        assert_eq!(
            layout(&m, &topo(&[(0, 16)]), None),
            ChannelLayout::ManyChannels
        );
    }

    #[test]
    fn nodes_do_not_match() {
        let t = topo(&[(0, 12), (1, 0)]);
        let s = sample(&[(0, Some(gib(31.6))), (1, Some(gib(8.0)))]);
        assert!(!two(layout(&mixed_modules(), &t, Some(&s))).matches_nodes);
        // The memory-only node matches but the rest does not.
        let s = sample(&[(0, Some(gib(20.0))), (1, Some(gib(16.0)))]);
        assert!(!two(layout(&mixed_modules(), &t, Some(&s))).matches_nodes);
    }
}
