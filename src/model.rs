//! Data model, the same for every operating system.
//!
//! Every amount of memory is in bytes. What a system does not report is an
//! `Option` that the interface hides: values are never made up.

use serde::Serialize;

pub const GIB: u64 = 1 << 30;

/// Global index of a logical CPU: `group * 64 + bit` on Windows, CPU number on Linux.
pub type CpuId = u32;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Node {
    pub id: u32,
    pub cpus: Vec<CpuId>,
    pub has_memory: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Topology {
    pub os: String,
    pub cpu_model: String,
    pub logical_cpus: u32,
    pub nodes: Vec<Node>,
    /// NUMA distance matrix (10 = local). Linux only.
    pub distances: Option<Vec<Vec<u32>>>,
    /// Installed RAM modules (read once, at startup).
    pub memory: MemoryInfo,
}

/// A memory slot as the SMBIOS table describes it (type 17). No serial numbers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MemoryModule {
    /// Slot, such as `"DIMM 1"`.
    pub device_locator: String,
    /// Bank or channel, such as `"P0 CHANNEL A"`.
    pub bank_locator: String,
    /// Bytes. `None` = empty slot (or unknown size, see `size_unknown`).
    pub size: Option<u64>,
    /// There is a module, but the firmware does not report its size.
    pub size_unknown: bool,
    pub mem_type: Option<String>,
    /// Top speed according to the firmware, in MT/s.
    pub speed_mts: Option<u32>,
    /// Speed it runs at, in MT/s.
    pub configured_mts: Option<u32>,
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
}

impl MemoryModule {
    pub fn is_installed(&self) -> bool {
        self.size.is_some() || self.size_unknown
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum MemorySource {
    Smbios,
    Demo,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum MemoryUnavailable {
    /// Linux: only root can read the DMI table.
    NeedsRoot,
    NotSupported,
    /// The table is there but lists no memory, as in many virtual machines.
    NoModules,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status")]
pub enum MemoryInfo {
    Known {
        modules: Vec<MemoryModule>,
        source: MemorySource,
    },
    Unavailable {
        reason: MemoryUnavailable,
    },
}

impl MemoryInfo {
    /// Every slot, with a module or without it; none if they could not be read.
    pub fn modules(&self) -> &[MemoryModule] {
        match self {
            MemoryInfo::Known { modules, .. } => modules,
            MemoryInfo::Unavailable { .. } => &[],
        }
    }

    /// The slots with a module in them.
    pub fn installed(&self) -> Vec<&MemoryModule> {
        self.modules().iter().filter(|m| m.is_installed()).collect()
    }
}

impl Node {
    pub fn is_memory_only(&self) -> bool {
        self.cpus.is_empty() && self.has_memory
    }
}

impl Topology {
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn first_with_cpus(&self) -> Option<u32> {
        self.nodes.iter().find(|n| !n.cpus.is_empty()).map(|n| n.id)
    }

    pub fn first_memory_only(&self) -> Option<u32> {
        self.nodes.iter().find(|n| n.is_memory_only()).map(|n| n.id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NodeMem {
    pub total: Option<u64>,
    pub available: u64,
    /// File cache (Linux) or standby list (Windows).
    pub cached: Option<u64>,
    pub free: Option<u64>,
    pub modified: Option<u64>,
}

impl NodeMem {
    pub fn used(&self) -> Option<u64> {
        self.total.map(|t| t.saturating_sub(self.available))
    }

    pub fn used_pct(&self) -> Option<f32> {
        match (self.total, self.used()) {
            (Some(t), Some(u)) if t > 0 => Some((u as f64 * 100.0 / t as f64) as f32),
            _ => None,
        }
    }
}

/// Linux NUMA statistics, as rates per second.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NumaStat {
    pub hit: f64,
    pub miss: f64,
    pub foreign: f64,
    pub local: f64,
    pub other: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NodeSample {
    pub node: u32,
    pub mem: NodeMem,
    pub numastat: Option<NumaStat>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CpuSample {
    pub cpu: CpuId,
    pub usage_pct: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sample {
    pub at: chrono::DateTime<chrono::Local>,
    pub nodes: Vec<NodeSample>,
    /// Sorted by CPU number.
    pub cpus: Vec<CpuSample>,
}

impl Sample {
    /// Average use of the node's CPUs that have a value; `None` if the node has no CPUs.
    pub fn node_cpu_avg(&self, node: &Node) -> Option<f32> {
        let (sum, count) = node
            .cpus
            .iter()
            .filter_map(|&cpu| self.cpu_usage(cpu))
            .fold((0.0, 0), |(sum, count), pct| (sum + pct, count + 1));
        (count > 0).then_some(sum / count as f32)
    }

    pub fn cpu_usage(&self, cpu: CpuId) -> Option<f32> {
        let i = self.cpus.binary_search_by_key(&cpu, |c| c.cpu).ok()?;
        self.cpus[i].usage_pct
    }

    pub fn node(&self, id: u32) -> Option<&NodeSample> {
        self.nodes.iter().find(|n| n.node == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem(total: Option<u64>, available: u64) -> NodeMem {
        NodeMem {
            total,
            available,
            cached: None,
            free: None,
            modified: None,
        }
    }

    #[test]
    fn used_percentage() {
        let m = mem(Some(32 * GIB), 8 * GIB);
        assert_eq!(m.used(), Some(24 * GIB));
        assert_eq!(m.used_pct(), Some(75.0));
    }

    #[test]
    fn no_total_means_no_used() {
        let m = mem(None, 8 * GIB);
        assert_eq!(m.used(), None);
        assert_eq!(m.used_pct(), None);
    }

    #[test]
    fn used_never_goes_below_zero() {
        let m = mem(Some(4 * GIB), 8 * GIB);
        assert_eq!(m.used(), Some(0));
        assert_eq!(m.used_pct(), Some(0.0));
    }

    fn sample_with(cpus: &[(CpuId, Option<f32>)]) -> Sample {
        Sample {
            at: chrono::Local::now(),
            nodes: vec![],
            cpus: cpus
                .iter()
                .map(|&(cpu, usage_pct)| CpuSample { cpu, usage_pct })
                .collect(),
        }
    }

    #[test]
    fn node_average_skips_missing_values() {
        let s = sample_with(&[(0, Some(10.0)), (1, None), (2, Some(30.0)), (3, Some(99.0))]);
        let n = Node {
            id: 0,
            cpus: vec![0, 1, 2],
            has_memory: true,
        };
        assert_eq!(s.node_cpu_avg(&n), Some(20.0));
    }

    #[test]
    fn node_without_cpus_has_no_average() {
        let s = sample_with(&[(0, Some(10.0))]);
        let n = Node {
            id: 1,
            cpus: vec![],
            has_memory: true,
        };
        assert_eq!(s.node_cpu_avg(&n), None);
    }

    fn module(size: Option<u64>, size_unknown: bool) -> MemoryModule {
        MemoryModule {
            device_locator: "DIMM 1".into(),
            bank_locator: "P0 CHANNEL A".into(),
            size,
            size_unknown,
            mem_type: None,
            speed_mts: None,
            configured_mts: None,
            manufacturer: None,
            part_number: None,
        }
    }

    #[test]
    fn installed_modules() {
        let known = MemoryInfo::Known {
            modules: vec![
                module(Some(16 * GIB), false),
                module(None, false),
                module(None, true),
            ],
            source: MemorySource::Smbios,
        };
        assert_eq!(known.installed().len(), 2);
        let none = MemoryInfo::Unavailable {
            reason: MemoryUnavailable::NeedsRoot,
        };
        assert!(none.installed().is_empty());
        assert_eq!(serde_json::to_value(&known).unwrap()["status"], "Known");
    }

    #[test]
    fn zero_total_has_no_percentage() {
        let m = mem(Some(0), 0);
        assert_eq!(m.used_pct(), None);
    }
}
