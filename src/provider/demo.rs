//! Proveedor simulado (`--demo`): sirve para probar la interfaz sin hardware NUMA,
//! sacar capturas y testear. Los valores se mueven suave (random walk) y son
//! reproducibles con la misma semilla.

use crate::model::{
    CpuSample, MemoryInfo, MemoryModule, MemorySource, Node, NodeMem, NodeSample, NumaStat, Sample,
    Topology,
};
use crate::provider::NumaProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoProfile {
    /// PC con RAM mezclada (32 + 16 GB): nodo 1 de solo memoria.
    Mixed,
    /// Sin NUMA: un solo nodo.
    Single,
    /// Servidor de 4 nodos con CPUs.
    Server,
}

impl DemoProfile {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "mixed" => Some(Self::Mixed),
            "single" => Some(Self::Single),
            "server" => Some(Self::Server),
            _ => None,
        }
    }
}

const GIB: u64 = 1024 * 1024 * 1024;

/// PRNG xorshift64*: suficiente para datos de demo, sin dependencias.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// Número en [0, 1).
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Valor que camina al azar dentro de [lo, hi], rebotando en los bordes.
struct Walk {
    v: f64,
    lo: f64,
    hi: f64,
}

impl Walk {
    fn new(lo: f64, hi: f64, rng: &mut Rng) -> Self {
        Self {
            v: lo + (hi - lo) * (0.3 + 0.4 * rng.next_f64()),
            lo,
            hi,
        }
    }

    fn step(&mut self, rng: &mut Rng) -> f64 {
        let span = self.hi - self.lo;
        self.v += (rng.next_f64() - 0.5) * span * 0.15;
        if self.v < self.lo {
            self.v = 2.0 * self.lo - self.v;
        }
        if self.v > self.hi {
            self.v = 2.0 * self.hi - self.v;
        }
        // Margen chico para no tocar los bordes por redondeo.
        let m = span * 0.001;
        self.v = self.v.clamp(self.lo + m, self.hi - m);
        self.v
    }
}

struct NodeSpec {
    cpus: Vec<u32>,
    gib: u64,
    mem: Walk,
}

/// Un módulo DDR5 de demo; `gib == 0` es un slot vacío.
fn demo_module(bank: &str, slot: &str, gib: u64) -> MemoryModule {
    let installed = gib > 0;
    MemoryModule {
        device_locator: slot.into(),
        bank_locator: bank.into(),
        size: installed.then_some(gib * GIB),
        size_unknown: false,
        mem_type: installed.then(|| "DDR5".into()),
        speed_mts: installed.then_some(6000),
        configured_mts: installed.then_some(6000),
        manufacturer: installed.then(|| "Demo".into()),
        part_number: installed.then(|| format!("DEMO-{gib}")),
    }
}

/// Módulos coherentes con los nodos de cada perfil.
fn demo_memory(profile: DemoProfile) -> MemoryInfo {
    let modules = match profile {
        DemoProfile::Mixed => vec![
            demo_module("P0 CHANNEL A", "DIMM 0", 0),
            demo_module("P0 CHANNEL A", "DIMM 1", 16),
            demo_module("P0 CHANNEL B", "DIMM 0", 0),
            demo_module("P0 CHANNEL B", "DIMM 1", 32),
        ],
        DemoProfile::Single => vec![
            demo_module("P0 CHANNEL A", "DIMM 1", 16),
            demo_module("P0 CHANNEL B", "DIMM 1", 16),
        ],
        DemoProfile::Server => "ABCDEFGH"
            .chars()
            .map(|c| demo_module(&format!("P0 CHANNEL {c}"), "DIMM 0", 32))
            .collect(),
    };
    MemoryInfo::Known {
        modules,
        source: MemorySource::Demo,
    }
}

pub struct DemoProvider {
    profile: DemoProfile,
    rng: Rng,
    nodes: Vec<NodeSpec>,
    cpu: Vec<Walk>,
}

impl DemoProvider {
    pub fn new(profile: DemoProfile, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        // (CPUs, GiB, uso de RAM mínimo y máximo en %)
        let layout: Vec<(Vec<u32>, u64, f64, f64)> = match profile {
            DemoProfile::Mixed => {
                vec![((0..12).collect(), 32, 55.0, 75.0), (vec![], 16, 2.0, 10.0)]
            }
            DemoProfile::Single => vec![((0..12).collect(), 32, 35.0, 60.0)],
            DemoProfile::Server => (0..4u32)
                .map(|i| {
                    (
                        (i * 16..i * 16 + 16).collect(),
                        64,
                        30.0 + i as f64 * 8.0,
                        50.0 + i as f64 * 8.0,
                    )
                })
                .collect(),
        };
        let nodes: Vec<NodeSpec> = layout
            .into_iter()
            .map(|(cpus, gib, lo, hi)| NodeSpec {
                cpus,
                gib,
                mem: Walk::new(lo, hi, &mut rng),
            })
            .collect();
        let ncpu: usize = nodes.iter().map(|n| n.cpus.len()).sum();
        let cpu = (0..ncpu).map(|_| Walk::new(5.0, 60.0, &mut rng)).collect();
        Self {
            profile,
            rng,
            nodes,
            cpu,
        }
    }
}

impl NumaProvider for DemoProvider {
    fn topology(&self) -> anyhow::Result<Topology> {
        let (cpu_model, distances) = match self.profile {
            DemoProfile::Mixed => (
                "AMD Ryzen 5 7600 6-Core Processor",
                Some(vec![vec![10, 12], vec![12, 10]]),
            ),
            DemoProfile::Single => ("AMD Ryzen 5 7600 6-Core Processor", Some(vec![vec![10]])),
            DemoProfile::Server => {
                let d = (0..4u32)
                    .map(|a| {
                        (0..4u32)
                            .map(|b| {
                                if a == b {
                                    10
                                } else if a / 2 == b / 2 {
                                    16
                                } else {
                                    32
                                }
                            })
                            .collect()
                    })
                    .collect();
                ("AMD EPYC 9354 32-Core Processor", Some(d))
            }
        };
        let nodes = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| Node {
                id: i as u32,
                cpus: n.cpus.clone(),
                has_memory: true,
            })
            .collect();
        Ok(Topology {
            os: "Demo".into(),
            cpu_model: cpu_model.into(),
            logical_cpus: self.cpu.len() as u32,
            nodes,
            distances,
            memory: demo_memory(self.profile),
        })
    }

    fn sample(&mut self) -> anyhow::Result<Sample> {
        let rng = &mut self.rng;
        let mut nodes = Vec::with_capacity(self.nodes.len());
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let total = n.gib * GIB;
            let used = (total as f64 * n.mem.step(rng) / 100.0) as u64;
            let available = total - used;
            let cached = (available as f64 * (0.35 + 0.1 * rng.next_f64())) as u64;
            let free = available - cached;
            let modified = (total as f64 * 0.002 * rng.next_f64()) as u64;
            let base = if n.cpus.is_empty() { 300.0 } else { 15_000.0 };
            let numastat = NumaStat {
                hit: base * (0.8 + 0.4 * rng.next_f64()),
                miss: if n.cpus.is_empty() {
                    900.0 * rng.next_f64()
                } else {
                    40.0 * rng.next_f64()
                },
                foreign: 30.0 * rng.next_f64(),
                local: base * (0.75 + 0.4 * rng.next_f64()),
                other: if n.cpus.is_empty() {
                    1_200.0 * rng.next_f64()
                } else {
                    80.0 * rng.next_f64()
                },
            };
            nodes.push(NodeSample {
                node: i as u32,
                mem: NodeMem {
                    total: Some(total),
                    available,
                    cached: Some(cached),
                    free: Some(free),
                    modified: Some(modified),
                },
                numastat: Some(numastat),
            });
        }
        let cpus = self
            .cpu
            .iter_mut()
            .enumerate()
            .map(|(i, w)| CpuSample {
                cpu: i as u32,
                usage_pct: Some(w.step(rng) as f32),
            })
            .collect();
        Ok(Sample {
            at: chrono::Local::now(),
            nodes,
            cpus,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MemoryInfo, MemorySource};

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn demo_trae_modulos() {
        let installed = |profile| {
            let t = DemoProvider::new(profile, 1).topology().unwrap();
            let sizes: Vec<u64> = t.memory.installed().iter().filter_map(|m| m.size).collect();
            assert!(matches!(
                t.memory,
                MemoryInfo::Known {
                    source: MemorySource::Demo,
                    ..
                }
            ));
            sizes
        };
        let mixed = installed(DemoProfile::Mixed);
        assert_eq!(mixed.len(), 2);
        assert_eq!(mixed.iter().sum::<u64>(), 48 * GIB);
        assert_eq!(installed(DemoProfile::Single), vec![16 * GIB, 16 * GIB]);
        assert_eq!(installed(DemoProfile::Server).len(), 8);
        // Los módulos tienen que coincidir con la RAM de los nodos.
        for profile in [DemoProfile::Mixed, DemoProfile::Single, DemoProfile::Server] {
            let mut p = DemoProvider::new(profile, 1);
            let total: u64 = p
                .sample()
                .unwrap()
                .nodes
                .iter()
                .filter_map(|n| n.mem.total)
                .sum();
            assert_eq!(installed(profile).iter().sum::<u64>(), total);
        }
    }

    fn sin_hora(s: Sample) -> (Vec<NodeSample>, Vec<CpuSample>) {
        (s.nodes, s.cpus)
    }

    #[test]
    fn misma_semilla_mismas_muestras() {
        let mut a = DemoProvider::new(DemoProfile::Mixed, 42);
        let mut b = DemoProvider::new(DemoProfile::Mixed, 42);
        for _ in 0..5 {
            assert_eq!(sin_hora(a.sample().unwrap()), sin_hora(b.sample().unwrap()));
        }
    }

    #[test]
    fn mixed_topologia_del_autor() {
        let t = DemoProvider::new(DemoProfile::Mixed, 1).topology().unwrap();
        assert_eq!(t.nodes.len(), 2);
        assert_eq!(t.nodes[0].cpus, (0..12).collect::<Vec<_>>());
        assert!(t.nodes[1].cpus.is_empty() && t.nodes[1].has_memory);
        assert_eq!(t.cpu_model, "AMD Ryzen 5 7600 6-Core Processor");
        // Texto neutral: no depende del idioma de la interfaz.
        assert_eq!(t.os, "Demo");
    }

    #[test]
    fn mixed_respeta_rangos() {
        let mut p = DemoProvider::new(DemoProfile::Mixed, 7);
        for _ in 0..200 {
            let s = p.sample().unwrap();
            let n0 = &s.node(0).unwrap().mem;
            let n1 = &s.node(1).unwrap().mem;
            assert_eq!(n0.total, Some(32 * GIB));
            assert_eq!(n1.total, Some(16 * GIB));
            let (p0, p1) = (n0.used_pct().unwrap(), n1.used_pct().unwrap());
            assert!((55.0..=75.0).contains(&p0), "nodo 0 {p0}");
            assert!((2.0..=10.0).contains(&p1), "nodo 1 {p1}");
            for c in &s.cpus {
                let u = c.usage_pct.unwrap();
                assert!((5.0..=60.0).contains(&u), "cpu {u}");
            }
            for n in &s.nodes {
                assert!(n.mem.available <= n.mem.total.unwrap());
                let parts = n.mem.cached.unwrap() + n.mem.free.unwrap();
                assert!(parts <= n.mem.available);
                assert!(n.numastat.is_some());
            }
        }
    }

    #[test]
    fn single_y_server() {
        let t = DemoProvider::new(DemoProfile::Single, 1)
            .topology()
            .unwrap();
        assert_eq!(t.nodes.len(), 1);
        assert_eq!(t.nodes[0].cpus.len(), 12);
        let t = DemoProvider::new(DemoProfile::Server, 1)
            .topology()
            .unwrap();
        assert_eq!(t.nodes.len(), 4);
        assert!(t.nodes.iter().all(|n| n.cpus.len() == 16));
        assert_eq!(t.logical_cpus, 64);
        let d = t.distances.unwrap();
        assert_eq!(d[0], vec![10, 16, 32, 32]);
        assert_eq!(d[3], vec![32, 32, 16, 10]);
    }

    #[test]
    fn perfiles_por_nombre() {
        assert_eq!(DemoProfile::parse("server"), Some(DemoProfile::Server));
        assert_eq!(DemoProfile::parse("MIXED"), Some(DemoProfile::Mixed));
        assert_eq!(DemoProfile::parse("single"), Some(DemoProfile::Single));
        assert_eq!(DemoProfile::parse("x"), None);
    }
}
