//! Private memory of each process by node, from `/proc/<pid>/numa_maps`.
//! Without root it reaches the processes of the current user.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result};

use super::parse::parse_numa_maps;
use crate::programs::ProgramScan;

/// Reads `<root>/proc` (the tests point to a fake tree).
pub fn scan(root: &Path) -> Result<ProgramScan> {
    let proc = root.join("proc");
    // Kernels without NUMA support do not have the file for any process.
    let own = proc.join("self/numa_maps");
    fs::metadata(&own).with_context(|| own.display().to_string())?;

    let mut found = Vec::new();
    let mut unreadable = 0;
    for entry in fs::read_dir(&proc)?.flatten() {
        let is_process = entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        if !is_process {
            continue;
        }
        let dir = entry.path();
        match fs::read_to_string(dir.join("numa_maps")) {
            Ok(maps) => {
                let name = fs::read_to_string(dir.join("comm")).unwrap_or_default();
                found.push((name.trim().to_string(), parse_numa_maps(&maps)));
            }
            Err(e) if e.kind() == ErrorKind::PermissionDenied => unreadable += 1,
            // The process ended in the meantime.
            Err(_) => {}
        }
    }
    Ok(ProgramScan::new(found, unreadable))
}
