use std::path::PathBuf;

use numa_monitor::model::{MemoryInfo, MemorySource, MemoryUnavailable};
use numa_monitor::provider::linux::LinuxProvider;
use numa_monitor::provider::NumaProvider;

const GIB: u64 = 1024 * 1024 * 1024;

fn fixture(name: &str) -> LinuxProvider {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/linux")
        .join(name);
    LinuxProvider::with_root(root)
}

#[test]
fn mixed_tiene_nodo_de_solo_memoria() {
    let t = fixture("mixed").topology().unwrap();
    assert_eq!(t.nodes.len(), 2);
    assert_eq!(t.nodes[0].cpus, (0..12).collect::<Vec<_>>());
    assert!(t.nodes[0].has_memory);
    assert_eq!(t.nodes[1].id, 1);
    assert!(t.nodes[1].cpus.is_empty());
    assert!(t.nodes[1].has_memory);
    assert_eq!(t.distances, Some(vec![vec![10, 12], vec![12, 10]]));
    assert_eq!(t.logical_cpus, 12);
    assert_eq!(t.cpu_model, "AMD Ryzen 5 7600 6-Core Processor");
    assert!(t.os.starts_with("Linux"));
}

#[test]
fn mixed_memoria_por_nodo() {
    let mut p = fixture("mixed");
    let s = p.sample().unwrap();
    assert_eq!(s.nodes.len(), 2);
    assert_eq!(s.node(0).unwrap().mem.total, Some(32 * GIB));
    assert_eq!(s.node(1).unwrap().mem.total, Some(16 * GIB));
    assert_eq!(s.cpus.len(), 12);
}

#[test]
fn single_un_nodo() {
    let t = fixture("single").topology().unwrap();
    assert_eq!(t.nodes.len(), 1);
    assert_eq!(t.nodes[0].cpus.len(), 8);
}

#[test]
fn server_cuatro_nodos() {
    let t = fixture("server").topology().unwrap();
    assert_eq!(t.nodes.len(), 4);
    assert!(t.nodes.iter().all(|n| n.cpus.len() == 8 && n.has_memory));
    assert_eq!(t.nodes[3].cpus[0], 24);
    assert_eq!(t.distances.as_ref().unwrap()[0], vec![10, 21, 21, 21]);
}

#[test]
fn sparse_ids_no_contiguos() {
    let mut p = fixture("sparse");
    let t = p.topology().unwrap();
    assert_eq!(t.nodes.iter().map(|n| n.id).collect::<Vec<_>>(), vec![0, 2]);
    let s = p.sample().unwrap();
    assert_eq!(
        s.nodes.iter().map(|n| n.node).collect::<Vec<_>>(),
        vec![0, 2]
    );
}

#[test]
fn nonuma_arma_un_nodo_desde_proc() {
    let mut p = fixture("nonuma");
    let t = p.topology().unwrap();
    assert_eq!(t.nodes.len(), 1);
    assert_eq!(t.nodes[0].cpus, vec![0, 1, 2, 3]);
    assert_eq!(t.distances, None);
    let s = p.sample().unwrap();
    let m = &s.node(0).unwrap().mem;
    assert_eq!(m.total, Some(8 * GIB));
    assert_eq!(m.available, 6 * GIB);
    assert!(s.nodes[0].numastat.is_none());
}

#[test]
fn segunda_muestra_sin_cambios() {
    let mut p = fixture("mixed");
    let s1 = p.sample().unwrap();
    assert!(s1.cpus.iter().all(|c| c.usage_pct.is_none()));
    assert!(s1.nodes.iter().all(|n| n.numastat.is_none()));
    let s2 = p.sample().unwrap();
    // Contadores iguales: no pasó tiempo de CPU → None, nunca 0 falso.
    assert!(s2.cpus.iter().all(|c| c.usage_pct.is_none()));
    let ns = s2.node(0).unwrap().numastat.as_ref().unwrap();
    assert_eq!(ns.hit, 0.0);
    assert_eq!(ns.miss, 0.0);
}

#[test]
fn cpu_offline_y_modelo_desconocido() {
    let mut p = fixture("offline");
    let t = p.topology().unwrap();
    // Sin /proc/cpuinfo el modelo queda vacío (la interfaz muestra "Desconocido"/"Unknown").
    assert_eq!(t.cpu_model, "");
    assert_eq!(t.nodes[0].cpus, vec![0, 1, 2, 3]);
    let s = p.sample().unwrap();
    assert_eq!(
        s.cpus.iter().map(|c| c.cpu).collect::<Vec<_>>(),
        vec![0, 1, 3]
    );
    // El promedio del nodo no se rompe por la CPU que falta: todavía no hay datos.
    assert_eq!(s.node_cpu_avg(&t.nodes[0]), None);
}

#[test]
fn raiz_inexistente_es_error() {
    let mut p = LinuxProvider::with_root(PathBuf::from("/no/existe/numa"));
    assert!(p.topology().is_err());
    assert!(p.sample().is_err());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn real_machine_smoke() {
    let mut p = LinuxProvider::new();
    let t = p.topology().unwrap();
    assert!(!t.nodes.is_empty());
    let s = p.sample().unwrap();
    let total: u64 = s.nodes.iter().filter_map(|n| n.mem.total).sum();
    assert!(total > 0);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let s2 = p.sample().unwrap();
    assert!(s2.cpus.iter().any(|c| c.usage_pct.is_some()));
    println!("{t:#?}");
}

/// Copia un árbol de fixtures a un directorio temporal para poder modificarlo.
fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &dest);
        } else {
            std::fs::copy(entry.path(), dest).unwrap();
        }
    }
}

/// El fixture `mixed` más la tabla DMI cruda de la PC de referencia.
fn mixed_with_dmi() -> (tempfile::TempDir, PathBuf) {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dir = tempfile::tempdir().unwrap();
    copy_tree(&base.join("linux/mixed"), dir.path());
    let dmi = dir.path().join("sys/firmware/dmi/tables/DMI");
    std::fs::create_dir_all(dmi.parent().unwrap()).unwrap();
    std::fs::copy(base.join("smbios/ryzen-mixed-type17.bin"), &dmi).unwrap();
    (dir, dmi)
}

#[test]
fn dmi_desde_fixture() {
    let (dir, _) = mixed_with_dmi();
    let t = LinuxProvider::with_root(dir.path().to_path_buf())
        .topology()
        .unwrap();
    let MemoryInfo::Known { source, .. } = &t.memory else {
        panic!("{:?}", t.memory);
    };
    assert_eq!(*source, MemorySource::Smbios);
    let sizes: Vec<u64> = t.memory.installed().iter().filter_map(|m| m.size).collect();
    assert_eq!(sizes, vec![16 * GIB, 32 * GIB]);
}

#[test]
fn dmi_ausente_not_supported() {
    let t = fixture("mixed").topology().unwrap();
    assert_eq!(
        t.memory,
        MemoryInfo::Unavailable {
            reason: MemoryUnavailable::NotSupported
        }
    );
}

#[cfg(unix)]
#[test]
fn dmi_sin_permiso_needs_root() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    // Como root se puede leer igual: el test no aplica.
    if std::fs::metadata("/proc/self")
        .map(|m| m.uid())
        .unwrap_or(0)
        == 0
    {
        return;
    }
    let (dir, dmi) = mixed_with_dmi();
    std::fs::set_permissions(&dmi, std::fs::Permissions::from_mode(0o000)).unwrap();
    let t = LinuxProvider::with_root(dir.path().to_path_buf())
        .topology()
        .unwrap();
    assert_eq!(
        t.memory,
        MemoryInfo::Unavailable {
            reason: MemoryUnavailable::NeedsRoot
        }
    );
}
