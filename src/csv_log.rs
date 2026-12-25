//! Records sessions to CSV, to compare setups (NUMA enabled against disabled).

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::model::{NumaStat, Sample, Topology};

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

/// Default folder: Documents/NumaMonitor (or the home folder if there is no Documents).
pub fn default_dir() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("NumaMonitor")
}

/// Creates `<stem>.csv`, or `<stem>-2.csv` and so on: a recording never overwrites another.
fn create_new(dir: &Path, stem: &str) -> Result<(PathBuf, File)> {
    let mut path = dir.join(format!("{stem}.csv"));
    let mut n = 1;
    loop {
        match File::create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                n += 1;
                path = dir.join(format!("{stem}-{n}.csv"));
            }
            Err(e) => return Err(e).context(path.display().to_string()),
        }
    }
}

impl CsvLogger {
    pub fn create(dir: &Path, now: chrono::DateTime<chrono::Local>) -> Result<Self> {
        std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
        let (path, file) = create_new(dir, &format!("numa-{}", now.format("%Y%m%d-%H%M%S")))?;
        let mut writer = csv::Writer::from_writer(file);
        writer.write_record(HEADER)?;
        writer.flush()?;
        Ok(Self { path, writer })
    }

    pub fn write(&mut self, topo: &Topology, s: &Sample) -> Result<()> {
        let mb = |b: u64| format!("{:.1}", b as f64 / (1024.0 * 1024.0));
        let opt_mb = |b: Option<u64>| b.map(mb).unwrap_or_default();
        // Milliseconds, because at half a second two samples share the same second.
        let ts = s.at.to_rfc3339_opts(chrono::SecondsFormat::Millis, false);
        for n in &s.nodes {
            let cpu = topo.node(n.node).and_then(|node| s.node_cpu_avg(node));
            let rate = |f: fn(&NumaStat) -> f64| {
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
    fn default_folder_is_absolute() {
        // Without a Documents folder (servers, containers) it falls back to the home folder, not to ".".
        let d = default_dir();
        assert!(d.is_absolute(), "{}", d.display());
        assert!(d.ends_with("NumaMonitor"));
    }

    #[test]
    fn writes_a_header_and_a_row_per_node() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("new");
        let now = chrono::Local
            .with_ymd_and_hms(2026, 11, 27, 21, 5, 9)
            .unwrap();
        let mut log = CsvLogger::create(&sub, now).unwrap();
        assert_eq!(log.path().file_name().unwrap(), "numa-20261127-210509.csv");

        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/linux/mixed");
        let mut p = LinuxProvider::with_root(root).unwrap();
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
        assert_eq!(f[8], "", "a memory-only node has no CPU");
        let first: Vec<&str> = lines[1].split(',').collect();
        assert_eq!(first[9], "", "no numastat in the first sample");
        let second: Vec<&str> = lines[3].split(',').collect();
        assert_eq!(second[9], "0.0");
        assert!(chrono::DateTime::parse_from_rfc3339(f[0]).is_ok());

        // A second recording in the same second keeps the first one.
        let again = CsvLogger::create(&sub, now).unwrap();
        assert_eq!(
            again.path().file_name().unwrap(),
            "numa-20261127-210509-2.csv"
        );
        assert_eq!(std::fs::read_to_string(log.path()).unwrap(), text);
    }
}
