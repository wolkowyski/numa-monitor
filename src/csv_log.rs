//! Grabación de sesiones en CSV para comparar configuraciones (NUMA Enabled vs Disabled).

use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::model::{Sample, Topology};

pub const HEADER: [&str; 11] = [
    "timestamp",
    "node",
    "mem_total_mb",
    "mem_used_mb",
    "mem_available_mb",
    "cached_mb",
    "free_mb",
    "modified_mb",
    "cpu_avg_pct",
    "numa_hit_s",
    "numa_miss_s",
];

pub struct CsvLogger {
    path: PathBuf,
    writer: csv::Writer<File>,
}

/// Carpeta por defecto: Documentos/NumaMonitor (o la carpeta personal si no hay Documentos).
pub fn default_dir() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("NumaMonitor")
}

impl CsvLogger {
    pub fn create(dir: &Path, now: chrono::DateTime<chrono::Local>) -> Result<Self> {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("no se pudo crear {}", dir.display()))?;
        let path = dir.join(format!("numa-{}.csv", now.format("%Y%m%d-%H%M%S")));
        let file =
            File::create(&path).with_context(|| format!("no se pudo crear {}", path.display()))?;
        let mut writer = csv::Writer::from_writer(file);
        writer.write_record(HEADER)?;
        writer.flush()?;
        Ok(Self { path, writer })
    }

    pub fn write(&mut self, topo: &Topology, s: &Sample) -> Result<()> {
        let mb = |b: u64| format!("{:.1}", b as f64 / (1024.0 * 1024.0));
        let opt_mb = |b: Option<u64>| b.map(mb).unwrap_or_default();
        let ts = s.at.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        for n in &s.nodes {
            let cpu = topo.node(n.node).and_then(|node| s.node_cpu_avg(node));
            let rate = |f: fn(&crate::model::NumaStat) -> f64| {
                n.numastat
                    .as_ref()
                    .map(|ns| format!("{:.1}", f(ns)))
                    .unwrap_or_default()
            };
            self.writer.write_record([
                ts.clone(),
                n.node.to_string(),
                opt_mb(n.mem.total),
                opt_mb(n.mem.used()),
                mb(n.mem.available),
                opt_mb(n.mem.cached),
                opt_mb(n.mem.free),
                opt_mb(n.mem.modified),
                cpu.map(|c| format!("{c:.1}")).unwrap_or_default(),
                rate(|ns| ns.hit),
                rate(|ns| ns.miss),
            ])?;
        }
        self.writer.flush()?;
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::linux::LinuxProvider;
    use crate::provider::NumaProvider;
    use chrono::TimeZone;

    #[test]
    fn carpeta_por_defecto_es_absoluta() {
        // Sin carpeta Documentos (servidores, contenedores) cae en la carpeta personal, no en ".".
        let d = default_dir();
        assert!(d.is_absolute(), "{}", d.display());
        assert!(d.ends_with("NumaMonitor"));
    }

    #[test]
    fn escribe_encabezado_y_una_fila_por_nodo() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("nueva");
        let now = chrono::Local
            .with_ymd_and_hms(2026, 11, 27, 21, 5, 9)
            .unwrap();
        let mut log = CsvLogger::create(&sub, now).unwrap();
        assert_eq!(log.path().file_name().unwrap(), "numa-20261127-210509.csv");

        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/linux/mixed");
        let mut p = LinuxProvider::with_root(root);
        let t = p.topology().unwrap();
        log.write(&t, &p.sample().unwrap()).unwrap();
        log.write(&t, &p.sample().unwrap()).unwrap();

        let text = std::fs::read_to_string(log.path()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], HEADER.join(","));
        assert_eq!(lines.len(), 1 + 2 * 2);
        let f: Vec<&str> = lines[2].split(',').collect();
        assert_eq!(f[1], "1");
        assert_eq!(f[2], "16384.0");
        assert_eq!(f[8], "", "nodo de solo memoria no tiene CPU");
        let first: Vec<&str> = lines[1].split(',').collect();
        assert_eq!(first[9], "", "primera muestra sin numastat");
        let second: Vec<&str> = lines[3].split(',').collect();
        assert_eq!(second[9], "0.0");
        assert!(chrono::DateTime::parse_from_rfc3339(f[0]).is_ok());
    }
}
