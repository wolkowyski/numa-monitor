//! Smoke test of the real Windows provider (runs on the CI runner and on any Windows PC).
#![cfg(windows)]

use numa_monitor::model::{MemoryInfo, MemorySource};
use numa_monitor::provider::win::WindowsProvider;
use numa_monitor::provider::NumaProvider;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{GetActiveProcessorCount, ALL_PROCESSOR_GROUPS};

#[test]
fn windows_real_smoke() {
    let mut p = WindowsProvider::new().expect("WindowsProvider::new");
    let t = p.topology().unwrap();
    println!("{t:#?}");
    assert!(!t.nodes.is_empty());
    // The threads spread over the nodes have to be all the ones Windows has active.
    let cpus: usize = t.nodes.iter().map(|n| n.cpus.len()).sum();
    let active = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    assert_eq!(cpus as u32, active, "threads by node against active ones");
    assert!(cpus > 0);

    p.sample().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let s = p.sample().unwrap();
    println!("{s:#?}");
    assert!(s.cpus.iter().any(|c| c.usage_pct.is_some()), "no CPU use");

    let mut ms = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut ms) }.unwrap();
    let total: u64 = s.nodes.iter().filter_map(|n| n.mem.total).sum();
    let phys = ms.ullTotalPhys as f64;
    assert!(
        (total as f64 - phys).abs() / phys < 0.10,
        "sum of the nodes {total}, RAM {}",
        ms.ullTotalPhys
    );

    // RAM modules from SMBIOS: the installed ones add up to the physical RAM
    // (Windows keeps a little, hence the margin).
    let MemoryInfo::Known { modules, source } = &t.memory else {
        panic!("no RAM modules: {:?}", t.memory);
    };
    assert_eq!(*source, MemorySource::Smbios);
    let installed: u64 = modules.iter().filter_map(|m| m.size).sum();
    assert!(installed > 0, "{modules:#?}");
    assert!(
        (installed as f64 - phys).abs() / phys < 0.10,
        "modules {installed}, RAM {}",
        ms.ullTotalPhys
    );
}

/// Puts memory on the last node by hand and looks for it with the scan.
#[test]
fn scan_finds_the_memory_of_this_program_on_its_node() {
    use windows::Win32::System::Memory::{
        VirtualAllocExNuma, VirtualFree, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
    };
    use windows::Win32::System::Threading::GetCurrentProcess;
    const SIZE: usize = 64 << 20;

    let nodes = WindowsProvider::new().unwrap().topology().unwrap().nodes;
    let node = nodes.iter().rfind(|n| n.has_memory).unwrap().id;
    let name = std::env::current_exe().unwrap();
    let name = name.file_stem().unwrap().to_str().unwrap().to_string();
    let on_node = || {
        let scan = numa_monitor::provider::win::scan().unwrap();
        let me = scan.programs.iter().find(|p| p.name == name);
        me.expect("this program is in the scan").on(node)
    };

    let before = on_node();
    let block = unsafe {
        VirtualAllocExNuma(
            GetCurrentProcess(),
            None,
            SIZE,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE.0,
            node,
        )
    };
    assert!(!block.is_null());
    // Memory only takes up a page when something is written to it.
    unsafe { std::ptr::write_bytes(block.cast::<u8>(), 1, SIZE) };
    let grown = on_node().saturating_sub(before);
    unsafe { VirtualFree(block, 0, MEM_RELEASE) }.unwrap();
    println!("node {node}: +{} MiB", grown >> 20);
    assert!(
        grown.abs_diff(SIZE as u64) < 8 << 20,
        "node {node}: +{grown} bytes"
    );
}
