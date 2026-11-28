//! Test de humo del proveedor real de Windows (corre en el runner de CI y en cualquier PC con Windows).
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
    // Los hilos repartidos entre nodos tienen que ser todos los que Windows tiene activos.
    let cpus: usize = t.nodes.iter().map(|n| n.cpus.len()).sum();
    let active = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    assert_eq!(cpus as u32, active, "hilos por nodo vs. activos");
    assert!(cpus > 0);

    p.sample().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let s = p.sample().unwrap();
    println!("{s:#?}");
    assert!(
        s.cpus.iter().any(|c| c.usage_pct.is_some()),
        "sin uso de CPU"
    );

    let mut ms = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut ms) }.unwrap();
    let total: u64 = s.nodes.iter().filter_map(|n| n.mem.total).sum();
    let phys = ms.ullTotalPhys as f64;
    assert!(
        (total as f64 - phys).abs() / phys < 0.10,
        "suma por nodo {total} vs RAM total {}",
        ms.ullTotalPhys
    );

    // Módulos de RAM desde SMBIOS: la suma de los instalados es la RAM física
    // (Windows reserva un poco, por eso el margen).
    let MemoryInfo::Known { modules, source } = &t.memory else {
        panic!("sin módulos de RAM: {:?}", t.memory);
    };
    assert_eq!(*source, MemorySource::Smbios);
    let installed: u64 = modules.iter().filter_map(|m| m.size).sum();
    assert!(installed > 0, "{modules:#?}");
    assert!(
        (installed as f64 - phys).abs() / phys < 0.10,
        "módulos {installed} vs RAM total {}",
        ms.ullTotalPhys
    );
}
