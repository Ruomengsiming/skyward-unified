//! The active slot as QTI's boot control keeps it: in the GPT of the disk
//! the boot partitions live on, not in misc. A two-state diff of the real
//! device (odin, MIX4) across a slot switch showed the GPT's partition
//! entries changing while misc stayed byte-identical throughout — QTI's
//! libboot_control_qti writes the slot state into the boot disk's GPT, and
//! the HIDL @1.1 service it ships has no getActiveBootSlot to say so.
//!
//! The judgement is one bit: bit 50 of the `boot_a` entry's attributes is
//! set while A is the active slot and clear while B is (boot_b answers the
//! same way, complemented). The entry's type GUID also flips between the
//! real type and `77036cd4-03d5-42bb-8ed1-37e5a88baa34` across the switch,
//! but only the bit is read here, so the GUID is not depended on.

use crate::Slot;
use anyhow::{bail, Context, Result};

// The reading side touches the phone's own device nodes, so it goes only
// into builds for the phone; the parsing above it stays where a host test
// can run it against a fixture.
#[cfg(target_os = "android")]
use skyward_block::BY_NAME;
#[cfg(target_os = "android")]
use std::fs;
#[cfg(target_os = "android")]
use std::io::{ErrorKind, Read};
#[cfg(target_os = "android")]
use std::path::{Path, PathBuf};

/// The partition link whose target's disk holds the slot state. Its
/// trailing number names the partition, not the disk, so it is stripped.
#[cfg(target_os = "android")]
const BOOT_A: &str = "boot_a";

/// The UEFI GPT header's signature, which every table starts with.
const SIGNATURE: &[u8; 8] = b"EFI PART";

/// Where the header sits, in bytes: one sector into disks with 512-byte
/// logical sectors, four into disks with 4096-byte ones (odin measures
/// 4096 under `/sys/block/<disk>/queue/logical_block_size`). Both are
/// looked for, so a read sized for either can be parsed either way.
const HEADER_OFFSETS: [u64; 2] = [0x200, 0x1000];

/// Header field offsets from the signature, per the UEFI spec's layout.
const ENTRIES_LBA: usize = 72;
const NUM_ENTRIES: usize = 80;
const ENTRY_SIZE: usize = 84;

/// Partition entry field offsets within one entry: where the attributes
/// and the UTF-16LE partition name live, and how long the name may be.
const ATTRIBUTES: usize = 48;
const NAME: usize = 56;
const NAME_BYTES: usize = 72;

/// The attribute bit QTI uses for "this slot is the active one": set on
/// `boot_a` while A is active, clear while B is (and the other way round
/// on `boot_b`).
const ACTIVE_SLOT_BIT: u64 = 1 << 50;

/// `boot_a` as a partition name: UTF-16LE code units, no terminator.
const BOOT_A_NAME: [u16; 6] = [b'b' as u16, b'o' as u16, b'o' as u16, b't' as u16, b'_' as u16, b'a' as u16];

/// How much of the disk to read: the header at sector 4 plus every entry
/// it counts (2 * 4096 + 96 * 128 = 0x5000) fits several times over in
/// 64 KiB, so a wrong entry count cannot run off the read.
#[cfg(target_os = "android")]
const HEAD_BYTES: u64 = 0x10000;

/// Where the kernel publishes a disk's logical sector size.
#[cfg(target_os = "android")]
const QUEUE: &str = "queue";
#[cfg(target_os = "android")]
const LOGICAL_BLOCK_SIZE: &str = "logical_block_size";

/// The slot the boot disk's GPT says starts next, read straight from the
/// disk QTI's boot control writes it to. `None` where there is no boot_a
/// link to follow — a phone that is not A/B, or a recovery whose
/// /dev/block has not been made.
#[cfg(target_os = "android")]
pub fn active_from_gpt() -> Result<Option<Slot>> {
    let link = Path::new(BY_NAME).join(BOOT_A);
    let target = match fs::read_link(&link) {
        Ok(target) => target,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("follow {}", link.display())),
    };
    let disk = disk_of(&target)?;
    let sector = logical_block_size(&disk)?;
    let head = read_head(&disk)?;
    parse_active(&head, sector)
        .map(Some)
        .with_context(|| format!("read the slot state from {}", disk.display()))
}

/// The disk node the partition `target` names lives on: its name with the
/// partition's trailing number taken off, still under the same directory
/// (`/dev/block/sde13` gives `/dev/block/sde`).
#[cfg(target_os = "android")]
fn disk_of(target: &Path) -> Result<PathBuf> {
    let name = target.file_name().with_context(|| format!("{} names no disk", target.display()))?;
    let disk = name.to_string_lossy();
    let disk = disk.trim_end_matches(|c: char| c.is_ascii_digit());
    if disk.is_empty() {
        bail!("{} names no disk", target.display());
    }
    Ok(target.with_file_name(disk))
}

/// The disk's logical sector size, as the kernel reports it; the GPT's
/// header and entries are laid out in units of it.
#[cfg(target_os = "android")]
fn logical_block_size(disk: &Path) -> Result<u64> {
    let name = disk.file_name().with_context(|| format!("{} names no disk", disk.display()))?;
    let path = Path::new("/sys/block").join(name).join(QUEUE).join(LOGICAL_BLOCK_SIZE);
    let said = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    said.trim().parse().with_context(|| format!("{} holds {}", path.display(), said.trim()))
}

/// The first [`HEAD_BYTES`] of the disk, which holds the GPT header and
/// its whole entry array.
#[cfg(target_os = "android")]
fn read_head(disk: &Path) -> Result<Vec<u8>> {
    let file = fs::File::open(disk).with_context(|| format!("open {}", disk.display()))?;
    let mut head = Vec::new();
    file.take(HEAD_BYTES).read_to_end(&mut head).with_context(|| format!("read {}", disk.display()))?;
    Ok(head)
}

/// Which slot the GPT in `bytes` says is active: the `boot_a` entry's
/// attributes bit 50 set for A, clear for B. `sector` is the disk's
/// logical sector size, in units of which the header addresses entries.
fn parse_active(bytes: &[u8], sector: u64) -> Result<Slot> {
    let header = find_header(bytes)?;
    let entries_lba = read_u64(bytes, header, ENTRIES_LBA)?;
    let count = read_u32(bytes, header, NUM_ENTRIES)? as u64;
    let entry_size = read_u32(bytes, header, ENTRY_SIZE)? as u64;
    if entry_size < (NAME + NAME_BYTES) as u64 {
        bail!("the GPT's entries are {entry_size} bytes, too short to hold a name");
    }
    let base = entries_lba.checked_mul(sector).context("the GPT's entries run past the disk")?;
    for index in 0..count {
        let at = base
            .checked_add(index.checked_mul(entry_size).context("the GPT's entries run past the disk")?)
            .context("the GPT's entries run past the disk")? as usize;
        let end = at.checked_add(entry_size as usize).context("the GPT's entries run past the disk")?;
        let entry = bytes.get(at..end).with_context(|| format!("entry {index} of the GPT"))?;
        if name_of(entry)? != BOOT_A_NAME {
            continue;
        }
        let attributes = read_u64(entry, 0, ATTRIBUTES)?;
        return Ok(if attributes & ACTIVE_SLOT_BIT != 0 { Slot::A } else { Slot::B });
    }
    bail!("the GPT holds no boot_a entry")
}

/// Where the GPT header stands: at the offset its signature is found at,
/// so a table on either sector size parses the same.
fn find_header(bytes: &[u8]) -> Result<usize> {
    for offset in HEADER_OFFSETS {
        let at = offset as usize;
        if bytes.get(at..at + SIGNATURE.len()) == Some(SIGNATURE) {
            return Ok(at);
        }
    }
    bail!("no UEFI GPT signature at any of the offsets {:?}", HEADER_OFFSETS)
}

/// One partition entry's name, as UTF-16LE code units without whatever
/// terminator padding the entry's fixed name field carries.
fn name_of(entry: &[u8]) -> Result<Vec<u16>> {
    let field = entry.get(NAME..NAME + NAME_BYTES).context("the GPT entry holds no name")?;
    let (units, _padding) = field.as_chunks::<2>();
    Ok(units.iter().map(|unit| u16::from_le_bytes(*unit)).take_while(|&unit| unit != 0).collect())
}

fn read_u64(bytes: &[u8], at: usize, field: usize) -> Result<u64> {
    let raw = bytes.get(at + field..at + field + 8).with_context(|| format!("the GPT holds no field at {field}"))?;
    Ok(u64::from_le_bytes(raw.try_into().expect("eight bytes")))
}

fn read_u32(bytes: &[u8], at: usize, field: usize) -> Result<u32> {
    let raw = bytes.get(at + field..at + field + 4).with_context(|| format!("the GPT holds no field at {field}"))?;
    Ok(u32::from_le_bytes(raw.try_into().expect("four bytes")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixture taken from odin's disk with A the active slot, and the
    /// one taken with B active; each holds the header at 4096-byte-sector
    /// offsets, which is the sector size the phone reports.
    const ACTIVE_A: &[u8] = include_bytes!("../tests/fixtures/sde_gpt_a.bin");
    const ACTIVE_B: &[u8] = include_bytes!("../tests/fixtures/sde_gpt_b.bin");
    const ODIN_SECTOR: u64 = 4096;

    #[test]
    fn the_slot_a_fixture_was_taken_with_says_a_starts_next() {
        assert_eq!(parse_active(ACTIVE_A, ODIN_SECTOR).unwrap(), Slot::A);
    }

    #[test]
    fn the_slot_b_fixture_was_taken_with_says_b_starts_next() {
        assert_eq!(parse_active(ACTIVE_B, ODIN_SECTOR).unwrap(), Slot::B);
    }

    /// Where in the fixture the `boot_a` entry's attributes sit, found the
    /// way [`parse_active`] finds them.
    fn boot_a_attributes(bytes: &[u8]) -> usize {
        let header = find_header(bytes).unwrap();
        let entries_lba = read_u64(bytes, header, ENTRIES_LBA).unwrap();
        let count = read_u32(bytes, header, NUM_ENTRIES).unwrap();
        let entry_size = read_u32(bytes, header, ENTRY_SIZE).unwrap() as usize;
        let start = (entries_lba * ODIN_SECTOR) as usize;
        for index in 0..count as usize {
            let at = start + index * entry_size;
            if name_of(&bytes[at..at + entry_size]).unwrap() == BOOT_A_NAME {
                return at + ATTRIBUTES;
            }
        }
        panic!("the fixture holds no boot_a entry");
    }

    #[test]
    fn clearing_the_active_bit_of_the_boot_a_entry_switches_what_the_table_says() {
        let mut flipped = ACTIVE_A.to_vec();
        let at = boot_a_attributes(&flipped);
        let attributes = u64::from_le_bytes(flipped[at..at + 8].try_into().expect("eight bytes"));
        flipped[at..at + 8].copy_from_slice(&(attributes & !ACTIVE_SLOT_BIT).to_le_bytes());
        assert_eq!(parse_active(&flipped, ODIN_SECTOR).unwrap(), Slot::B, "the bit alone decides");
    }

    #[test]
    fn a_table_without_its_signature_is_refused_with_where_it_was_looked() {
        let mut broken = ACTIVE_A.to_vec();
        for offset in HEADER_OFFSETS {
            let at = offset as usize;
            broken[at..at + SIGNATURE.len()].fill(0);
        }
        let said = parse_active(&broken, ODIN_SECTOR).unwrap_err().to_string();
        assert!(said.contains("no UEFI GPT signature"), "{said}");
    }
}
