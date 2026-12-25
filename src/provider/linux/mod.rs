//! Linux provider: it only reads files from `/sys` and `/proc`, without root.

pub mod parse;
mod programs;

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{ensure, Context, Result};

use crate::cpu::{CpuMeter, CpuTimes};
use crate::model::{
    MemoryInfo, MemorySource, MemoryUnavailable, Node, NodeMem, NodeSample, NumaStat, Sample,
    Topology,
};
use crate::provider::NumaProvider;
use crate::smbios::parse_memory_devices;
use parse::RawNumaStat;

pub use programs::scan;

const NODES: &str = "sys/devices/system/node";

pub struct LinuxProvider {
    root: PathBuf,
    nodes: Vec<Node>,
    distances: Option<Vec<Vec<u32>>>,
    /// `/sys` describes the nodes. If not, there is one node with the whole system.
    has_numa: bool,
    cpu: CpuMeter,
    prev_numastat: Option<(Instant, HashMap<u32, RawNumaStat>)>,
}

impl LinuxProvider {
    pub fn new() -> Result<Self> {
        Self::with_root(PathBuf::from("/"))
    }

    /// Reads `<root>/sys/...` and `<root>/proc/...` (the tests point to fake trees).
    pub fn with_root(root: PathBuf) -> Result<Self> {
        let mut p = Self {
            root,
            nodes: Vec::new(),
            distances: None,
            has_numa: true,
            cpu: CpuMeter::default(),
            prev_numastat: None,
        };
        let online = p.online_nodes();
        p.nodes = online.iter().filter_map(|&id| p.node(id)).collect();
        if p.nodes.is_empty() {
            p.has_numa = false;
            p.nodes.push(Node {
                id: 0,
                cpus: p.proc_stat()?.into_keys().collect(),
                has_memory: true,
            });
        } else {
            p.distances = p.read_distances(&online);
        }
        Ok(p)
    }

    fn read(&self, rel: &str) -> Result<String> {
        let p = self.root.join(rel);
        fs::read_to_string(&p).with_context(|| p.display().to_string())
    }

    fn node_file(&self, id: u32, file: &str) -> Result<String> {
        self.read(&format!("{NODES}/node{id}/{file}"))
    }

    /// Online node ids: the `online` file, or the `nodeN` folders if it is missing.
    fn online_nodes(&self) -> Vec<u32> {
        if let Some(ids) = self
            .read(&format!("{NODES}/online"))
            .ok()
            .and_then(|s| parse::parse_list(&s).ok())
        {
            return ids;
        }
        let mut ids: Vec<u32> = fs::read_dir(self.root.join(NODES))
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let name = e.ok()?.file_name();
                name.to_str()?.strip_prefix("node")?.parse().ok()
            })
            .collect();
        ids.sort_unstable();
        ids
    }

    /// `None` if `/sys` does not say what the node has, or if it has neither CPUs nor
    /// memory: some machines keep such a node online and it is not part of any setup.
    fn node(&self, id: u32) -> Option<Node> {
        let has_memory = self.node_mem(id).ok()?.total > Some(0);
        let cpus = parse::parse_list(&self.node_file(id, "cpulist").ok()?).ok()?;
        (has_memory || !cpus.is_empty()).then_some(Node {
            id,
            cpus,
            has_memory,
        })
    }

    /// The matrix of the nodes that are shown. Each file has a column per online node.
    fn read_distances(&self, online: &[u32]) -> Option<Vec<Vec<u32>>> {
        self.nodes
            .iter()
            .map(|n| {
                let row = parse::parse_distance(&self.node_file(n.id, "distance").ok()?).ok()?;
                (row.len() == online.len()).then(|| {
                    online
                        .iter()
                        .zip(row)
                        .filter(|(id, _)| self.nodes.iter().any(|n| n.id == **id))
                        .map(|(_, d)| d)
                        .collect()
                })
            })
            .collect()
    }

    fn node_mem(&self, id: u32) -> Result<NodeMem> {
        parse::memory_from_meminfo(&parse::parse_meminfo(&self.node_file(id, "meminfo")?)?)
    }

    fn proc_stat(&self) -> Result<BTreeMap<u32, CpuTimes>> {
        let stat = parse::parse_proc_stat(&self.read("proc/stat")?);
        ensure!(!stat.is_empty(), "/proc/stat: no CPUs");
        Ok(stat)
    }

    /// RAM modules from the raw DMI table. Usually only root can read it.
    fn memory_info(&self) -> MemoryInfo {
        let reason = match fs::read(self.root.join("sys/firmware/dmi/tables/DMI")) {
            Ok(table) => {
                let modules = parse_memory_devices(&table);
                if !modules.is_empty() {
                    return MemoryInfo::Known {
                        modules,
                        source: MemorySource::Smbios,
                    };
                }
                MemoryUnavailable::NoModules
            }
            Err(e) if e.kind() == ErrorKind::PermissionDenied => MemoryUnavailable::NeedsRoot,
            Err(e) if e.kind() == ErrorKind::NotFound => MemoryUnavailable::NotSupported,
            Err(e) => MemoryUnavailable::Error(e.to_string()),
        };
        MemoryInfo::Unavailable { reason }
    }

    fn cpu_model(&self) -> String {
        self.read("proc/cpuinfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("model name"))
                    .and_then(|l| l.split_once(':'))
                    .map(|(_, v)| v.trim().to_string())
            })
            .unwrap_or_default()
    }

    fn os_name(&self) -> String {
        let distro = self.read("etc/os-release").ok().and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                .map(|v| v.trim_matches('"').to_string())
        });
        let kernel = self
            .read("proc/sys/kernel/osrelease")
            .map(|s| format!("kernel {}", s.trim()));
        match (distro, kernel) {
            (Some(d), Ok(k)) => format!("Linux, {d} ({k})"),
            (Some(d), Err(_)) => format!("Linux, {d}"),
            (None, Ok(k)) => format!("Linux ({k})"),
            (None, Err(_)) => "Linux".into(),
        }
    }

    fn numastat_rates(&mut self) -> HashMap<u32, NumaStat> {
        let now = Instant::now();
        let current: HashMap<u32, RawNumaStat> = self
            .nodes
            .iter()
            .filter_map(|n| {
                let s = self.node_file(n.id, "numastat").ok()?;
                Some((n.id, parse::parse_numastat(&s).ok()?))
            })
            .collect();
        let rates = self.prev_numastat.iter().flat_map(|(before, prev)| {
            let secs = now.duration_since(*before).as_secs_f64().max(0.001);
            current
                .iter()
                .filter_map(move |(id, cur)| Some((*id, cur.rates_since(prev.get(id)?, secs))))
        });
        let rates = rates.collect();
        self.prev_numastat = Some((now, current));
        rates
    }
}

impl NumaProvider for LinuxProvider {
    fn topology(&self) -> Result<Topology> {
        Ok(Topology {
            os: self.os_name(),
            cpu_model: self.cpu_model(),
            logical_cpus: self.proc_stat()?.len() as u32,
            nodes: self.nodes.clone(),
            distances: self.distances.clone(),
            memory: self.memory_info(),
        })
    }

    fn sample(&mut self) -> Result<Sample> {
        let cpus = self.cpu.update(self.proc_stat()?);
        let nodes = if self.has_numa {
            let mut rates = self.numastat_rates();
            self.nodes
                .iter()
                .map(|n| {
                    Ok(NodeSample {
                        node: n.id,
                        mem: self.node_mem(n.id)?,
                        numastat: rates.remove(&n.id),
                    })
                })
                .collect::<Result<Vec<_>>>()?
        } else {
            let meminfo = parse::parse_meminfo(&self.read("proc/meminfo")?)?;
            vec![NodeSample {
                node: 0,
                mem: parse::memory_from_meminfo(&meminfo)?,
                numastat: None,
            }]
        };
        Ok(Sample {
            at: chrono::Local::now(),
            nodes,
            cpus,
        })
    }
}
