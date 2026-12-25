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
    GetLogicalProcessorInformationEx, GetSystemFirmwareTable, RelationNumaNode, RelationNumaNodeEx,
    GROUP_AFFINITY, LOGICAL_PROCESSOR_RELATIONSHIP, NUMA_NODE_RELATIONSHIP, RSMB,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows::Win32::System::Threading::{
    GetActiveProcessorCount, GetActiveProcessorGroupCount, GetNumaAvailableMemoryNodeEx,
    GetNumaHighestNodeNumber,
};

use super::parse::{
    instance_node, mem_from_counters, merge_topology, os_label, parse_numa_records, rec, COUNTERS,
};
use crate::cpu::{CpuMeter, CpuTimes};
use crate::model::{
    MemoryInfo, MemorySource, MemoryUnavailable, Node, NodeMem, NodeSample, Sample, Topology,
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
    fn read(&self) -> Option<BTreeMap<u32, [Option<f64>; 4]>> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
        }
        let mut out: BTreeMap<u32, [Option<f64>; 4]> = BTreeMap::new();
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
        let r = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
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
                Some((instance_node(&name)?, it.FmtValue.Anonymous.doubleValue))
            })
            .collect()
    }
}

fn highest_node() -> Result<u32> {
    let mut h = 0u32;
    unsafe { GetNumaHighestNodeNumber(&mut h) }.context("GetNumaHighestNodeNumber")?;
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
            return Ok(parse_numa_records(&buf, full_groups));
        }
    }
    bail!("GetLogicalProcessorInformationEx: no NUMA data")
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

// The offsets of `rec` have to match the real Windows structures.
const _: () = {
    use std::mem::{offset_of, size_of};
    assert!(offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Size) == rec::SIZE);
    assert!(offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous) == rec::NODE_NUMBER);
    assert!(offset_of!(NUMA_NODE_RELATIONSHIP, GroupCount) + 8 == rec::GROUP_COUNT);
    assert!(offset_of!(NUMA_NODE_RELATIONSHIP, Anonymous) + 8 == rec::MASKS);
    assert!(size_of::<GROUP_AFFINITY>() == rec::GROUP_AFFINITY_SIZE);
    assert!(offset_of!(GROUP_AFFINITY, Group) == rec::AFFINITY_GROUP);
    assert!(RelationNumaNode.0 as u32 == rec::RELATION_NUMA_NODE);
    assert!(RelationNumaNodeEx.0 as u32 == rec::RELATION_NUMA_NODE_EX);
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
        return error("GetSystemFirmwareTable");
    }
    let mut raw = vec![0u8; size as usize];
    let written = unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut raw)) };
    let Some(table) = raw.get(..written as usize).and_then(strip_windows_header) else {
        return error("SMBIOS: truncated table");
    };
    let modules = parse_memory_devices(table);
    if modules.is_empty() {
        return MemoryInfo::Unavailable {
            reason: MemoryUnavailable::NoModules,
        };
    }
    MemoryInfo::Known {
        modules,
        source: MemorySource::Smbios,
    }
}

pub struct WindowsProvider {
    pdh: Option<Pdh>,
    cpu: CpuMeter,
    nodes: Vec<Node>,
}

impl WindowsProvider {
    pub fn new() -> Result<Self> {
        let available: Vec<_> = (0..=highest_node()?).map(available_bytes).collect();
        Ok(Self {
            pdh: Pdh::open(),
            cpu: CpuMeter::default(),
            nodes: merge_topology(&numa_masks()?, &available),
        })
    }
}

impl NumaProvider for WindowsProvider {
    fn topology(&self) -> Result<Topology> {
        Ok(Topology {
            os: os_name(),
            cpu_model: cpu_name(),
            logical_cpus: self.nodes.iter().map(|n| n.cpus.len() as u32).sum(),
            nodes: self.nodes.clone(),
            distances: None,
            memory: memory_info(),
        })
    }

    fn sample(&mut self) -> Result<Sample> {
        let cpus = self.cpu.update(cpu_times());
        let counters = self.pdh.as_ref().and_then(|p| p.read());
        let mut nodes = Vec::new();
        for &Node { id, .. } in &self.nodes {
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
            bail!("GetNumaAvailableMemoryNodeEx");
        }
        Ok(Sample {
            at: chrono::Local::now(),
            nodes,
            cpus,
        })
    }
}
