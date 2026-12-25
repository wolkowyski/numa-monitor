//! SMBIOS table decoder: memory modules only (structure type 17).
//!
//! Windows (`GetSystemFirmwareTable('RSMB')`, with an 8-byte header) and Linux
//! (`/sys/firmware/dmi/tables/DMI`, without it) hand over the same table.
//! Serial numbers and asset tags are never read.

use crate::model::MemoryModule;

const MEMORY_DEVICE: u8 = 17;
const END_OF_TABLE: u8 = 127;

/// Strips the 8-byte header of `RawSMBIOSData` (table length at offset 4).
pub fn strip_windows_header(raw: &[u8]) -> Option<&[u8]> {
    let len = u32::from_le_bytes(raw.get(4..8)?.try_into().ok()?) as usize;
    raw.get(8..8usize.checked_add(len)?)
}

/// Decodes the type 17 structures of a raw SMBIOS table (no header).
pub fn parse_memory_devices(table: &[u8]) -> Vec<MemoryModule> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&[ty, len]) = table.get(i..i + 2) {
        let len = len as usize;
        // A structure has at least its 4-byte header.
        let Some(formatted) = table.get(i..i + len).filter(|_| len >= 4) else {
            break;
        };
        // Strings end in NUL, and the section ends with an extra NUL.
        let Some(end) = strings_end(table, i + len) else {
            break;
        };
        if ty == MEMORY_DEVICE {
            out.push(memory_device(formatted, &table[i + len..end]));
        }
        if ty == END_OF_TABLE {
            break;
        }
        i = end + 2;
    }
    out
}

/// Position of the double NUL that closes the string section starting at `from`.
fn strings_end(table: &[u8], from: usize) -> Option<usize> {
    (from..table.len().saturating_sub(1)).find(|&j| table[j] == 0 && table[j + 1] == 0)
}

fn memory_device(f: &[u8], strings: &[u8]) -> MemoryModule {
    let strs: Vec<&[u8]> = strings.split(|&b| b == 0).collect();
    let string = |off: usize| -> Option<String> {
        let idx = *f.get(off)? as usize;
        let raw = strs.get(idx.checked_sub(1)?)?;
        let s = String::from_utf8_lossy(raw).trim().to_string();
        let filler = ["", "unknown", "no dimm", "not specified"];
        (!filler.contains(&s.to_ascii_lowercase().as_str())).then_some(s)
    };

    // Without the Size field, or with a size that gives 0 some other way, there is no
    // telling what is there: it counts as installed, size unknown, and nothing is concluded.
    let bytes = match u16_at(f, 0x0C) {
        Some(0) => Some(None),
        None | Some(0xFFFF) => None,
        Some(0x7FFF) => u32_at(f, 0x1C).map(|mb| Some(u64::from(mb & 0x7FFF_FFFF) * 1024 * 1024)),
        Some(v) if v & 0x8000 != 0 => Some(Some(u64::from(v & 0x7FFF) * 1024)),
        Some(v) => Some(Some(u64::from(v) * 1024 * 1024)),
    };
    let (size, size_unknown) = match bytes {
        Some(None) => (None, false),          // empty slot
        Some(Some(0)) | None => (None, true), // installed, unknown size
        Some(Some(b)) => (Some(b), false),
    };
    let installed = size.is_some() || size_unknown;
    let speed = |off: usize, ext: usize| match u16_at(f, off) {
        None | Some(0) => None,
        Some(0xFFFF) => u32_at(f, ext).filter(|&v| v != 0),
        Some(v) => Some(u32::from(v)),
    };

    MemoryModule {
        device_locator: string(0x10).unwrap_or_default(),
        bank_locator: string(0x11).unwrap_or_default(),
        size,
        size_unknown,
        mem_type: f
            .get(0x12)
            .and_then(|&t| mem_type_name(t))
            .map(str::to_string),
        speed_mts: speed(0x15, 0x54),
        configured_mts: speed(0x20, 0x58),
        // An empty slot has no maker or model, whatever the firmware says.
        manufacturer: string(0x17).filter(|_| installed),
        part_number: string(0x1A).filter(|_| installed),
    }
}

fn u16_at(f: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes(f.get(off..off + 2)?.try_into().ok()?))
}

fn u32_at(f: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes(f.get(off..off + 4)?.try_into().ok()?))
}

fn mem_type_name(code: u8) -> Option<&'static str> {
    Some(match code {
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B => "LPDDR",
        0x1C => "LPDDR2",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;
    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/smbios/ryzen-mixed-type17.bin");

    /// Builds a type 17 structure of `len` bytes with `fields` (offset, bytes) and its strings.
    fn s17(len: u8, fields: &[(usize, &[u8])], strings: &[&str]) -> Vec<u8> {
        let mut v = vec![0u8; len as usize];
        v[0] = 17;
        v[1] = len;
        // Fields that do not fit in a short structure (old SMBIOS) are left out.
        for (off, bytes) in fields.iter().filter(|(o, b)| o + b.len() <= len as usize) {
            v[*off..*off + bytes.len()].copy_from_slice(bytes);
        }
        for s in strings {
            v.extend_from_slice(s.as_bytes());
            v.push(0);
        }
        if strings.is_empty() {
            v.push(0);
        }
        v.push(0);
        v
    }

    fn end() -> Vec<u8> {
        vec![127, 4, 0, 0, 0, 0]
    }

    /// 16 GiB DDR5 module at 6400 with every string.
    fn ddr5_16(len: u8) -> Vec<u8> {
        s17(
            len,
            &[
                (0x0C, &0x4000u16.to_le_bytes()),
                (0x10, &[1]),
                (0x11, &[2]),
                (0x12, &[0x22]),
                (0x15, &6400u16.to_le_bytes()),
                (0x17, &[3]),
                (0x1A, &[4]),
                (0x20, &6000u16.to_le_bytes()),
            ],
            &["DIMM 1", "P0 CHANNEL A", "Kingston", "KF556C40-16   "],
        )
    }

    #[test]
    fn real_table_of_the_reference_pc() {
        let m = parse_memory_devices(FIXTURE);
        assert_eq!(m.len(), 4, "{m:#?}");
        let installed: Vec<_> = m.iter().filter(|x| x.is_installed()).collect();
        assert_eq!(installed.len(), 2);
        let a = installed[0];
        assert_eq!(
            (a.device_locator.as_str(), a.bank_locator.as_str()),
            ("DIMM 1", "P0 CHANNEL A")
        );
        assert_eq!(a.size, Some(16 * GIB));
        assert_eq!(a.mem_type.as_deref(), Some("DDR5"));
        assert_eq!((a.speed_mts, a.configured_mts), (Some(6400), Some(6400)));
        assert_eq!(a.manufacturer.as_deref(), Some("Kingston"));
        assert_eq!(a.part_number.as_deref(), Some("KF556C40-16"));
        let b = installed[1];
        assert_eq!(b.bank_locator, "P0 CHANNEL B");
        assert_eq!(b.size, Some(32 * GIB));
        assert_eq!(b.part_number.as_deref(), Some("KF564C32-32"));
        for empty in m.iter().filter(|x| !x.is_installed()) {
            assert_eq!(empty.device_locator, "DIMM 0");
            assert!(!empty.size_unknown);
            assert_eq!(empty.manufacturer, None);
            assert_eq!(empty.part_number, None);
        }
    }

    #[test]
    fn fixture_has_no_private_data() {
        let mut i = 0;
        let mut seen_end = false;
        while i + 4 <= FIXTURE.len() {
            let (ty, len) = (FIXTURE[i], FIXTURE[i + 1] as usize);
            assert!(ty == 17 || ty == 127, "estructura tipo {ty} en el fixture");
            if ty == 17 {
                for off in [0x18, 0x19, 0x2B] {
                    if off < len {
                        assert_eq!(FIXTURE[i + off], 0, "string en el offset {off:#x}");
                    }
                }
            }
            let mut j = i + len;
            while !(FIXTURE[j] == 0 && FIXTURE[j + 1] == 0) {
                j += 1;
            }
            if ty == 127 {
                seen_end = true;
                break;
            }
            i = j + 2;
        }
        assert!(seen_end);
    }

    #[test]
    fn extended_size_and_kilobytes() {
        let ext = s17(
            0x22,
            &[
                (0x0C, &0x7FFFu16.to_le_bytes()),
                (0x1C, &32768u32.to_le_bytes()),
            ],
            &[],
        );
        let kb = s17(0x22, &[(0x0C, &(0x8000u16 | 512).to_le_bytes())], &[]);
        let unknown = s17(0x22, &[(0x0C, &0xFFFFu16.to_le_bytes())], &[]);
        let table = [ext, kb, unknown, end()].concat();
        let m = parse_memory_devices(&table);
        assert_eq!(m[0].size, Some(32 * GIB));
        assert_eq!(m[1].size, Some(512 * 1024));
        assert_eq!((m[2].size, m[2].size_unknown), (None, true));
        assert!(m[2].is_installed());
    }

    #[test]
    fn zero_or_missing_size_is_unknown() {
        let kb_zero = s17(0x22, &[(0x0C, &0x8000u16.to_le_bytes())], &[]);
        let ext_zero = s17(
            0x22,
            &[
                (0x0C, &0x7FFFu16.to_le_bytes()),
                (0x1C, &0u32.to_le_bytes()),
            ],
            &[],
        );
        // Structure without the Size field (shorter than 0x0E).
        let no_size = s17(0x0C, &[], &[]);
        let m = parse_memory_devices(&[kb_zero, ext_zero, no_size, end()].concat());
        assert_eq!(m.len(), 3);
        for x in &m {
            assert_eq!((x.size, x.size_unknown), (None, true), "{x:?}");
        }
    }

    #[test]
    fn extended_speeds() {
        let s = s17(
            0x5C,
            &[
                (0x0C, &0x4000u16.to_le_bytes()),
                (0x15, &0xFFFFu16.to_le_bytes()),
                (0x20, &0xFFFFu16.to_le_bytes()),
                (0x54, &8000u32.to_le_bytes()),
                (0x58, &8000u32.to_le_bytes()),
            ],
            &[],
        );
        let m = parse_memory_devices(&[s, end()].concat());
        assert_eq!(
            (m[0].speed_mts, m[0].configured_mts),
            (Some(8000), Some(8000))
        );
    }

    #[test]
    fn short_and_truncated_structures() {
        // SMBIOS 2.3: 0x1B bytes, no configured speed.
        let short = ddr5_16(0x1B);
        let m = parse_memory_devices(&[short.clone(), end()].concat());
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].size, Some(16 * GIB));
        assert_eq!(m[0].bank_locator, "P0 CHANNEL A");
        assert_eq!(m[0].speed_mts, Some(6400));
        assert_eq!(m[0].configured_mts, None);

        // Cut in the middle of the second structure: the first one stays, no panic.
        let full = ddr5_16(0x28);
        let table = [full.clone(), full[..10].to_vec()].concat();
        assert_eq!(parse_memory_devices(&table).len(), 1);
        // Garbage and tiny buffers.
        assert!(parse_memory_devices(&[]).is_empty());
        assert!(parse_memory_devices(&[17]).is_empty());
        assert!(parse_memory_devices(&[17, 0x28, 0, 0]).is_empty());
        assert!(parse_memory_devices(&[17, 2, 0, 0, 0, 0]).is_empty());
    }

    #[test]
    fn filler_strings() {
        let s = s17(
            0x28,
            &[
                (0x0C, &0x4000u16.to_le_bytes()),
                (0x10, &[1]),
                (0x11, &[9]), // index out of range
                (0x17, &[2]),
                (0x1A, &[3]),
            ],
            &["  DIMM 1 ", "  NO DIMM ", "Not Specified"],
        );
        let m = parse_memory_devices(&[s, end()].concat());
        assert_eq!(m[0].device_locator, "DIMM 1");
        assert_eq!(m[0].bank_locator, "");
        assert_eq!(m[0].manufacturer, None);
        assert_eq!(m[0].part_number, None);
    }

    #[test]
    fn memory_types() {
        let ty = |code: u8| {
            let s = s17(
                0x28,
                &[(0x0C, &0x4000u16.to_le_bytes()), (0x12, &[code])],
                &[],
            );
            parse_memory_devices(&[s, end()].concat())[0]
                .mem_type
                .clone()
        };
        assert_eq!(ty(0x1A).as_deref(), Some("DDR4"));
        assert_eq!(ty(0x22).as_deref(), Some("DDR5"));
        assert_eq!(ty(0x02), None);
    }

    #[test]
    fn windows_header() {
        let mut raw = vec![0u8, 3, 8, 0];
        raw.extend_from_slice(&10u32.to_le_bytes());
        raw.extend_from_slice(&[7u8; 10]);
        assert_eq!(strip_windows_header(&raw), Some(&[7u8; 10][..]));
        raw[4] = 50;
        assert_eq!(strip_windows_header(&raw), None);
        assert_eq!(strip_windows_header(&[0, 1, 2]), None);
    }
}
