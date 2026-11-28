//! Reparto de la RAM entre doble canal y un solo canal, a partir de los módulos.
//!
//! Solo se interpreta el formato de canal de AMD (`"P0 CHANNEL A"`), que está
//! confirmado con una tabla real. Cualquier otro formato no da reparto: adivinar
//! el canal podría terminar en una recomendación falsa.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::{MemoryInfo, Sample, Topology};

/// Tolerancia para confirmar que el reparto coincide con los nodos.
pub const SPLIT_TOLERANCE: f64 = 0.05;

/// `"P0 CHANNEL A"` (espacios y mayúsculas variables) → `Some("P0 CHANNEL A")`.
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
    /// Capacidad por canal, ordenado por nombre de canal.
    pub per_channel: Vec<(String, u64)>,
    /// Bytes en doble canal (dos veces el canal más chico).
    pub dual: u64,
    /// Bytes que sobran del canal más grande, en un solo canal.
    pub single: u64,
    /// El reparto coincide con un nodo de solo memoria y el resto de los nodos.
    pub matches_nodes: bool,
    /// Había una muestra con el total de cada nodo para comparar.
    pub nodes_compared: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind")]
pub enum ChannelLayout {
    /// Sin módulos, con tamaños desconocidos o con canales que no se reconocen.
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
        // Dos canales de sockets distintos no forman doble canal.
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

/// ¿Hay un nodo de solo memoria del tamaño de la parte simple, y el resto suma la doble?
/// `None` si no se puede comparar: falta la muestra o el total de algún nodo.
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

    /// `nodes`: (id, cantidad de CPUs).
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

    /// Los módulos de la PC de referencia: 16 GB en el canal A y 32 GB en el B.
    fn braian() -> MemoryInfo {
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
    fn canal_amd() {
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
    fn caso_braian() {
        let t = topo(&[(0, 12), (1, 0)]);
        let s = sample(&[(0, Some(gib(31.6))), (1, Some(gib(16.0)))]);
        assert_eq!(
            layout(&braian(), &t, Some(&s)),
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
    fn numa_desactivado() {
        let t = topo(&[(0, 12)]);
        let s = sample(&[(0, Some(gib(47.6)))]);
        let split = two(layout(&braian(), &t, Some(&s)));
        assert_eq!((split.single, split.matches_nodes), (16 * GIB, false));
    }

    #[test]
    fn ram_pareja() {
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
    fn un_canal() {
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
    fn muchos_canales() {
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
    fn formato_intel_no_reconocido() {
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
    fn tamano_desconocido_anula_reparto() {
        let mut unknown = module("P0 CHANNEL B", None);
        unknown.size_unknown = true;
        let m = known(vec![module("P0 CHANNEL A", Some(16 * GIB)), unknown]);
        assert_eq!(
            layout(&m, &topo(&[(0, 12)]), None),
            ChannelLayout::Unrecognized
        );
    }

    #[test]
    fn sin_modulos_o_no_disponibles() {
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
    fn sin_totales_no_afirma() {
        let t = topo(&[(0, 12), (1, 0)]);
        let s = sample(&[(0, None), (1, None)]);
        assert!(!two(layout(&braian(), &t, Some(&s))).matches_nodes);
        assert!(!two(layout(&braian(), &t, None)).matches_nodes);
    }

    #[test]
    fn sin_totales_no_se_comparo() {
        let t = topo(&[(0, 12), (1, 0)]);
        let s = sample(&[(0, None), (1, None)]);
        let split = two(layout(&braian(), &t, Some(&s)));
        assert!(!split.nodes_compared);
        assert!(!two(layout(&braian(), &t, None)).nodes_compared);
        let s = sample(&[(0, Some(gib(31.6))), (1, Some(gib(8.0)))]);
        assert!(two(layout(&braian(), &t, Some(&s))).nodes_compared);
    }

    #[test]
    fn dos_sockets_no_son_doble_canal() {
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
    fn nodos_no_coinciden() {
        let t = topo(&[(0, 12), (1, 0)]);
        let s = sample(&[(0, Some(gib(31.6))), (1, Some(gib(8.0)))]);
        assert!(!two(layout(&braian(), &t, Some(&s))).matches_nodes);
        // El nodo de solo memoria coincide pero el resto no.
        let s = sample(&[(0, Some(gib(20.0))), (1, Some(gib(16.0)))]);
        assert!(!two(layout(&braian(), &t, Some(&s))).matches_nodes);
    }
}
