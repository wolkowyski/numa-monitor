//! Parsers de los archivos de texto de `/sys/devices/system/node` y `/proc`.

use std::collections::{BTreeMap, HashMap};

use anyhow::{bail, Context, Result};

use crate::cpu::CpuTimes;
use crate::model::NodeMem;

/// Lista de Linux tipo `0-5,12-17` (también `3` o vacío).
pub fn parse_list(s: &str) -> Result<Vec<u32>> {
    let mut out = Vec::new();
    for part in s.trim().split(',').filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                let a: u32 = a
                    .parse()
                    .with_context(|| format!("rango inválido: {part}"))?;
                let b: u32 = b
                    .parse()
                    .with_context(|| format!("rango inválido: {part}"))?;
                if b < a {
                    bail!("rango invertido: {part}");
                }
                out.extend(a..=b);
            }
            None => out.push(
                part.parse()
                    .with_context(|| format!("número inválido: {part}"))?,
            ),
        }
    }
    Ok(out)
}

/// `/sys/devices/system/node/nodeN/meminfo` → clave → bytes.
/// Líneas como `Node 0 MemTotal:       32768000 kB`.
pub fn parse_node_meminfo(s: &str) -> Result<HashMap<String, u64>> {
    let mut m = HashMap::new();
    for line in s.lines().filter(|l| !l.trim().is_empty()) {
        let mut it = line.split_whitespace();
        // "Node" "0" "MemTotal:" "32768000" "kB"
        let (Some(_), Some(_), Some(key), Some(val)) = (it.next(), it.next(), it.next(), it.next())
        else {
            bail!("línea de meminfo inválida: {line}");
        };
        let val: u64 = val
            .parse()
            .with_context(|| format!("valor inválido: {line}"))?;
        let mult = if it.next() == Some("kB") { 1024 } else { 1 };
        m.insert(key.trim_end_matches(':').to_string(), val * mult);
    }
    Ok(m)
}

/// Memoria de un nodo a partir de su meminfo.
pub fn node_mem_from_meminfo(m: &HashMap<String, u64>) -> Result<NodeMem> {
    let total = *m.get("MemTotal").context("falta MemTotal")?;
    let get = |k: &str| m.get(k).copied().unwrap_or(0);
    let free = get("MemFree");
    let file = get("Active(file)") + get("Inactive(file)");
    // El meminfo por nodo no trae MemAvailable. Se aproxima como lo que el kernel
    // puede liberar sin swap: memoria libre + caché de archivos + slab reclamable.
    let available = (free + file + get("SReclaimable")).min(total);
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
        .map(|v| {
            v.parse()
                .with_context(|| format!("distancia inválida: {v}"))
        })
        .collect()
}

/// Contadores acumulados de `/sys/devices/system/node/nodeN/numastat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RawNumaStat {
    pub hit: u64,
    pub miss: u64,
    pub foreign: u64,
    pub local: u64,
    pub other: u64,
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
            .with_context(|| format!("numastat inválido: {line}"))?;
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

/// Líneas `cpuN` de `/proc/stat` → tiempos por CPU.
pub fn parse_proc_stat(s: &str) -> BTreeMap<u32, CpuTimes> {
    let mut m = BTreeMap::new();
    for line in s.lines() {
        let mut it = line.split_whitespace();
        let Some(id) = it.next().and_then(|c| c.strip_prefix("cpu")) else {
            continue;
        };
        let Ok(id) = id.parse::<u32>() else { continue }; // la línea "cpu" agregada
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
    fn lista_rangos() {
        let v = parse_list("0-5,12-17").unwrap();
        assert_eq!(v, vec![0, 1, 2, 3, 4, 5, 12, 13, 14, 15, 16, 17]);
    }

    #[test]
    fn lista_simple_vacia_y_espacios() {
        assert_eq!(parse_list("3").unwrap(), vec![3]);
        assert_eq!(parse_list("").unwrap(), Vec::<u32>::new());
        assert_eq!(parse_list("\n").unwrap(), Vec::<u32>::new());
        assert_eq!(parse_list("0,2\n").unwrap(), vec![0, 2]);
    }

    #[test]
    fn lista_invalida() {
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
    fn meminfo_en_bytes() {
        let m = parse_node_meminfo(MEMINFO).unwrap();
        assert_eq!(m["MemTotal"], 32_768_000 * KIB);
        assert_eq!(m["Active(file)"], 3_000_000 * KIB);
        // Líneas sin "kB" (contadores) se guardan tal cual.
        assert_eq!(m["HugePages_Total"], 0);
    }

    #[test]
    fn meminfo_a_nodemem() {
        let m = parse_node_meminfo(MEMINFO).unwrap();
        let n = node_mem_from_meminfo(&m).unwrap();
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
    fn meminfo_disponible_acotado_al_total() {
        let mut m = HashMap::new();
        m.insert("MemTotal".into(), 100);
        m.insert("MemFree".into(), 90);
        m.insert("Active(file)".into(), 50);
        let n = node_mem_from_meminfo(&m).unwrap();
        assert_eq!(n.available, 100);
    }

    #[test]
    fn meminfo_sin_total_es_error() {
        assert!(node_mem_from_meminfo(&HashMap::new()).is_err());
    }

    #[test]
    fn distancias() {
        assert_eq!(parse_distance("10 20\n").unwrap(), vec![10, 20]);
        assert!(parse_distance("10 x").is_err());
    }

    #[test]
    fn numastat_completo() {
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
    fn proc_stat_por_cpu_con_huecos() {
        let s = "cpu  10 0 10 100 0 0 0 0 0 0
cpu0 1 2 3 40 4 1 1 1 7 0
cpu2 10 0 10 70 10 0 0 0 0 0
intr 12345
";
        let m = parse_proc_stat(s);
        assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![0, 2]);
        // total = user..steal (8 campos) = 1+2+3+40+4+1+1+1 = 53; idle_all = 40+4 = 44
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
