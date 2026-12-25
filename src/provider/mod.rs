//! Data sources: each operating system implements [`NumaProvider`].

pub mod demo;
pub mod linux;
pub mod win;

use crate::model::{Sample, Topology};
use crate::programs::ProgramScan;
use demo::{DemoProfile, DemoProvider};

pub trait NumaProvider: Send {
    /// Nodes, the CPUs of each one and what does not change on this machine.
    fn topology(&self) -> anyhow::Result<Topology>;
    /// One reading. CPU use and rates come from the difference with the previous one,
    /// so the first call gives `None`.
    fn sample(&mut self) -> anyhow::Result<Sample>;
}

/// The provider of this operating system, or the demo if it was asked for.
pub fn create_provider(demo: Option<DemoProfile>) -> anyhow::Result<Box<dyn NumaProvider>> {
    if let Some(profile) = demo {
        return Ok(Box::new(DemoProvider::new(profile, seed())));
    }
    #[cfg(windows)]
    return Ok(Box::new(win::WindowsProvider::new()?));
    #[cfg(not(windows))]
    Ok(Box::new(linux::LinuxProvider::new()?))
}

/// The memory each program has on each node.
pub fn scan_programs(demo: Option<DemoProfile>) -> anyhow::Result<ProgramScan> {
    if let Some(profile) = demo {
        return Ok(demo::programs(profile));
    }
    #[cfg(windows)]
    return win::scan();
    #[cfg(not(windows))]
    linux::scan(std::path::Path::new("/"))
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}
