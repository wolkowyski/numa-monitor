use std::path::PathBuf;

use numa_monitor::model::{MemoryInfo, MemorySource, MemoryUnavailable};
use numa_monitor::provider::linux::LinuxProvider;
use numa_monitor::provider::NumaProvider;

const GIB: u64 = 1024 * 1024 * 1024;

fn fixture(name: &str) -> LinuxProvider {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/linux")
        .join(name);
    LinuxProvider::with_root(root).unwrap()
}

#[test]
fn mixed_has_a_memory_only_node() {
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
fn mixed_memory_per_node() {
    let mut p = fixture("mixed");
    let s = p.sample().unwrap();
    assert_eq!(s.nodes.len(), 2);
    assert_eq!(s.node(0).unwrap().mem.total, Some(32 * GIB));
    assert_eq!(s.node(1).unwrap().mem.total, Some(16 * GIB));
    assert_eq!(s.cpus.len(), 12);
}

#[test]
fn single_node() {
    let t = fixture("single").topology().unwrap();
    assert_eq!(t.nodes.len(), 1);
    assert_eq!(t.nodes[0].cpus.len(), 8);
}

#[test]
fn server_has_four_nodes() {
    let t = fixture("server").topology().unwrap();
    assert_eq!(t.nodes.len(), 4);
    assert!(t.nodes.iter().all(|n| n.cpus.len() == 8 && n.has_memory));
    assert_eq!(t.nodes[3].cpus[0], 24);
    assert_eq!(t.distances.as_ref().unwrap()[0], vec![10, 21, 21, 21]);
}

#[test]
fn sparse_ids() {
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
fn no_numa_builds_one_node_from_proc() {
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
fn second_sample_without_changes() {
    let mut p = fixture("mixed");
    let s1 = p.sample().unwrap();
    assert!(s1.cpus.iter().all(|c| c.usage_pct.is_none()));
    assert!(s1.nodes.iter().all(|n| n.numastat.is_none()));
    let s2 = p.sample().unwrap();
    // Same counters: no CPU time went by → None, never a false 0.
    assert!(s2.cpus.iter().all(|c| c.usage_pct.is_none()));
    let ns = s2.node(0).unwrap().numastat.as_ref().unwrap();
    assert_eq!(ns.hit, 0.0);
    assert_eq!(ns.miss, 0.0);
}

#[test]
fn offline_cpu_and_unknown_model() {
    let mut p = fixture("offline");
    let t = p.topology().unwrap();
    // Without /proc/cpuinfo the model stays empty (the interface says "Unknown").
    assert_eq!(t.cpu_model, "");
    assert_eq!(t.nodes[0].cpus, vec![0, 1, 2, 3]);
    let s = p.sample().unwrap();
    assert_eq!(
        s.cpus.iter().map(|c| c.cpu).collect::<Vec<_>>(),
        vec![0, 1, 3]
    );
    // The missing CPU does not break the average of the node: there is no data yet.
    assert_eq!(s.node_cpu_avg(&t.nodes[0]), None);
}

#[test]
fn missing_root_is_an_error() {
    assert!(LinuxProvider::with_root(PathBuf::from("/does/not/exist")).is_err());
}

/// A `/proc` with two CPUs and 8 GB, to add nodes to.
fn small_pc() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, "proc/stat", "cpu0 1 0 1 9\ncpu1 1 0 1 9\n");
    write(
        &dir,
        "proc/meminfo",
        "MemTotal: 8000 kB\nMemFree: 4000 kB\n",
    );
    dir
}

fn write(dir: &tempfile::TempDir, rel: &str, text: &str) {
    let path = dir.path().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn add_node(dir: &tempfile::TempDir, id: u32, cpus: &str, total_kb: u32, distances: &str) {
    let node = format!("sys/devices/system/node/node{id}");
    write(dir, &format!("{node}/cpulist"), cpus);
    write(dir, &format!("{node}/distance"), distances);
    write(
        dir,
        &format!("{node}/meminfo"),
        &format!("Node {id} MemTotal: {total_kb} kB\nNode {id} MemFree: 0 kB\n"),
    );
}

#[test]
fn incomplete_sys_falls_back_to_one_node() {
    // The folder without nodes, and then a node that does not say how much memory it has.
    let dir = small_pc();
    std::fs::create_dir_all(dir.path().join("sys/devices/system/node")).unwrap();
    for with_node in [false, true] {
        if with_node {
            write(&dir, "sys/devices/system/node/online", "0\n");
            write(&dir, "sys/devices/system/node/node0/cpulist", "0-1\n");
        }
        let mut p = LinuxProvider::with_root(dir.path().to_path_buf()).unwrap();
        let t = p.topology().unwrap();
        assert_eq!(t.nodes.len(), 1);
        assert_eq!(t.nodes[0].cpus, vec![0, 1]);
        let s = p.sample().unwrap();
        assert_eq!(s.node(0).unwrap().mem.total, Some(8000 * 1024));
    }
}

#[test]
fn online_node_with_nothing_in_it_is_left_out() {
    let dir = small_pc();
    write(&dir, "sys/devices/system/node/online", "0-2\n");
    add_node(&dir, 0, "0", 4000, "10 20 30");
    add_node(&dir, 1, "", 0, "20 10 20");
    add_node(&dir, 2, "1", 4000, "30 20 10");
    let mut p = LinuxProvider::with_root(dir.path().to_path_buf()).unwrap();
    let t = p.topology().unwrap();
    assert_eq!(t.nodes.iter().map(|n| n.id).collect::<Vec<_>>(), vec![0, 2]);
    // The matrix loses the row and the column of the missing node.
    assert_eq!(t.distances, Some(vec![vec![10, 30], vec![30, 10]]));
    assert_eq!(p.sample().unwrap().nodes.len(), 2);
}

#[test]
fn programs_by_node() {
    let dir = small_pc();
    write(&dir, "proc/self/numa_maps", "");
    write(&dir, "proc/7/comm", "game\n");
    write(
        &dir,
        "proc/7/numa_maps",
        "7f01 default anon=3 dirty=3 N0=2 N1=1 kernelpagesize_kB=4\n",
    );
    // Kernel threads have an empty file.
    write(&dir, "proc/2/comm", "kthreadd\n");
    write(&dir, "proc/2/numa_maps", "");
    let scan = numa_monitor::provider::linux::scan(dir.path()).unwrap();
    assert_eq!(scan.programs.len(), 1);
    let game = &scan.programs[0];
    assert_eq!(game.name, "game");
    assert_eq!((game.on(0), game.on(1)), (8192, 4096));

    // A kernel without NUMA support does not have the file at all.
    assert!(numa_monitor::provider::linux::scan(small_pc().path()).is_err());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs a kernel with NUMA support"]
fn real_machine_smoke() {
    let mut p = LinuxProvider::new().unwrap();
    let t = p.topology().unwrap();
    assert!(!t.nodes.is_empty());
    let s = p.sample().unwrap();
    let total: u64 = s.nodes.iter().filter_map(|n| n.mem.total).sum();
    assert!(total > 0);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let s2 = p.sample().unwrap();
    assert!(s2.cpus.iter().any(|c| c.usage_pct.is_some()));
    let scan = numa_monitor::provider::linux::scan(std::path::Path::new("/")).unwrap();
    assert!(!scan.programs.is_empty());
    println!("{t:#?}");
}

/// Copies a fixture tree to a temporary folder, to be able to change it.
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

/// The `mixed` fixture plus the raw DMI table of the reference PC.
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
fn dmi_from_a_fixture() {
    let (dir, _) = mixed_with_dmi();
    let t = LinuxProvider::with_root(dir.path().to_path_buf())
        .unwrap()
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
fn dmi_missing_is_not_supported() {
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
fn dmi_without_permission_needs_root() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    // Root can read it anyway: the test does not apply.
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
        .unwrap()
        .topology()
        .unwrap();
    assert_eq!(
        t.memory,
        MemoryInfo::Unavailable {
            reason: MemoryUnavailable::NeedsRoot
        }
    );
}
