//! Windows provider: kernel32 (topology), PDH (memory per node) and ntdll (use per CPU).
//!
//! The pure functions in this file compile and are tested on any system; what calls
//! the Windows API lives in `imp`, only with `cfg(windows)`.

use crate::model::{Node, NodeMem};

/// PDH counters of memory per node, **in English**: `PdhAddEnglishCounterW` makes
/// them work on a Windows in any language.
pub const COUNTERS: [&str; 5] = [
    r"\NUMA Node Memory(*)\Total MBytes",
    r"\NUMA Node Memory(*)\Available MBytes",
    r"\NUMA Node Memory(*)\Free & Zero Page List MBytes",
    r"\NUMA Node Memory(*)\Standby List MBytes",
    r"\NUMA Node Memory(*)\Modified List MBytes",
];

/// Nodes from what Windows reports. A node exists if it has CPUs **or** available
/// memory: memory-only nodes are missing from the processor APIs, so every id up to
/// `highest_node` is checked.
/// `cpu_masks`: (node, processor group, mask). Global CPU = group * 64 + bit.
pub fn merge_topology(
    highest_node: u32,
    cpu_masks: &[(u32, u16, u64)],
    available: &[(u32, Option<u64>)],
) -> Vec<Node> {
    let mut nodes = Vec::new();
    for id in 0..=highest_node {
        let mut cpus: Vec<u32> = cpu_masks
            .iter()
            .filter(|(n, _, _)| *n == id)
            .flat_map(|&(_, group, mask)| {
                (0..64u32)
                    .filter(move |b| mask & (1u64 << b) != 0)
                    .map(move |b| group as u32 * 64 + b)
            })
            .collect();
        cpus.sort_unstable();
        cpus.dedup();
        let has_memory = available
            .iter()
            .any(|&(n, a)| n == id && a.is_some_and(|b| b > 0));
        if !cpus.is_empty() || has_memory {
            nodes.push(Node {
                id,
                cpus,
                has_memory,
            });
        }
    }
    nodes
}

/// NUMA records of `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` → (node, group, mask).
///
/// They are read by explicit offsets (checked against the structures of the `windows`
/// crate at compile time) to avoid references to structures longer than the record.
/// With `full_groups` (asked for with `RelationNumaNodeEx`, Windows 11 / Server 2022)
/// there are `GroupCount` masks; otherwise (Windows 10, `RelationNumaNode`) only `GroupMask`.
pub fn parse_numa_records(buf: &[u8], full_groups: bool) -> Vec<(u32, u16, u64)> {
    let u16_at = |o: usize| buf.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| {
        buf.get(o..o + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap_or([0; 4])))
    };
    let u64_at = |o: usize| {
        buf.get(o..o + 8)
            .map(|b| u64::from_le_bytes(b.try_into().unwrap_or([0; 8])))
    };
    let mut out = Vec::new();
    let mut off = 0usize;
    while off + rec::MASKS <= buf.len() {
        let (Some(rel), Some(size)) = (u32_at(off + rec::RELATIONSHIP), u32_at(off + rec::SIZE))
        else {
            break;
        };
        let size = size as usize;
        let end = (off + size).min(buf.len());
        if rel == rec::RELATION_NUMA_NODE || rel == rec::RELATION_NUMA_NODE_EX {
            let node = u32_at(off + rec::NODE_NUMBER).unwrap_or(0);
            let declared = if full_groups {
                u16_at(off + rec::GROUP_COUNT).unwrap_or(0).max(1)
            } else {
                1
            };
            for g in 0..declared as usize {
                let o = off + rec::MASKS + g * rec::GROUP_AFFINITY_SIZE;
                if o + rec::GROUP_AFFINITY_SIZE > end {
                    break;
                }
                if let (Some(mask), Some(group)) = (u64_at(o), u16_at(o + rec::AFFINITY_GROUP)) {
                    out.push((node, group, mask));
                }
            }
        }
        if size == 0 {
            break;
        }
        off += size;
    }
    out
}

/// Offsets inside a NUMA record of `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` (x64).
mod rec {
    pub const RELATIONSHIP: usize = 0;
    pub const SIZE: usize = 4;
    /// `NUMA_NODE_RELATIONSHIP` starts at 8.
    pub const NODE_NUMBER: usize = 8;
    pub const GROUP_COUNT: usize = 8 + 22;
    pub const MASKS: usize = 8 + 24;
    pub const GROUP_AFFINITY_SIZE: usize = 16;
    pub const AFFINITY_GROUP: usize = 8;
    pub const RELATION_NUMA_NODE: u32 = 1;
    pub const RELATION_NUMA_NODE_EX: u32 = 6;
}

/// PDH instance name (`"0"`, `"1"`, `"_Total"`) → node id.
pub fn instance_node(name: &str) -> Option<u32> {
    name.trim().parse().ok()
}

/// Values in MB of the counters (same order as [`COUNTERS`]) → memory of the node.
/// `None` if the available one is missing.
pub fn mem_from_counters(values: &[Option<f64>; 5]) -> Option<NodeMem> {
    let mb = |v: Option<f64>| {
        v.filter(|x| x.is_finite() && *x >= 0.0)
            .map(|x| (x * 1024.0 * 1024.0) as u64)
    };
    Some(NodeMem {
        total: mb(values[0]),
        available: mb(values[1])?,
        free: mb(values[2]),
        cached: mb(values[3]),
        modified: mb(values[4]),
    })
}

/// Readable name of the system. Windows 11 still says "Windows 10" in the registry:
/// the build number (≥ 22000) tells them apart.
pub fn os_label(product: &str, display_version: Option<&str>, build: Option<u32>) -> String {
    let mut name = product.trim().to_string();
    if build.is_some_and(|b| b >= 22000) && name.starts_with("Windows 10") {
        name = name.replacen("Windows 10", "Windows 11", 1);
    }
    if let Some(d) = display_version.filter(|d| !d.is_empty()) {
        name = format!("{name} {d}");
    }
    if let Some(b) = build {
        name = format!("{name} (build {b})");
    }
    name
}

#[cfg(windows)]
pub use imp::WindowsProvider;

#[cfg(windows)]
mod imp {
    use std::collections::BTreeMap;

    use anyhow::{bail, Context, Result};
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhOpenQueryW, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W,
        PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    };
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    use windows::Win32::System::SystemInformation::{
        GetLogicalProcessorInformationEx, GetSystemFirmwareTable, RelationNumaNode,
        RelationNumaNodeEx, GROUP_AFFINITY, LOGICAL_PROCESSOR_RELATIONSHIP, NUMA_NODE_RELATIONSHIP,
        RSMB, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
    };
    use windows::Win32::System::Threading::{
        GetActiveProcessorCount, GetActiveProcessorGroupCount, GetNumaAvailableMemoryNodeEx,
        GetNumaHighestNodeNumber,
    };

    use super::{mem_from_counters, merge_topology, os_label, COUNTERS};
    use crate::cpu::{usage_pct, CpuTimes};
    use crate::model::{
        CpuSample, MemoryInfo, MemorySource, MemoryUnavailable, NodeMem, NodeSample, Sample,
        Topology,
    };
    use crate::provider::NumaProvider;
    use crate::smbios::{parse_memory_devices, strip_windows_header};

    /// `SystemProcessorPerformanceInformation` of ntdll (class 8).
    const SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION: u32 = 8;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct ProcessorPerformance {
        idle: i64,
        kernel: i64, // includes the idle time
        user: i64,
        dpc: i64,
        interrupt: i64,
        interrupt_count: u32,
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn NtQuerySystemInformationEx(
            class: u32,
            input: *const core::ffi::c_void,
            input_len: u32,
            info: *mut core::ffi::c_void,
            info_len: u32,
            return_len: *mut u32,
        ) -> i32;
    }

    struct Pdh {
        query: PDH_HQUERY,
        counters: Vec<Option<PDH_HCOUNTER>>,
    }

    impl Pdh {
        fn open() -> Option<Self> {
            unsafe {
                let mut query = PDH_HQUERY::default();
                if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                    return None;
                }
                let counters: Vec<Option<PDH_HCOUNTER>> = COUNTERS
                    .iter()
                    .map(|path| {
                        let mut c = PDH_HCOUNTER::default();
                        (PdhAddEnglishCounterW(query, &HSTRING::from(*path), 0, &mut c) == 0)
                            .then_some(c)
                    })
                    .collect();
                // Useless without the available counter: the kernel32 fallback takes over.
                if counters[1].is_none() {
                    PdhCloseQuery(query);
                    return None;
                }
                PdhCollectQueryData(query);
                Some(Self { query, counters })
            }
        }

        /// Values in MB per node, in the order of [`COUNTERS`].
        fn read(&self) -> Option<BTreeMap<u32, [Option<f64>; 5]>> {
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
            }
            let mut out: BTreeMap<u32, [Option<f64>; 5]> = BTreeMap::new();
            for (i, c) in self.counters.iter().enumerate() {
                let Some(c) = c else { continue };
                for (node, v) in read_array(*c) {
                    out.entry(node).or_default()[i] = Some(v);
                }
            }
            (!out.is_empty()).then_some(out)
        }
    }

    impl Drop for Pdh {
        fn drop(&mut self) {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }

    // The PDH handles are only used from the sampler thread.
    unsafe impl Send for Pdh {}

    fn read_array(counter: PDH_HCOUNTER) -> Vec<(u32, f64)> {
        unsafe {
            let (mut size, mut count) = (0u32, 0u32);
            let r =
                PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            if r != PDH_MORE_DATA || size == 0 {
                return Vec::new();
            }
            // Buffer aligned for the items (the names go at the end of the same buffer).
            let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> =
                Vec::with_capacity(size as usize / item + 1);
            let r = PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut size,
                &mut count,
                Some(buf.as_mut_ptr()),
            );
            if r != 0 {
                return Vec::new();
            }
            let items = std::slice::from_raw_parts(buf.as_ptr(), count as usize);
            items
                .iter()
                .filter(|it| {
                    it.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA
                        || it.FmtValue.CStatus == PDH_CSTATUS_NEW_DATA
                })
                .filter_map(|it| {
                    let name = it.szName.to_string().ok()?;
                    Some((
                        super::instance_node(&name)?,
                        it.FmtValue.Anonymous.doubleValue,
                    ))
                })
                .collect()
        }
    }

    fn highest_node() -> Result<u32> {
        let mut h = 0u32;
        unsafe { GetNumaHighestNodeNumber(&mut h) }.context("GetNumaHighestNodeNumber falló")?;
        Ok(h)
    }

    fn available_bytes(node: u32) -> Option<u64> {
        let mut b = 0u64;
        unsafe { GetNumaAvailableMemoryNodeEx(node as u16, &mut b) }
            .ok()
            .map(|_| b)
    }

    /// (node, group, mask) of each NUMA node with processors.
    /// `RelationNumaNodeEx` (every group mask) exists since build 20348; on Windows 10
    /// it fails and `RelationNumaNode` is used.
    fn numa_masks() -> Result<Vec<(u32, u16, u64)>> {
        for (relation, full_groups) in [(RelationNumaNodeEx, true), (RelationNumaNode, false)] {
            if let Some(buf) = processor_info(relation) {
                return Ok(super::parse_numa_records(&buf, full_groups));
            }
        }
        bail!("GetLogicalProcessorInformationEx no devolvió datos NUMA")
    }

    fn processor_info(relation: LOGICAL_PROCESSOR_RELATIONSHIP) -> Option<Vec<u8>> {
        unsafe {
            let mut len = 0u32;
            let _ = GetLogicalProcessorInformationEx(relation, None, &mut len);
            if len == 0 {
                return None;
            }
            // u64 keeps the buffer aligned to 8.
            let mut buf = vec![0u64; (len as usize).div_ceil(8)];
            let ptr = buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX;
            GetLogicalProcessorInformationEx(relation, Some(ptr), &mut len).ok()?;
            let bytes = std::slice::from_raw_parts(
                buf.as_ptr() as *const u8,
                (len as usize).min(buf.len() * 8),
            );
            Some(bytes.to_vec())
        }
    }

    // The offsets of `super::rec` have to match the real Windows structures.
    const _: () = {
        use std::mem::{offset_of, size_of};
        assert!(offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Size) == super::rec::SIZE);
        assert!(
            offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous)
                == super::rec::NODE_NUMBER
        );
        assert!(offset_of!(NUMA_NODE_RELATIONSHIP, GroupCount) + 8 == super::rec::GROUP_COUNT);
        assert!(offset_of!(NUMA_NODE_RELATIONSHIP, Anonymous) + 8 == super::rec::MASKS);
        assert!(size_of::<GROUP_AFFINITY>() == super::rec::GROUP_AFFINITY_SIZE);
        assert!(offset_of!(GROUP_AFFINITY, Group) == super::rec::AFFINITY_GROUP);
        assert!(RelationNumaNode.0 as u32 == super::rec::RELATION_NUMA_NODE);
        assert!(RelationNumaNodeEx.0 as u32 == super::rec::RELATION_NUMA_NODE_EX);
        assert!(size_of::<ProcessorPerformance>() == 48);
    };

    fn reg_string(key: PCWSTR, value: PCWSTR) -> Option<String> {
        unsafe {
            let mut buf = [0u16; 256];
            let mut size = (buf.len() * 2) as u32;
            let r = RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key,
                value,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut size),
            );
            if r.is_err() {
                return None;
            }
            let n = (size as usize / 2).saturating_sub(1).min(buf.len());
            Some(String::from_utf16_lossy(&buf[..n]).trim().to_string())
        }
    }

    fn os_name() -> String {
        let key = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let product = reg_string(key, w!("ProductName")).unwrap_or_else(|| "Windows".into());
        let display = reg_string(key, w!("DisplayVersion"));
        let build = reg_string(key, w!("CurrentBuild")).and_then(|b| b.parse().ok());
        os_label(&product, display.as_deref(), build)
    }

    fn cpu_name() -> String {
        reg_string(
            w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
            w!("ProcessorNameString"),
        )
        .unwrap_or_default()
    }

    /// Times per global CPU (group * 64 + index), group by group.
    fn cpu_times() -> BTreeMap<u32, CpuTimes> {
        let mut out = BTreeMap::new();
        let groups = unsafe { GetActiveProcessorGroupCount() };
        for g in 0..groups {
            let n = unsafe { GetActiveProcessorCount(g) } as usize;
            if n == 0 {
                continue;
            }
            let mut info = vec![ProcessorPerformance::default(); n];
            let mut ret = 0u32;
            let status = unsafe {
                NtQuerySystemInformationEx(
                    SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION,
                    &g as *const u16 as *const _,
                    std::mem::size_of::<u16>() as u32,
                    info.as_mut_ptr() as *mut _,
                    (n * std::mem::size_of::<ProcessorPerformance>()) as u32,
                    &mut ret,
                )
            };
            if status < 0 {
                continue;
            }
            let got = (ret as usize / std::mem::size_of::<ProcessorPerformance>()).min(n);
            for (i, p) in info.iter().take(got).enumerate() {
                let total = (p.kernel + p.user).max(0) as u64;
                let busy = total.saturating_sub(p.idle.max(0) as u64);
                out.insert(g as u32 * 64 + i as u32, CpuTimes { busy, total });
            }
        }
        out
    }

    /// RAM modules from the SMBIOS table. No administrator rights needed.
    fn memory_info() -> MemoryInfo {
        let error = |msg: &str| MemoryInfo::Unavailable {
            reason: MemoryUnavailable::Error(msg.to_string()),
        };
        // First call: the size; second one: the data.
        let size = unsafe { GetSystemFirmwareTable(RSMB, 0, None) };
        if size == 0 {
            return error("GetSystemFirmwareTable no devolvió la tabla SMBIOS");
        }
        let mut raw = vec![0u8; size as usize];
        let written = unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut raw)) };
        let Some(table) = raw.get(..written as usize).and_then(strip_windows_header) else {
            return error("tabla SMBIOS incompleta");
        };
        let modules = parse_memory_devices(table);
        if modules.is_empty() {
            return error("la tabla SMBIOS no informa módulos de memoria");
        }
        MemoryInfo::Known {
            modules,
            source: MemorySource::Smbios,
        }
    }

    pub struct WindowsProvider {
        pdh: Option<Pdh>,
        prev_cpu: BTreeMap<u32, CpuTimes>,
        node_ids: Vec<u32>,
    }

    impl WindowsProvider {
        pub fn new() -> Result<Self> {
            let mut p = Self {
                pdh: Pdh::open(),
                prev_cpu: BTreeMap::new(),
                node_ids: Vec::new(),
            };
            p.node_ids = p.topology()?.nodes.iter().map(|n| n.id).collect();
            Ok(p)
        }
    }

    impl NumaProvider for WindowsProvider {
        fn topology(&self) -> Result<Topology> {
            let highest = highest_node()?;
            let masks = numa_masks()?;
            let available: Vec<(u32, Option<u64>)> =
                (0..=highest).map(|n| (n, available_bytes(n))).collect();
            let nodes = merge_topology(highest, &masks, &available);
            let logical_cpus = nodes.iter().map(|n| n.cpus.len() as u32).sum();
            Ok(Topology {
                os: os_name(),
                cpu_model: cpu_name(),
                logical_cpus,
                nodes,
                distances: None,
                memory: memory_info(),
            })
        }

        fn sample(&mut self) -> Result<Sample> {
            let times = cpu_times();
            let cpus = times
                .iter()
                .map(|(&cpu, &now)| CpuSample {
                    cpu,
                    usage_pct: self
                        .prev_cpu
                        .get(&cpu)
                        .and_then(|&prev| usage_pct(prev, now)),
                })
                .collect();
            self.prev_cpu = times;

            let counters = self.pdh.as_ref().and_then(|p| p.read());
            let mut nodes = Vec::new();
            for &id in &self.node_ids {
                let from_pdh = counters
                    .as_ref()
                    .and_then(|c| c.get(&id))
                    .and_then(mem_from_counters);
                let mem = match from_pdh {
                    Some(m) => m,
                    None => match available_bytes(id) {
                        Some(a) => NodeMem {
                            total: None,
                            available: a,
                            cached: None,
                            free: None,
                            modified: None,
                        },
                        None => continue,
                    },
                };
                nodes.push(NodeSample {
                    node: id,
                    mem,
                    numastat: None,
                });
            }
            if nodes.is_empty() {
                bail!("no se pudo leer la memoria de ningún nodo");
            }
            Ok(Sample {
                at: chrono::Local::now(),
                nodes,
                cpus,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    /// Builds a NUMA record as GetLogicalProcessorInformationEx returns it.
    fn record(rel: i32, node: u32, group_count: u16, masks: &[(u16, u64)]) -> Vec<u8> {
        let n = masks.len().max(1);
        let size = 32 + 16 * n;
        let mut r = vec![0u8; size];
        r[0..4].copy_from_slice(&rel.to_le_bytes());
        r[4..8].copy_from_slice(&(size as u32).to_le_bytes());
        r[8..12].copy_from_slice(&node.to_le_bytes());
        r[30..32].copy_from_slice(&group_count.to_le_bytes());
        for (i, (g, m)) in masks.iter().enumerate() {
            let o = 32 + 16 * i;
            r[o..o + 8].copy_from_slice(&m.to_le_bytes());
            r[o + 8..o + 10].copy_from_slice(&g.to_le_bytes());
        }
        r
    }

    #[test]
    fn new_format_records_with_groups() {
        // Windows 11: RelationNumaNodeEx (6) with two groups in node 0.
        let mut buf = record(6, 0, 2, &[(0, 0xFFFF_FFFF_FFFF_FFFF), (1, 0b11)]);
        buf.extend(record(6, 1, 0, &[]));
        let r = parse_numa_records(&buf, true);
        assert_eq!(r, vec![(0, 0, u64::MAX), (0, 1, 0b11), (1, 0, 0)]);
    }

    #[test]
    fn windows_10_records_only_groupmask() {
        // Windows 10: RelationNumaNode (1), GroupCount reserved (garbage) → only GroupMask.
        let mut buf = record(1, 0, 0xABCD, &[(0, 0xFFF)]);
        buf.extend(record(1, 1, 0, &[(0, 0)]));
        let r = parse_numa_records(&buf, false);
        assert_eq!(r, vec![(0, 0, 0xFFF), (1, 0, 0)]);
    }

    #[test]
    fn truncated_or_odd_records_do_not_break() {
        assert!(parse_numa_records(&[], true).is_empty());
        assert!(parse_numa_records(&[1, 0, 0], true).is_empty());
        // Size 0 → it stops instead of looping forever.
        let mut r = record(6, 0, 1, &[(0, 1)]);
        r[4..8].copy_from_slice(&0u32.to_le_bytes());
        assert!(parse_numa_records(&r, true).len() <= 1);
        // GroupCount larger than what fits in the record → only what fits.
        let r = record(6, 0, 40, &[(0, 1)]);
        assert_eq!(parse_numa_records(&r, true), vec![(0, 0, 1)]);
        // Other record types (cache = 2) are ignored.
        let r = record(2, 0, 1, &[(0, 1)]);
        assert!(parse_numa_records(&r, true).is_empty());
    }

    #[test]
    fn memory_only_node_shows_up() {
        // Real case: node 0 with 12 threads (0xFFF), node 1 without CPUs but with memory.
        let nodes = merge_topology(
            1,
            &[(0, 0, 0xFFF)],
            &[(0, Some(20 * GIB)), (1, Some(15 * GIB))],
        );
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].cpus, (0..12).collect::<Vec<_>>());
        assert!(nodes[0].has_memory);
        assert_eq!(nodes[1].id, 1);
        assert!(nodes[1].cpus.is_empty());
        assert!(nodes[1].has_memory);
    }

    #[test]
    fn processor_groups() {
        let nodes = merge_topology(0, &[(0, 0, 0b1), (0, 1, 0b11)], &[(0, Some(GIB))]);
        assert_eq!(nodes[0].cpus, vec![0, 64, 65]);
    }

    #[test]
    fn node_without_cpus_or_memory_is_left_out() {
        let nodes = merge_topology(
            2,
            &[(0, 0, 0xF)],
            &[(0, Some(GIB)), (1, None), (2, Some(0))],
        );
        assert_eq!(nodes.iter().map(|n| n.id).collect::<Vec<_>>(), vec![0]);
    }

    #[test]
    fn node_with_cpus_and_no_memory() {
        let nodes = merge_topology(
            1,
            &[(0, 0, 0xF), (1, 0, 0xF0)],
            &[(0, Some(GIB)), (1, None)],
        );
        assert_eq!(nodes.len(), 2);
        assert!(!nodes[1].has_memory);
        assert_eq!(nodes[1].cpus, vec![4, 5, 6, 7]);
    }

    #[test]
    fn counters_are_in_english() {
        for c in COUNTERS {
            assert!(c.is_ascii(), "{c}");
            assert!(c.starts_with(r"\NUMA Node Memory(*)\"), "{c}");
        }
    }

    #[test]
    fn instances() {
        assert_eq!(instance_node("0"), Some(0));
        assert_eq!(instance_node("12"), Some(12));
        assert_eq!(instance_node("_Total"), None);
        assert_eq!(instance_node(""), None);
    }

    #[test]
    fn memory_from_counters() {
        let m = mem_from_counters(&[
            Some(32768.0),
            Some(8192.0),
            Some(1024.0),
            Some(6144.0),
            Some(512.0),
        ])
        .unwrap();
        assert_eq!(m.total, Some(32 * GIB));
        assert_eq!(m.available, 8 * GIB);
        assert_eq!(m.free, Some(GIB));
        assert_eq!(m.cached, Some(6 * GIB));
        assert_eq!(m.modified, Some(GIB / 2));
        let m = mem_from_counters(&[None, Some(1024.0), None, None, None]).unwrap();
        assert_eq!(m.total, None);
        assert!(mem_from_counters(&[Some(1.0), None, None, None, None]).is_none());
    }

    #[test]
    fn system_name() {
        assert_eq!(
            os_label("Windows 10 Pro", Some("24H2"), Some(26100)),
            "Windows 11 Pro 24H2 (build 26100)"
        );
        assert_eq!(
            os_label("Windows 10 Home", Some("22H2"), Some(19045)),
            "Windows 10 Home 22H2 (build 19045)"
        );
        assert_eq!(
            os_label("Windows Server 2022", None, None),
            "Windows Server 2022"
        );
    }
}
