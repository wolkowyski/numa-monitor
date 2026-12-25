//! Simulated provider (`--demo`): to try the interface without NUMA hardware, take
//! screenshots and test. Values drift smoothly (random walk) and repeat with the
//! same seed.

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Instant;

use crate::model::{
    CpuSample, MemoryInfo, MemoryModule, MemorySource, Node, NodeMem, NodeSample, NumaStat, Sample,
    Topology, GIB,
};
use crate::programs::ProgramScan;
use crate::provider::NumaProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoProfile {
    /// PC with mixed RAM (32 + 16 GB): node 1 is memory-only.
    Mixed,
    /// No NUMA: a single node.
    Single,
    /// Server with 4 nodes, all with CPUs.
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

/// xorshift64* generator: enough for demo data, no dependency needed.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// Number in [0, 1).
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Value that wanders inside [lo, hi] and bounces off the edges.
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
        // Small margin so rounding never touches the edges.
        let m = span * 0.001;
        self.v = self.v.clamp(self.lo + m, self.hi - m);
        self.v
    }
}

/// What the mixed profile acts out, over and over: a quiet desktop, a game that opens and
/// fills node 0, the rest spilling into node 1, and the game closing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Scene {
    /// How much of the game is loaded, from 0 to 1.
    game: f64,
    /// How much of what does not fit is already on node 1, from 0 to 1.
    spill: f64,
}

impl Scene {
    const SECONDS: f64 = 60.0;
    const QUIET: Self = Self {
        game: 0.0,
        spill: 0.0,
    };

    fn at(secs: f64) -> Self {
        let t = secs % Self::SECONDS;
        let ramp = |from: f64, to: f64| ((t - from) / (to - from)).clamp(0.0, 1.0);
        let closing = 1.0 - ramp(44.0, 47.0);
        Self {
            game: ramp(10.0, 22.0).min(closing),
            spill: ramp(20.0, 28.0).min(closing),
        }
    }

    /// The scene right now, the same one for the nodes and for the programs.
    fn now(profile: DemoProfile) -> Self {
        static START: OnceLock<Instant> = OnceLock::new();
        Self::of(
            profile,
            START.get_or_init(Instant::now).elapsed().as_secs_f64(),
        )
    }

    /// Only the mixed profile has a game: in the others there is no slow node to show.
    fn of(profile: DemoProfile, secs: f64) -> Self {
        match profile {
            DemoProfile::Mixed => Self::at(secs),
            DemoProfile::Single | DemoProfile::Server => Self::QUIET,
        }
    }
}

struct NodeSpec {
    cpus: Vec<u32>,
    gib: u64,
    mem: Walk,
}

/// A DDR5 demo module; `gib == 0` is an empty slot.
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

/// Modules that agree with the nodes of each profile.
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
        // (CPUs, GiB, lowest and highest use of RAM in %)
        let layout: Vec<(Vec<u32>, u64, f64, f64)> = match profile {
            DemoProfile::Mixed => {
                vec![((0..12).collect(), 32, 50.0, 54.0), (vec![], 16, 2.0, 4.0)]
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
        let cpu = (0..ncpu).map(|_| Walk::new(2.0, 40.0, &mut rng)).collect();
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
        Ok(self.sample_in(Scene::now(self.profile)))
    }
}

impl DemoProvider {
    fn sample_in(&mut self, scene: Scene) -> Sample {
        let rng = &mut self.rng;
        // Memory that did not fit on its node, in pages per second: it comes out of one
        // node (foreign) and into the next one (miss).
        let moved: Vec<f64> = (0..self.nodes.len())
            .map(|_| 40.0 * rng.next_f64() + 2_600.0 * scene.spill * rng.next_f64())
            .collect();
        let mut nodes = Vec::with_capacity(self.nodes.len());
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let memory_only = n.cpus.is_empty();
            let total = n.gib * GIB;
            let extra = if memory_only {
                21.0 * scene.spill
            } else {
                41.0 * scene.game
            };
            let used = (total as f64 * (n.mem.step(rng) + extra) / 100.0) as u64;
            let available = total - used;
            let cached = (available as f64 * (0.55 + 0.05 * rng.next_f64())) as u64;
            let miss = if i == 0 { 0.0 } else { moved[i] };
            let hit = if memory_only { 60.0 } else { 15_000.0 } * (0.8 + 0.4 * rng.next_f64());
            // Every page of a node without CPUs is used from another node.
            let other = if memory_only {
                hit + miss
            } else {
                miss + 80.0 * rng.next_f64()
            };
            nodes.push(NodeSample {
                node: i as u32,
                mem: NodeMem {
                    total: Some(total),
                    available,
                    cached: Some(cached),
                    free: Some(available - cached),
                    modified: Some((total as f64 * 0.002 * rng.next_f64()) as u64),
                },
                numastat: Some(NumaStat {
                    hit,
                    miss,
                    foreign: moved.get(i + 1).copied().unwrap_or(0.0),
                    local: hit + miss - other,
                    other,
                }),
            });
        }
        let cpus = self
            .cpu
            .iter_mut()
            .enumerate()
            .map(|(i, w)| CpuSample {
                cpu: i as u32,
                usage_pct: Some((w.step(rng) + 45.0 * scene.game) as f32),
            })
            .collect();
        Sample {
            at: chrono::Local::now(),
            nodes,
            cpus,
        }
    }
}

/// Made-up programs that agree with what the nodes show at this moment.
pub fn programs(profile: DemoProfile) -> ProgramScan {
    programs_in(profile, Scene::now(profile))
}

fn programs_in(profile: DemoProfile, scene: Scene) -> ProgramScan {
    let gib = |v: f64| (v * GIB as f64) as u64;
    // (name, processes, GiB on each node)
    let list: Vec<(&str, u32, Vec<f64>)> = match profile {
        DemoProfile::Server => vec![
            ("database", 4, vec![14.2, 13.8, 1.1, 0.6]),
            ("web-server", 32, vec![2.4, 2.6, 9.8, 2.2]),
            ("cache", 2, vec![0.2, 0.1, 6.3, 6.1]),
            ("backup", 1, vec![0.1, 0.0, 0.4, 5.2]),
        ],
        DemoProfile::Mixed | DemoProfile::Single => vec![
            ("game", 1, vec![12.6 * scene.game, 3.1 * scene.spill]),
            ("browser", 14, vec![5.2, 0.2 * scene.spill]),
            ("code-editor", 6, vec![2.1]),
            ("voice-chat", 5, vec![0.6]),
            ("music", 3, vec![0.4]),
        ],
    };
    let mut processes = Vec::new();
    for (name, count, by_node) in list {
        let by_node: BTreeMap<u32, u64> = (0..)
            .zip(by_node)
            .map(|(node, v)| (node, gib(v / f64::from(count))))
            .filter(|&(_, bytes)| bytes > 0)
            .collect();
        processes.extend((0..count).map(|_| (name.to_string(), by_node.clone())));
    }
    ProgramScan::new(processes, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_has_modules() {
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
        // The modules have to add up to the RAM of the nodes.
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

    fn without_time(s: Sample) -> (Vec<NodeSample>, Vec<CpuSample>) {
        (s.nodes, s.cpus)
    }

    #[test]
    fn same_seed_same_samples() {
        let mut a = DemoProvider::new(DemoProfile::Mixed, 42);
        let mut b = DemoProvider::new(DemoProfile::Mixed, 42);
        for _ in 0..5 {
            assert_eq!(
                without_time(a.sample_in(Scene::QUIET)),
                without_time(b.sample_in(Scene::QUIET))
            );
        }
    }

    #[test]
    fn mixed_topology() {
        let t = DemoProvider::new(DemoProfile::Mixed, 1).topology().unwrap();
        assert_eq!(t.nodes.len(), 2);
        assert_eq!(t.nodes[0].cpus, (0..12).collect::<Vec<_>>());
        assert!(t.nodes[1].cpus.is_empty() && t.nodes[1].has_memory);
        assert_eq!(t.cpu_model, "AMD Ryzen 5 7600 6-Core Processor");
        // Neutral text: it does not depend on the language of the interface.
        assert_eq!(t.os, "Demo");
    }

    #[test]
    fn game_fills_node_0_and_spills_into_node_1() {
        let used = |secs: f64| {
            let s = DemoProvider::new(DemoProfile::Mixed, 7).sample_in(Scene::at(secs));
            let pct = |id| s.node(id).unwrap().mem.used_pct().unwrap();
            (pct(0), pct(1))
        };
        let (quiet, open, spilled, closed) = (used(5.0), used(20.0), used(35.0), used(50.0));
        assert!(quiet.0 < 60.0 && quiet.1 < 5.0, "{quiet:?}");
        assert!(open.0 > 80.0 && open.1 < 5.0, "{open:?}");
        assert!(spilled.0 > 90.0 && spilled.1 > 20.0, "{spilled:?}");
        assert!(closed.0 < 60.0 && closed.1 < 5.0, "{closed:?}");
    }

    #[test]
    fn samples_add_up() {
        for profile in [DemoProfile::Mixed, DemoProfile::Single, DemoProfile::Server] {
            let mut p = DemoProvider::new(profile, 7);
            let topo = p.topology().unwrap();
            for secs in 0..120 {
                let s = p.sample_in(Scene::of(profile, f64::from(secs)));
                for c in &s.cpus {
                    assert!((0.0..=100.0).contains(&c.usage_pct.unwrap()), "{c:?}");
                }
                for n in &s.nodes {
                    let m = &n.mem;
                    assert!(m.available <= m.total.unwrap());
                    assert_eq!(m.cached.unwrap() + m.free.unwrap(), m.available);
                    // As in Linux: every page is a hit or a miss, and local or from another node.
                    let ns = n.numastat.as_ref().unwrap();
                    assert!((ns.hit + ns.miss - ns.local - ns.other).abs() < 1e-6);
                    if topo.node(n.node).unwrap().is_memory_only() {
                        assert_eq!(ns.local, 0.0);
                    }
                }
            }
        }
    }

    #[test]
    fn programs_fit_in_what_the_nodes_have_in_use() {
        for (profile, secs) in [
            (DemoProfile::Mixed, 5.0),
            (DemoProfile::Mixed, 35.0),
            (DemoProfile::Single, 0.0),
            (DemoProfile::Server, 0.0),
        ] {
            let scene = Scene::of(profile, secs);
            let sample = DemoProvider::new(profile, 3).sample_in(scene);
            let scan = programs_in(profile, scene);
            for n in &sample.nodes {
                let programs: u64 = scan.programs.iter().map(|p| p.on(n.node)).sum();
                assert!(
                    programs < n.mem.used().unwrap(),
                    "{profile:?} node {}",
                    n.node
                );
            }
        }
    }

    #[test]
    fn single_and_server() {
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
    fn profiles_by_name() {
        assert_eq!(DemoProfile::parse("server"), Some(DemoProfile::Server));
        assert_eq!(DemoProfile::parse("MIXED"), Some(DemoProfile::Mixed));
        assert_eq!(DemoProfile::parse("single"), Some(DemoProfile::Single));
        assert_eq!(DemoProfile::parse("x"), None);
    }
}
