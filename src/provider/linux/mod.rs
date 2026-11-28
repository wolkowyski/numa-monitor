//! Proveedor de Linux: solo lee archivos de `/sys` y `/proc`, sin root.

pub mod parse;

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};

use crate::cpu::{usage_pct, CpuTimes};
use crate::model::{
    CpuSample, MemoryInfo, MemorySource, MemoryUnavailable, Node, NodeMem, NodeSample, NumaStat,
    Sample, Topology,
};
use crate::provider::NumaProvider;
use crate::smbios::parse_memory_devices;
use parse::RawNumaStat;

pub struct LinuxProvider {
    root: PathBuf,
    prev_cpu: BTreeMap<u32, CpuTimes>,
    prev_numastat: Option<(Instant, HashMap<u32, RawNumaStat>)>,
}

impl LinuxProvider {
    pub fn new() -> Self {
        Self::with_root(PathBuf::from("/"))
    }

    /// Lee `<root>/sys/...` y `<root>/proc/...` (los tests apuntan a árboles falsos).
    pub fn with_root(root: PathBuf) -> Self {
        Self {
            root,
            prev_cpu: BTreeMap::new(),
            prev_numastat: None,
        }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn read(&self, rel: &str) -> Result<String> {
        let p = self.path(rel);
        fs::read_to_string(&p).with_context(|| format!("no se pudo leer {}", p.display()))
    }

    /// Módulos de RAM desde la tabla DMI cruda. Normalmente solo la puede leer root.
    fn memory_info(&self) -> MemoryInfo {
        let reason = match fs::read(self.path("sys/firmware/dmi/tables/DMI")) {
            Ok(table) => {
                let modules = parse_memory_devices(&table);
                if !modules.is_empty() {
                    return MemoryInfo::Known {
                        modules,
                        source: MemorySource::Smbios,
                    };
                }
                MemoryUnavailable::Error("la tabla DMI no informa módulos de memoria".into())
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                MemoryUnavailable::NeedsRoot
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => MemoryUnavailable::NotSupported,
            Err(e) => MemoryUnavailable::Error(e.to_string()),
        };
        MemoryInfo::Unavailable { reason }
    }

    fn node_dir(&self) -> PathBuf {
        self.path("sys/devices/system/node")
    }

    fn has_numa_sysfs(&self) -> bool {
        self.node_dir().is_dir()
    }

    /// Ids de nodo en línea: archivo `online`, o los directorios `nodeN` si falta.
    fn node_ids(&self) -> Result<Vec<u32>> {
        if let Ok(s) = self.read("sys/devices/system/node/online") {
            return parse::parse_list(&s);
        }
        let mut ids: Vec<u32> = fs::read_dir(self.node_dir())?
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().to_str()?.strip_prefix("node")?.parse().ok())
            .collect();
        ids.sort_unstable();
        Ok(ids)
    }

    fn node_file(&self, id: u32, file: &str) -> Result<String> {
        self.read(&format!("sys/devices/system/node/node{id}/{file}"))
    }

    fn node_mem(&self, id: u32) -> Result<NodeMem> {
        let m = parse::parse_node_meminfo(&self.node_file(id, "meminfo")?)?;
        parse::node_mem_from_meminfo(&m)
    }

    fn proc_stat(&self) -> Result<BTreeMap<u32, CpuTimes>> {
        let s = parse::parse_proc_stat(&self.read("proc/stat")?);
        anyhow::ensure!(!s.is_empty(), "/proc/stat no tiene líneas por CPU");
        Ok(s)
    }

    /// Memoria del sistema entero, para kernels sin NUMA.
    fn proc_meminfo(&self) -> Result<NodeMem> {
        let text = self.read("proc/meminfo")?;
        let mut m = HashMap::new();
        for line in text.lines() {
            let mut it = line.split_whitespace();
            if let (Some(k), Some(v)) = (it.next(), it.next()) {
                if let Ok(v) = v.parse::<u64>() {
                    m.insert(k.trim_end_matches(':').to_string(), v * 1024);
                }
            }
        }
        let total = *m
            .get("MemTotal")
            .context("falta MemTotal en /proc/meminfo")?;
        let free = m.get("MemFree").copied();
        Ok(NodeMem {
            total: Some(total),
            available: m
                .get("MemAvailable")
                .copied()
                .or(free)
                .unwrap_or(0)
                .min(total),
            cached: m.get("Cached").copied(),
            free,
            modified: m.get("Dirty").copied(),
        })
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
        let pretty = self.read("etc/os-release").ok().and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                .map(|v| v.trim_matches('"').to_string())
        });
        let kernel = self
            .read("proc/sys/kernel/osrelease")
            .ok()
            .map(|s| s.trim().to_string());
        match (pretty, kernel) {
            (Some(p), Some(k)) => format!("Linux · {p} · kernel {k}"),
            (Some(p), None) => format!("Linux · {p}"),
            (None, Some(k)) => format!("Linux · kernel {k}"),
            (None, None) => "Linux".into(),
        }
    }

    fn numastat_rates(&mut self, ids: &[u32]) -> HashMap<u32, NumaStat> {
        let now = Instant::now();
        let current: HashMap<u32, RawNumaStat> = ids
            .iter()
            .filter_map(|&id| {
                let s = self.node_file(id, "numastat").ok()?;
                Some((id, parse::parse_numastat(&s).ok()?))
            })
            .collect();
        let mut out = HashMap::new();
        if let Some((t0, prev)) = &self.prev_numastat {
            let secs = now.duration_since(*t0).as_secs_f64().max(0.001);
            let rate = |a: u64, b: u64| b.saturating_sub(a) as f64 / secs;
            for (id, cur) in &current {
                if let Some(p) = prev.get(id) {
                    out.insert(
                        *id,
                        NumaStat {
                            hit: rate(p.hit, cur.hit),
                            miss: rate(p.miss, cur.miss),
                            foreign: rate(p.foreign, cur.foreign),
                            local: rate(p.local, cur.local),
                            other: rate(p.other, cur.other),
                        },
                    );
                }
            }
        }
        self.prev_numastat = Some((now, current));
        out
    }
}

impl Default for LinuxProvider {
    fn default() -> Self {
        Self::new()
    }
}

fn read_list_file(path: &Path) -> Option<Vec<u32>> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| parse::parse_list(&s).ok())
}

impl NumaProvider for LinuxProvider {
    fn topology(&self) -> Result<Topology> {
        let stat = self.proc_stat()?;
        let logical_cpus = stat.len() as u32;
        let (nodes, distances) = if self.has_numa_sysfs() {
            let ids = self.node_ids()?;
            let has_memory = read_list_file(&self.node_dir().join("has_memory"));
            let mut nodes = Vec::new();
            for &id in &ids {
                let cpus = parse::parse_list(&self.node_file(id, "cpulist").unwrap_or_default())?;
                let mem = match &has_memory {
                    Some(list) => list.contains(&id),
                    None => self
                        .node_mem(id)
                        .map(|m| m.total.unwrap_or(0) > 0)
                        .unwrap_or(false),
                };
                nodes.push(Node {
                    id,
                    cpus,
                    has_memory: mem,
                });
            }
            let distances: Option<Vec<Vec<u32>>> = ids
                .iter()
                .map(|&id| parse::parse_distance(&self.node_file(id, "distance").ok()?).ok())
                .collect();
            (nodes, distances)
        } else {
            (
                vec![Node {
                    id: 0,
                    cpus: stat.keys().copied().collect(),
                    has_memory: true,
                }],
                None,
            )
        };
        Ok(Topology {
            os: self.os_name(),
            cpu_model: self.cpu_model(),
            logical_cpus,
            nodes,
            distances,
            memory: self.memory_info(),
        })
    }

    fn sample(&mut self) -> Result<Sample> {
        let stat = self.proc_stat()?;
        let cpus = stat
            .iter()
            .map(|(&cpu, &now)| CpuSample {
                cpu,
                usage_pct: self
                    .prev_cpu
                    .get(&cpu)
                    .and_then(|&prev| usage_pct(prev, now)),
            })
            .collect();
        self.prev_cpu = stat;

        let nodes = if self.has_numa_sysfs() {
            let ids = self.node_ids()?;
            let rates = self.numastat_rates(&ids);
            ids.iter()
                .map(|&id| {
                    Ok(NodeSample {
                        node: id,
                        mem: self.node_mem(id)?,
                        numastat: rates.get(&id).cloned(),
                    })
                })
                .collect::<Result<Vec<_>>>()?
        } else {
            vec![NodeSample {
                node: 0,
                mem: self.proc_meminfo()?,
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
