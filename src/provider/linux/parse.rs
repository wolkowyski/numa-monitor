//! Parsers for the text files of `/sys/devices/system/node` and `/proc`.

use std::collections::{BTreeMap, HashMap};

use anyhow::{bail, Context, Result};

use crate::cpu::CpuTimes;
use crate::model::{NodeMem, NumaStat};

/// Linux list such as `0-5,12-17` (also `3`, or empty).
pub fn parse_list(s: &str) -> Result<Vec<u32>> {
    let mut out = Vec::new();
    for part in s.trim().split(',').filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                let a: u32 = a.parse().with_context(|| format!("list: {part}"))?;
                let b: u32 = b.parse().with_context(|| format!("list: {part}"))?;
                if b < a {
                    bail!("list: {part}");
                }
                out.extend(a..=b);
            }
            None => out.push(part.parse().with_context(|| format!("list: {part}"))?),
        }
    }
    Ok(out)
}

/// `/proc/meminfo` or `/sys/devices/system/node/nodeN/meminfo` → key → bytes.
/// Lines such as `MemTotal: 32768000 kB`, with `Node 0` in front for a node.
pub fn parse_meminfo(s: &str) -> Result<HashMap<String, u64>> {
    let mut m = HashMap::new();
    for line in s.lines().filter(|l| !l.trim().is_empty()) {
        let mut words = line.split_whitespace().peekable();
        if words.next_if_eq(&"Node").is_some() {
            words.next();
        }
        let (Some(key), Some(value)) = (words.next(), words.next()) else {
            bail!("meminfo: {line}");
        };
        let value: u64 = value.parse().with_context(|| format!("meminfo: {line}"))?;
        let unit = if words.next() == Some("kB") { 1024 } else { 1 };
        m.insert(key.trim_end_matches(':').to_string(), value * unit);
    }
    Ok(m)
}

/// Memory of a node, or of the whole system, from its meminfo.
pub fn memory_from_meminfo(m: &HashMap<String, u64>) -> Result<NodeMem> {
    let total = *m.get("MemTotal").context("meminfo: MemTotal")?;
    let get = |k: &str| m.get(k).copied().unwrap_or(0);
    let free = get("MemFree");
    let file = get("Active(file)") + get("Inactive(file)");
    // The meminfo of a node has no MemAvailable. It is approximated as what the kernel
    // can free without swap: free memory + file cache + reclaimable slab.
    let available = m
        .get("MemAvailable")
        .copied()
        .unwrap_or(free + file + get("SReclaimable"))
        .min(total);
    Ok(NodeMem {
        total: Some(total),
        available,
        cached: Some(file),
        free: Some(free),
        modified: Some(get("Dirty") + get("Writeback")),
    })
}

/// `/sys/devices/system/node/nodeN/distance`: `10 20`.
pub fn parse_distance(s: &str) -> Result<Vec<u32>> {
    s.split_whitespace()
        .map(|v| v.parse().with_context(|| format!("distance: {v}")))
        .collect()
}

/// Accumulated counters of `/sys/devices/system/node/nodeN/numastat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RawNumaStat {
    pub hit: u64,
    pub miss: u64,
    pub foreign: u64,
    pub local: u64,
    pub other: u64,
}

impl RawNumaStat {
    /// Pages per second since the previous reading.
    pub fn rates_since(&self, prev: &Self, secs: f64) -> NumaStat {
        let rate = |before: u64, now: u64| now.saturating_sub(before) as f64 / secs;
        NumaStat {
            hit: rate(prev.hit, self.hit),
            miss: rate(prev.miss, self.miss),
            foreign: rate(prev.foreign, self.foreign),
            local: rate(prev.local, self.local),
            other: rate(prev.other, self.other),
        }
    }
}

pub fn parse_numastat(s: &str) -> Result<RawNumaStat> {
    let mut n = RawNumaStat::default();
    for line in s.lines() {
        let Some((k, v)) = line.split_once(' ') else {
            continue;
        };
        let v: u64 = v
            .trim()
            .parse()
            .with_context(|| format!("numastat: {line}"))?;
        match k {
            "numa_hit" => n.hit = v,
            "numa_miss" => n.miss = v,
            "numa_foreign" => n.foreign = v,
            "local_node" => n.local = v,
            "other_node" => n.other = v,
            _ => {}
        }
    }
    Ok(n)
}

/// `/proc/<pid>/numa_maps`: node → bytes of the program's own memory. Lines such as
/// `7f2a… default anon=3 dirty=3 N0=2 N1=1 kernelpagesize_kB=4`; the ones without
/// `anon` are files, which are shared with everyone.
pub fn parse_numa_maps(s: &str) -> BTreeMap<u32, u64> {
    let mut by_node = BTreeMap::new();
    for line in s.lines().filter(|l| l.contains(" anon=")) {
        let pairs = || line.split_whitespace().filter_map(|w| w.split_once('='));
        let page = pairs()
            .find(|(k, _)| *k == "kernelpagesize_kB")
            .and_then(|(_, v)| v.parse::<u64>().ok())
            .unwrap_or(4)
            * 1024;
        for (key, pages) in pairs() {
            let node = key.strip_prefix('N').and_then(|n| n.parse::<u32>().ok());
            if let (Some(node), Ok(pages)) = (node, pages.parse::<u64>()) {
                *by_node.entry(node).or_default() += pages * page;
            }
        }
    }
    by_node
}

/// `cpuN` lines of `/proc/stat` → times per CPU.
pub fn parse_proc_stat(s: &str) -> BTreeMap<u32, CpuTimes> {
    let mut m = BTreeMap::new();
    for line in s.lines() {
        let mut it = line.split_whitespace();
        let Some(id) = it.next().and_then(|c| c.strip_prefix("cpu")) else {
            continue;
        };
        let Ok(id) = id.parse::<u32>() else { continue }; // the "cpu" line that adds them all up
        let f: Vec<u64> = it.take(8).filter_map(|v| v.parse().ok()).collect();
        if f.len() < 4 {
            continue;
        }
        let total: u64 = f.iter().sum();
        let idle_all = f[3] + f.get(4).copied().unwrap_or(0);
        m.insert(
            id,
            CpuTimes {
                busy: total - idle_all,
                total,
            },
        );
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    const KIB: u64 = 1024;

    #[test]
    fn list_ranges() {
        let v = parse_list("0-5,12-17").unwrap();
        assert_eq!(v, vec![0, 1, 2, 3, 4, 5, 12, 13, 14, 15, 16, 17]);
    }

    #[test]
    fn simple_empty_and_spaced_lists() {
        assert_eq!(parse_list("3").unwrap(), vec![3]);
        assert_eq!(parse_list("").unwrap(), Vec::<u32>::new());
        assert_eq!(parse_list("\n").unwrap(), Vec::<u32>::new());
        assert_eq!(parse_list("0,2\n").unwrap(), vec![0, 2]);
    }

    #[test]
    fn invalid_lists() {
        assert!(parse_list("0-").is_err());
        assert!(parse_list("a").is_err());
        assert!(parse_list("5-2").is_err());
    }

    const MEMINFO: &str = "Node 0 MemTotal:       32768000 kB
Node 0 MemFree:         8000000 kB
Node 0 MemUsed:        24768000 kB
Node 0 Active(file):    3000000 kB
Node 0 Inactive(file):  2000000 kB
Node 0 Dirty:              1000 kB
Node 0 Writeback:           500 kB
Node 0 FilePages:       6000000 kB
Node 0 SReclaimable:     400000 kB
Node 0 HugePages_Total:     0
";

    #[test]
    fn meminfo_in_bytes() {
        let m = parse_meminfo(MEMINFO).unwrap();
        assert_eq!(m["MemTotal"], 32_768_000 * KIB);
        assert_eq!(m["Active(file)"], 3_000_000 * KIB);
        // Lines without "kB" (counters) are kept as they are.
        assert_eq!(m["HugePages_Total"], 0);
    }

    #[test]
    fn meminfo_to_node_memory() {
        let m = parse_meminfo(MEMINFO).unwrap();
        let n = memory_from_meminfo(&m).unwrap();
        assert_eq!(n.total, Some(32_768_000 * KIB));
        assert_eq!(n.free, Some(8_000_000 * KIB));
        assert_eq!(n.cached, Some(5_000_000 * KIB));
        assert_eq!(n.modified, Some(1_500 * KIB));
        assert_eq!(
            n.available,
            (8_000_000 + 3_000_000 + 2_000_000 + 400_000) * KIB
        );
    }

    #[test]
    fn available_is_capped_at_the_total() {
        let mut m = HashMap::new();
        m.insert("MemTotal".into(), 100);
        m.insert("MemFree".into(), 90);
        m.insert("Active(file)".into(), 50);
        let n = memory_from_meminfo(&m).unwrap();
        assert_eq!(n.available, 100);
    }

    #[test]
    fn whole_system_uses_what_the_kernel_calls_available() {
        let text = "MemTotal: 1000 kB\nMemFree: 100 kB\nMemAvailable: 700 kB\nCached: 900 kB\n";
        let n = memory_from_meminfo(&parse_meminfo(text).unwrap()).unwrap();
        assert_eq!((n.available, n.free), (700 * KIB, Some(100 * KIB)));
    }

    #[test]
    fn numa_maps_adds_up_own_pages_per_node() {
        let maps = "5591 default file=/usr/bin/game mapped=30 N0=30 kernelpagesize_kB=4
7f01 default anon=6 dirty=6 N0=4 N1=2 kernelpagesize_kB=4
7f02 default heap anon=1 dirty=1 N1=1 kernelpagesize_kB=2048
";
        assert_eq!(
            parse_numa_maps(maps),
            BTreeMap::from([(0, 4 * 4 * KIB), (1, (2 * 4 + 2048) * KIB)])
        );
        assert!(parse_numa_maps("").is_empty());
    }

    #[test]
    fn meminfo_without_total_is_an_error() {
        assert!(memory_from_meminfo(&HashMap::new()).is_err());
    }

    #[test]
    fn distances() {
        assert_eq!(parse_distance("10 20\n").unwrap(), vec![10, 20]);
        assert!(parse_distance("10 x").is_err());
    }

    #[test]
    fn full_numastat() {
        let s = "numa_hit 1000\nnuma_miss 20\nnuma_foreign 5\ninterleave_hit 7\nlocal_node 990\nother_node 30\n";
        let n = parse_numastat(s).unwrap();
        assert_eq!(
            n,
            RawNumaStat {
                hit: 1000,
                miss: 20,
                foreign: 5,
                local: 990,
                other: 30
            }
        );
    }

    #[test]
    fn proc_stat_with_a_missing_cpu() {
        let s = "cpu  10 0 10 100 0 0 0 0 0 0
cpu0 1 2 3 40 4 1 1 1 7 0
cpu2 10 0 10 70 10 0 0 0 0 0
intr 12345
";
        let m = parse_proc_stat(s);
        assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![0, 2]);
        // total = user..steal (8 fields) = 1+2+3+40+4+1+1+1 = 53; idle_all = 40+4 = 44
        assert_eq!(m[&0], CpuTimes { busy: 9, total: 53 });
        assert_eq!(
            m[&2],
            CpuTimes {
                busy: 20,
                total: 100
            }
        );
    }
}
