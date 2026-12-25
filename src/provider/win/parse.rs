//! What needs no Windows API: it compiles and is tested on any system.

use crate::model::{Node, NodeMem};

/// PDH counters of memory per node, **in English**: `PdhAddEnglishCounterW` makes
/// them work on a Windows in any language. There is none for the modified list.
pub const COUNTERS: [&str; 4] = [
    r"\NUMA Node Memory(*)\Total MBytes",
    r"\NUMA Node Memory(*)\Available MBytes",
    r"\NUMA Node Memory(*)\Free & Zero Page List MBytes",
    r"\NUMA Node Memory(*)\Standby List MBytes",
];

/// Nodes from what Windows reports. A node exists if it has CPUs **or** available
/// memory: memory-only nodes are missing from the processor APIs, so every id up to the
/// highest one is checked.
/// `cpu_masks`: (node, processor group, mask). Global CPU = group * 64 + bit.
/// `available`: available bytes of each node, from 0 to the highest id.
pub fn merge_topology(cpu_masks: &[(u32, u16, u64)], available: &[Option<u64>]) -> Vec<Node> {
    let mut nodes = Vec::new();
    for (id, available) in (0..).zip(available) {
        let mut cpus: Vec<u32> = cpu_masks
            .iter()
            .filter(|(n, _, _)| *n == id)
            .flat_map(|&(_, group, mask)| {
                (0..64u32)
                    .filter(move |b| mask & (1u64 << b) != 0)
                    .map(move |b| group as u32 * 64 + b)
            })
            .collect();
        cpus.sort_unstable();
        cpus.dedup();
        let has_memory = available.is_some_and(|b| b > 0);
        if !cpus.is_empty() || has_memory {
            nodes.push(Node {
                id,
                cpus,
                has_memory,
            });
        }
    }
    nodes
}

/// NUMA records of `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` → (node, group, mask).
///
/// They are read by explicit offsets (checked against the structures of the `windows`
/// crate at compile time) to avoid references to structures longer than the record.
/// With `full_groups` (asked for with `RelationNumaNodeEx`, Windows 11 / Server 2022)
/// there are `GroupCount` masks; otherwise (Windows 10, `RelationNumaNode`) only `GroupMask`.
pub fn parse_numa_records(buf: &[u8], full_groups: bool) -> Vec<(u32, u16, u64)> {
    let u16_at = |o: usize| buf.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| {
        buf.get(o..o + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap_or([0; 4])))
    };
    let u64_at = |o: usize| {
        buf.get(o..o + 8)
            .map(|b| u64::from_le_bytes(b.try_into().unwrap_or([0; 8])))
    };
    let mut out = Vec::new();
    let mut off = 0usize;
    while off + rec::MASKS <= buf.len() {
        let (Some(rel), Some(size)) = (u32_at(off + rec::RELATIONSHIP), u32_at(off + rec::SIZE))
        else {
            break;
        };
        let size = size as usize;
        let end = (off + size).min(buf.len());
        if rel == rec::RELATION_NUMA_NODE || rel == rec::RELATION_NUMA_NODE_EX {
            let node = u32_at(off + rec::NODE_NUMBER).unwrap_or(0);
            let declared = if full_groups {
                u16_at(off + rec::GROUP_COUNT).unwrap_or(0).max(1)
            } else {
                1
            };
            for g in 0..declared as usize {
                let o = off + rec::MASKS + g * rec::GROUP_AFFINITY_SIZE;
                if o + rec::GROUP_AFFINITY_SIZE > end {
                    break;
                }
                if let (Some(mask), Some(group)) = (u64_at(o), u16_at(o + rec::AFFINITY_GROUP)) {
                    out.push((node, group, mask));
                }
            }
        }
        if size == 0 {
            break;
        }
        off += size;
    }
    out
}

/// Offsets inside a NUMA record of `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` (x64).
pub mod rec {
    pub const RELATIONSHIP: usize = 0;
    pub const SIZE: usize = 4;
    /// `NUMA_NODE_RELATIONSHIP` starts at 8.
    pub const NODE_NUMBER: usize = 8;
    pub const GROUP_COUNT: usize = 8 + 22;
    pub const MASKS: usize = 8 + 24;
    pub const GROUP_AFFINITY_SIZE: usize = 16;
    pub const AFFINITY_GROUP: usize = 8;
    pub const RELATION_NUMA_NODE: u32 = 1;
    pub const RELATION_NUMA_NODE_EX: u32 = 6;
}

/// PDH instance name (`"0"`, `"1"`, `"_Total"`) → node id.
pub fn instance_node(name: &str) -> Option<u32> {
    name.trim().parse().ok()
}

/// Values in MB of the counters (same order as [`COUNTERS`]) → memory of the node.
/// `None` if the available one is missing.
pub fn mem_from_counters(values: &[Option<f64>; 4]) -> Option<NodeMem> {
    let mb = |v: Option<f64>| {
        v.filter(|x| x.is_finite() && *x >= 0.0)
            .map(|x| (x * 1024.0 * 1024.0) as u64)
    };
    Some(NodeMem {
        total: mb(values[0]),
        available: mb(values[1])?,
        free: mb(values[2]),
        cached: mb(values[3]),
        modified: None,
    })
}

/// Readable name of the system. Windows 11 still says "Windows 10" in the registry:
/// the build number (≥ 22000) tells them apart.
pub fn os_label(product: &str, display_version: Option<&str>, build: Option<u32>) -> String {
    let mut name = product.trim().to_string();
    if build.is_some_and(|b| b >= 22000) && name.starts_with("Windows 10") {
        name = name.replacen("Windows 10", "Windows 11", 1);
    }
    if let Some(d) = display_version.filter(|d| !d.is_empty()) {
        name = format!("{name} {d}");
    }
    if let Some(b) = build {
        name = format!("{name} (build {b})");
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::GIB;

    /// Builds a NUMA record as GetLogicalProcessorInformationEx returns it.
    fn record(rel: i32, node: u32, group_count: u16, masks: &[(u16, u64)]) -> Vec<u8> {
        let n = masks.len().max(1);
        let size = 32 + 16 * n;
        let mut r = vec![0u8; size];
        r[0..4].copy_from_slice(&rel.to_le_bytes());
        r[4..8].copy_from_slice(&(size as u32).to_le_bytes());
        r[8..12].copy_from_slice(&node.to_le_bytes());
        r[30..32].copy_from_slice(&group_count.to_le_bytes());
        for (i, (g, m)) in masks.iter().enumerate() {
            let o = 32 + 16 * i;
            r[o..o + 8].copy_from_slice(&m.to_le_bytes());
            r[o + 8..o + 10].copy_from_slice(&g.to_le_bytes());
        }
        r
    }

    #[test]
    fn new_format_records_with_groups() {
        // Windows 11: RelationNumaNodeEx (6) with two groups in node 0.
        let mut buf = record(6, 0, 2, &[(0, 0xFFFF_FFFF_FFFF_FFFF), (1, 0b11)]);
        buf.extend(record(6, 1, 0, &[]));
        let r = parse_numa_records(&buf, true);
        assert_eq!(r, vec![(0, 0, u64::MAX), (0, 1, 0b11), (1, 0, 0)]);
    }

    #[test]
    fn windows_10_records_only_groupmask() {
        // Windows 10: RelationNumaNode (1), GroupCount reserved (garbage) → only GroupMask.
        let mut buf = record(1, 0, 0xABCD, &[(0, 0xFFF)]);
        buf.extend(record(1, 1, 0, &[(0, 0)]));
        let r = parse_numa_records(&buf, false);
        assert_eq!(r, vec![(0, 0, 0xFFF), (1, 0, 0)]);
    }

    #[test]
    fn truncated_or_odd_records_do_not_break() {
        assert!(parse_numa_records(&[], true).is_empty());
        assert!(parse_numa_records(&[1, 0, 0], true).is_empty());
        // Size 0 → it stops instead of looping forever.
        let mut r = record(6, 0, 1, &[(0, 1)]);
        r[4..8].copy_from_slice(&0u32.to_le_bytes());
        assert!(parse_numa_records(&r, true).len() <= 1);
        // GroupCount larger than what fits in the record → only what fits.
        let r = record(6, 0, 40, &[(0, 1)]);
        assert_eq!(parse_numa_records(&r, true), vec![(0, 0, 1)]);
        // Other record types (cache = 2) are ignored.
        let r = record(2, 0, 1, &[(0, 1)]);
        assert!(parse_numa_records(&r, true).is_empty());
    }

    #[test]
    fn memory_only_node_shows_up() {
        // Real case: node 0 with 12 threads (0xFFF), node 1 without CPUs but with memory.
        let nodes = merge_topology(&[(0, 0, 0xFFF)], &[Some(20 * GIB), Some(15 * GIB)]);
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].cpus, (0..12).collect::<Vec<_>>());
        assert!(nodes[0].has_memory);
        assert_eq!(nodes[1].id, 1);
        assert!(nodes[1].cpus.is_empty());
        assert!(nodes[1].has_memory);
    }

    #[test]
    fn processor_groups() {
        let nodes = merge_topology(&[(0, 0, 0b1), (0, 1, 0b11)], &[Some(GIB)]);
        assert_eq!(nodes[0].cpus, vec![0, 64, 65]);
    }

    #[test]
    fn node_without_cpus_or_memory_is_left_out() {
        let nodes = merge_topology(&[(0, 0, 0xF)], &[Some(GIB), None, Some(0)]);
        assert_eq!(nodes.iter().map(|n| n.id).collect::<Vec<_>>(), vec![0]);
    }

    #[test]
    fn node_with_cpus_and_no_memory() {
        let nodes = merge_topology(&[(0, 0, 0xF), (1, 0, 0xF0)], &[Some(GIB), None]);
        assert_eq!(nodes.len(), 2);
        assert!(!nodes[1].has_memory);
        assert_eq!(nodes[1].cpus, vec![4, 5, 6, 7]);
    }

    #[test]
    fn counters_are_in_english() {
        for c in COUNTERS {
            assert!(c.is_ascii(), "{c}");
            assert!(c.starts_with(r"\NUMA Node Memory(*)\"), "{c}");
        }
    }

    #[test]
    fn instances() {
        assert_eq!(instance_node("0"), Some(0));
        assert_eq!(instance_node("12"), Some(12));
        assert_eq!(instance_node("_Total"), None);
        assert_eq!(instance_node(""), None);
    }

    #[test]
    fn memory_from_counters() {
        let m =
            mem_from_counters(&[Some(32768.0), Some(8192.0), Some(1024.0), Some(6144.0)]).unwrap();
        assert_eq!(m.total, Some(32 * GIB));
        assert_eq!(m.available, 8 * GIB);
        assert_eq!(m.free, Some(GIB));
        assert_eq!(m.cached, Some(6 * GIB));
        let m = mem_from_counters(&[None, Some(1024.0), None, None]).unwrap();
        assert_eq!(m.total, None);
        assert!(mem_from_counters(&[Some(1.0), None, None, None]).is_none());
    }

    #[test]
    fn system_name() {
        assert_eq!(
            os_label("Windows 10 Pro", Some("24H2"), Some(26100)),
            "Windows 11 Pro 24H2 (build 26100)"
        );
        assert_eq!(
            os_label("Windows 10 Home", Some("22H2"), Some(19045)),
            "Windows 10 Home 22H2 (build 19045)"
        );
        assert_eq!(
            os_label("Windows Server 2022", None, None),
            "Windows Server 2022"
        );
    }
}
