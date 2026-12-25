//! Private memory of each process by node, page by page, with `QueryWorkingSetEx`.
//! Without administrator rights it reaches the processes of the current user.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use windows::core::Owned;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Memory::{
    VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_PRIVATE,
};
use windows::Win32::System::ProcessStatus::{QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION};

use crate::programs::ProgramScan;

const PAGE: usize = 4096;
/// Pages asked for in each call.
const BATCH: usize = 4096;

pub fn scan() -> Result<ProgramScan> {
    let mut found = Vec::new();
    let mut unreadable = 0;
    for (pid, name) in processes()? {
        // 0 is the idle process: it is not a program.
        if pid == 0 {
            continue;
        }
        match unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) } {
            Ok(handle) => {
                let handle = unsafe { Owned::new(handle) };
                found.push((name, private_pages(*handle)));
            }
            Err(_) => unreadable += 1,
        }
    }
    Ok(ProgramScan::new(found, unreadable))
}

/// (id, name without `.exe`) of every process.
fn processes() -> Result<Vec<(u32, String)>> {
    let mut out = Vec::new();
    unsafe {
        let snapshot = Owned::new(
            CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).context("CreateToolhelp32Snapshot")?,
        );
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(*snapshot, &mut entry);
        while more.is_ok() {
            let file = &entry.szExeFile;
            let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
            let name = String::from_utf16_lossy(&file[..len]);
            let name = name.strip_suffix(".exe").unwrap_or(&name).to_string();
            out.push((entry.th32ProcessID, name));
            more = Process32NextW(*snapshot, &mut entry);
        }
    }
    Ok(out)
}

/// Node → bytes of the private pages that are in RAM.
fn private_pages(process: HANDLE) -> BTreeMap<u32, u64> {
    let mut by_node = BTreeMap::new();
    let mut batch = Vec::with_capacity(BATCH);
    let mut address = 0usize;
    loop {
        let mut region = MEMORY_BASIC_INFORMATION::default();
        let size = size_of::<MEMORY_BASIC_INFORMATION>();
        if unsafe { VirtualQueryEx(process, Some(address as *const _), &mut region, size) } == 0 {
            break;
        }
        let start = region.BaseAddress as usize;
        let end = start.saturating_add(region.RegionSize);
        if region.State == MEM_COMMIT && region.Type == MEM_PRIVATE {
            for page in (start..end).step_by(PAGE) {
                batch.push(PSAPI_WORKING_SET_EX_INFORMATION {
                    VirtualAddress: page as *mut _,
                    ..Default::default()
                });
                if batch.len() == BATCH {
                    count(process, &mut batch, &mut by_node);
                }
            }
        }
        if end <= address {
            break;
        }
        address = end;
    }
    count(process, &mut batch, &mut by_node);
    by_node
}

/// Asks where the pages of the batch are, adds them up and empties the batch.
fn count(
    process: HANDLE,
    batch: &mut Vec<PSAPI_WORKING_SET_EX_INFORMATION>,
    by_node: &mut BTreeMap<u32, u64>,
) {
    let bytes = size_of_val(batch.as_slice()) as u32;
    if bytes > 0 && unsafe { QueryWorkingSetEx(process, batch.as_mut_ptr().cast(), bytes) }.is_ok()
    {
        for page in batch.iter() {
            // PSAPI_WORKING_SET_EX_BLOCK: bit 0 = in RAM, bit 15 = shared, bits 16 to 21 = node.
            let flags = unsafe { page.VirtualAttributes.Flags };
            if flags & 1 == 1 && (flags >> 15) & 1 == 0 {
                *by_node.entry((flags >> 16 & 0x3F) as u32).or_default() += PAGE as u64;
            }
        }
    }
    batch.clear();
}
