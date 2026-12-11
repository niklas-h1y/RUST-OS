#![no_std]
//! Small, allocation-free validation primitives for the RUST-OS boot path.
//!
//! This module validates an ELF64 image before a loader copies any bytes or
//! transfers control. It intentionally does not perform disk I/O or loading.

use core::ops::Range;

pub const MAX_PROGRAM_HEADERS: usize = 32;
pub const MIN_LOAD_ADDRESS: u64 = 0x0010_0000;
pub const MAX_LOAD_ADDRESS: u64 = 0x4000_0000;
pub const MAX_IMAGE_SIZE: usize = 64 * 1024 * 1024;

const ELF_HEADER_SIZE: usize = 64;
const PROGRAM_HEADER_SIZE: usize = 56;
const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;
const PF_MASK: u32 = PF_X | PF_W | PF_R;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElfError {
    Truncated,
    BadMagic,
    UnsupportedClass,
    UnsupportedEndian,
    UnsupportedVersion,
    UnsupportedType,
    UnsupportedMachine,
    BadHeaderSize,
    BadProgramHeaderSize,
    TooManyProgramHeaders,
    NoLoadSegments,
    InvalidSegment,
    SegmentOutOfBounds,
    AddressOutOfRange,
    MisalignedSegment,
    WritableExecutableSegment,
    InvalidSegmentFlags,
    OverlappingSegments,
    EntryNotExecutable,
    ImageTooLarge,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadSegment {
    pub file: Range<usize>,
    pub memory: Range<u64>,
    pub flags: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedElf {
    pub entry: u64,
    pub segments: [Option<LoadSegment>; MAX_PROGRAM_HEADERS],
    pub segment_count: usize,
}

fn u16_at(b: &[u8], o: usize) -> Result<u16, ElfError> {
    let s = b.get(o..o.checked_add(2).ok_or(ElfError::Truncated)?).ok_or(ElfError::Truncated)?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}
fn u32_at(b: &[u8], o: usize) -> Result<u32, ElfError> {
    let s = b.get(o..o.checked_add(4).ok_or(ElfError::Truncated)?).ok_or(ElfError::Truncated)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn u64_at(b: &[u8], o: usize) -> Result<u64, ElfError> {
    let s = b.get(o..o.checked_add(8).ok_or(ElfError::Truncated)?).ok_or(ElfError::Truncated)?;
    Ok(u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

/// Validate a little-endian, statically linked x86_64 ELF executable.
///
/// The caller must still authenticate the image (for example with a signed
/// manifest) and enforce its own memory-map policy before loading it. This
/// parser never dereferences image-controlled addresses and never executes it.
pub fn validate_elf64(image: &[u8]) -> Result<ValidatedElf, ElfError> {
    if image.len() > MAX_IMAGE_SIZE { return Err(ElfError::ImageTooLarge); }
    if image.len() < ELF_HEADER_SIZE { return Err(ElfError::Truncated); }
    if &image[0..4] != b"\x7fELF" { return Err(ElfError::BadMagic); }
    if image[4] != 2 { return Err(ElfError::UnsupportedClass); }
    if image[5] != 1 { return Err(ElfError::UnsupportedEndian); }
    if image[6] != 1 { return Err(ElfError::UnsupportedVersion); }
    if u16_at(image, 16)? != 2 { return Err(ElfError::UnsupportedType); }
    if u16_at(image, 18)? != 62 { return Err(ElfError::UnsupportedMachine); }
    if u32_at(image, 20)? != 1 { return Err(ElfError::UnsupportedVersion); }
    let entry = u64_at(image, 24)?;
    let phoff = usize::try_from(u64_at(image, 32)?).map_err(|_| ElfError::SegmentOutOfBounds)?;
    if u16_at(image, 52)? as usize != ELF_HEADER_SIZE { return Err(ElfError::BadHeaderSize); }
    if u16_at(image, 54)? as usize != PROGRAM_HEADER_SIZE { return Err(ElfError::BadProgramHeaderSize); }
    let phnum = u16_at(image, 56)? as usize;
    if phnum == 0 { return Err(ElfError::NoLoadSegments); }
    if phnum > MAX_PROGRAM_HEADERS { return Err(ElfError::TooManyProgramHeaders); }
    let table_size = phnum.checked_mul(PROGRAM_HEADER_SIZE).ok_or(ElfError::SegmentOutOfBounds)?;
    let table_end = phoff.checked_add(table_size).ok_or(ElfError::SegmentOutOfBounds)?;
    if phoff < ELF_HEADER_SIZE || table_end > image.len() { return Err(ElfError::SegmentOutOfBounds); }

    let mut segments: [Option<LoadSegment>; MAX_PROGRAM_HEADERS] = core::array::from_fn(|_| None);
    let mut count = 0usize;
    let mut entry_is_executable = false;

    for i in 0..phnum {
        let p = phoff + i * PROGRAM_HEADER_SIZE;
        if u32_at(image, p)? != PT_LOAD { continue; }
        let flags = u32_at(image, p + 4)?;
        if flags & !PF_MASK != 0 { return Err(ElfError::InvalidSegmentFlags); }
        let offset = usize::try_from(u64_at(image, p + 8)?).map_err(|_| ElfError::SegmentOutOfBounds)?;
        let vaddr = u64_at(image, p + 16)?;
        let paddr = u64_at(image, p + 24)?;
        let filesz = usize::try_from(u64_at(image, p + 32)?).map_err(|_| ElfError::SegmentOutOfBounds)?;
        let memsz = u64_at(image, p + 40)?;
        let align = u64_at(image, p + 48)?;
        if memsz == 0 || filesz as u64 > memsz { return Err(ElfError::InvalidSegment); }
        if flags & (PF_W | PF_X) == (PF_W | PF_X) { return Err(ElfError::WritableExecutableSegment); }
        if align > 1 && (!align.is_power_of_two() || vaddr % align != offset as u64 % align) {
            return Err(ElfError::MisalignedSegment);
        }
        let file_end = offset.checked_add(filesz).ok_or(ElfError::SegmentOutOfBounds)?;
        if file_end > image.len() { return Err(ElfError::SegmentOutOfBounds); }
        let mem_end = paddr.checked_add(memsz).ok_or(ElfError::AddressOutOfRange)?;
        if paddr < MIN_LOAD_ADDRESS || mem_end > MAX_LOAD_ADDRESS || mem_end <= paddr {
            return Err(ElfError::AddressOutOfRange);
        }
        // This first loader policy requires identity-mapped physical/virtual addresses.
        if vaddr != paddr { return Err(ElfError::AddressOutOfRange); }
        let memory = paddr..mem_end;
        for previous in segments[..count].iter().flatten() {
            if memory.start < previous.memory.end && previous.memory.start < memory.end {
                return Err(ElfError::OverlappingSegments);
            }
        }
        if flags & PF_X != 0 && entry >= memory.start && entry < memory.end {
            entry_is_executable = true;
        }
        segments[count] = Some(LoadSegment { file: offset..file_end, memory, flags });
        count += 1;
    }
    if count == 0 { return Err(ElfError::NoLoadSegments); }
    if !entry_is_executable { return Err(ElfError::EntryNotExecutable); }
    Ok(ValidatedElf { entry, segments, segment_count: count })
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_image() -> std::vec::Vec<u8> {
        let mut b = std::vec![0u8; 0x1010];
        b[0..4].copy_from_slice(b"\x7fELF");
        b[4] = 2; b[5] = 1; b[6] = 1;
        b[16..18].copy_from_slice(&2u16.to_le_bytes());
        b[18..20].copy_from_slice(&62u16.to_le_bytes());
        b[20..24].copy_from_slice(&1u32.to_le_bytes());
        b[24..32].copy_from_slice(&0x10_0000u64.to_le_bytes());
        b[32..40].copy_from_slice(&64u64.to_le_bytes());
        b[52..54].copy_from_slice(&64u16.to_le_bytes());
        b[54..56].copy_from_slice(&56u16.to_le_bytes());
        b[56..58].copy_from_slice(&1u16.to_le_bytes());
        let p = 64;
        b[p..p+4].copy_from_slice(&1u32.to_le_bytes());
        b[p+4..p+8].copy_from_slice(&5u32.to_le_bytes());
        b[p+8..p+16].copy_from_slice(&0x1000u64.to_le_bytes());
        b[p+16..p+24].copy_from_slice(&0x10_0000u64.to_le_bytes());
        b[p+24..p+32].copy_from_slice(&0x10_0000u64.to_le_bytes());
        b[p+32..p+40].copy_from_slice(&16u64.to_le_bytes());
        b[p+40..p+48].copy_from_slice(&16u64.to_le_bytes());
        b[p+48..p+56].copy_from_slice(&0x1000u64.to_le_bytes());
        b
    }

    #[test]
    fn accepts_bounded_executable_image() {
        let parsed = validate_elf64(&valid_image()).unwrap();
        assert_eq!(parsed.entry, 0x10_0000);
        assert_eq!(parsed.segment_count, 1);
    }

    #[test]
    fn rejects_writable_executable_segment() {
        let mut b = valid_image();
        b[68..72].copy_from_slice(&7u32.to_le_bytes());
        assert_eq!(validate_elf64(&b), Err(ElfError::WritableExecutableSegment));
    }

    #[test]
    fn rejects_file_range_outside_image() {
        let mut b = valid_image();
        b[72..80].copy_from_slice(&0x1_0000u64.to_le_bytes());
        assert_eq!(validate_elf64(&b), Err(ElfError::SegmentOutOfBounds));
    }

    #[test]
    fn rejects_entry_outside_executable_memory() {
        let mut b = valid_image();
        b[24..32].copy_from_slice(&0x10_1000u64.to_le_bytes());
        assert_eq!(validate_elf64(&b), Err(ElfError::EntryNotExecutable));
    }

    #[test]
    fn rejects_unknown_segment_permission_bits() {
        let mut b = valid_image();
        b[68..72].copy_from_slice(&0x8000_0005u32.to_le_bytes());
        assert_eq!(validate_elf64(&b), Err(ElfError::InvalidSegmentFlags));
    }

    #[test]
    fn rejects_non_power_of_two_alignment() {
        let mut b = valid_image();
        b[112..120].copy_from_slice(&3u64.to_le_bytes());
        assert_eq!(validate_elf64(&b), Err(ElfError::MisalignedSegment));
    }

    #[test]
    fn rejects_overlapping_load_segments() {
        let mut b = valid_image();
        b[56..58].copy_from_slice(&2u16.to_le_bytes());
        let p = 64 + PROGRAM_HEADER_SIZE;
        b[p..p+4].copy_from_slice(&PT_LOAD.to_le_bytes());
        b[p+4..p+8].copy_from_slice(&4u32.to_le_bytes());
        b[p+8..p+16].copy_from_slice(&0x1000u64.to_le_bytes());
        b[p+16..p+24].copy_from_slice(&0x10_0008u64.to_le_bytes());
        b[p+24..p+32].copy_from_slice(&0x10_0008u64.to_le_bytes());
        b[p+32..p+40].copy_from_slice(&8u64.to_le_bytes());
        b[p+40..p+48].copy_from_slice(&8u64.to_le_bytes());
        b[p+48..p+56].copy_from_slice(&1u64.to_le_bytes());
        assert_eq!(validate_elf64(&b), Err(ElfError::OverlappingSegments));
    }
}
