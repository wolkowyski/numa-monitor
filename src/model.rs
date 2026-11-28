//! Modelo de datos independiente del sistema operativo.
//!
//! Todas las cantidades de memoria están en bytes. Los campos que un sistema no
//! expone son `Option` y la interfaz los oculta: nunca se inventan valores.

use serde::Serialize;

/// Índice global de CPU lógica: `grupo * 64 + bit` en Windows, número de CPU en Linux.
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
    /// Matriz de distancias NUMA (10 = local). Solo Linux.
    pub distances: Option<Vec<Vec<u32>>>,
}

impl Topology {
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NodeMem {
    pub total: Option<u64>,
    pub available: u64,
    /// Caché de archivos (Linux) o lista standby (Windows).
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

/// Estadísticas NUMA de Linux, como tasas por segundo.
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
    pub cpus: Vec<CpuSample>,
}

impl Sample {
    /// Promedio de uso de las CPUs del nodo que tienen valor; `None` si el nodo no tiene CPUs.
    pub fn node_cpu_avg(&self, node: &Node) -> Option<f32> {
        let vals: Vec<f32> = self
            .cpus
            .iter()
            .filter(|c| node.cpus.contains(&c.cpu))
            .filter_map(|c| c.usage_pct)
            .collect();
        if vals.is_empty() {
            None
        } else {
            Some(vals.iter().sum::<f32>() / vals.len() as f32)
        }
    }

    pub fn node(&self, id: u32) -> Option<&NodeSample> {
        self.nodes.iter().find(|n| n.node == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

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
    fn used_pct_basico() {
        let m = mem(Some(32 * GIB), 8 * GIB);
        assert_eq!(m.used(), Some(24 * GIB));
        assert_eq!(m.used_pct(), Some(75.0));
    }

    #[test]
    fn used_none_sin_total() {
        let m = mem(None, 8 * GIB);
        assert_eq!(m.used(), None);
        assert_eq!(m.used_pct(), None);
    }

    #[test]
    fn used_satura_si_available_mayor() {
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
    fn node_cpu_avg_ignora_none() {
        let s = sample_with(&[(0, Some(10.0)), (1, None), (2, Some(30.0)), (3, Some(99.0))]);
        let n = Node {
            id: 0,
            cpus: vec![0, 1, 2],
            has_memory: true,
        };
        assert_eq!(s.node_cpu_avg(&n), Some(20.0));
    }

    #[test]
    fn node_cpu_avg_none_si_sin_cpus() {
        let s = sample_with(&[(0, Some(10.0))]);
        let n = Node {
            id: 1,
            cpus: vec![],
            has_memory: true,
        };
        assert_eq!(s.node_cpu_avg(&n), None);
    }

    #[test]
    fn used_pct_total_cero_es_none() {
        let m = mem(Some(0), 0);
        assert_eq!(m.used_pct(), None);
    }
}
