#![no_std]
//! Shared, allocation-free definitions for the RUST-OS boot handoff.
//!
//! The BIOS loader fills this structure and the E820 array below 1 MiB. The
//! kernel validates the fixed-width metadata before reading any map entries.

use core::mem::size_of;

pub const BOOT_INFO_MAGIC: u64 = 0x4942_534F_5453_5552; // "RUSTOSBI"
pub const BOOT_INFO_VERSION: u32 = 2;
pub const BOOT_INFO_V1_SIZE: usize = 40;
pub const BOOT_INFO_V2_SIZE: usize = 72;
pub const MAX_MEMORY_MAP_ENTRIES: usize = 64;
pub const E820_ENTRY_SIZE: u32 = 24;
pub const MAX_PHYSICAL_ADDRESS: u64 = 0x4000_0000; // BIOS bootstrap maps 1 GiB.

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BootInfo {
    pub magic: u64,
    pub version: u32,
    pub size: u32,
    pub memory_map_address: u64,
    pub memory_map_entries: u32,
    pub memory_map_entry_size: u32,
    pub boot_drive: u8,
    pub reserved: [u8; 7],
    /// Linear framebuffer physical address (zero for legacy v1 handoffs).
    pub framebuffer_address: u64,
    pub framebuffer_pitch: u32,
    pub framebuffer_width: u32,
    pub framebuffer_height: u32,
    pub framebuffer_bpp: u32,
    pub framebuffer_reserved: u32,
}

impl BootInfo {
    pub const fn is_valid(&self) -> bool {
        self.magic == BOOT_INFO_MAGIC
            && ((self.version == 1 && self.size as usize >= BOOT_INFO_V1_SIZE)
                || (self.version == BOOT_INFO_VERSION && self.size as usize >= BOOT_INFO_V2_SIZE))
            && self.memory_map_entries <= MAX_MEMORY_MAP_ENTRIES as u32
            && self.memory_map_entry_size == E820_ENTRY_SIZE
            && (self.memory_map_entries == 0
                || (self.memory_map_address >= 0x1000
                    && self.memory_map_address < 0x10_0000
                    && self.memory_map_entries as u64
                        <= (0x10_0000 - self.memory_map_address) / E820_ENTRY_SIZE as u64))
            && (self.version == 1 || (self.framebuffer_address != 0
                && self.framebuffer_width != 0 && self.framebuffer_height != 0
                && (self.framebuffer_bpp == 24 || self.framebuffer_bpp == 32)
                && self.framebuffer_pitch >= self.framebuffer_width * (self.framebuffer_bpp / 8)))
    }
}

/// BIOS INT 15h, EAX=E820 memory-map entry (24-byte SMAP form).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MemoryMapEntry {
    pub base: u64,
    pub length: u64,
    pub region_type: u32,
    pub attributes: u32,
}

impl MemoryMapEntry {
    pub const USABLE: u32 = 1;

    pub const fn is_usable(&self) -> bool {
        self.region_type == Self::USABLE
            && self.attributes & 1 != 0
            && self.length != 0
    }

    pub fn end(&self) -> Option<u64> {
        self.base.checked_add(self.length)
    }
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_info_layout_matches_bios_contract() {
        assert_eq!(size_of::<BootInfo>(), BOOT_INFO_V2_SIZE);
        assert_eq!(size_of::<MemoryMapEntry>(), E820_ENTRY_SIZE as usize);
    }

    #[test]
    fn validates_boot_info_metadata() {
        let info = BootInfo {
            magic: BOOT_INFO_MAGIC,
            version: BOOT_INFO_VERSION,
            size: size_of::<BootInfo>() as u32,
            memory_map_address: 0x5100,
            memory_map_entries: 3,
            memory_map_entry_size: E820_ENTRY_SIZE,
            boot_drive: 0x80,
            reserved: [0; 7],
            framebuffer_address: 0xE000_0000,
            framebuffer_pitch: 3072,
            framebuffer_width: 1024,
            framebuffer_height: 768,
            framebuffer_bpp: 24,
            framebuffer_reserved: 0,
        };
        assert!(info.is_valid());
        assert!(BootInfo { version: 1, size: BOOT_INFO_V1_SIZE as u32, ..info }.is_valid());
        assert!(!BootInfo { version: 3, ..info }.is_valid());
        assert!(!BootInfo { memory_map_entries: 65, ..info }.is_valid());
        assert!(!BootInfo { memory_map_address: 0xFF_FF0, memory_map_entries: 2, ..info }.is_valid());
    }

    #[test]
    fn only_enabled_type_one_regions_are_usable() {
        let usable = MemoryMapEntry {
            base: 0x10_0000,
            length: 0x20_0000,
            region_type: MemoryMapEntry::USABLE,
            attributes: 1,
        };
        assert!(usable.is_usable());
        assert!(!MemoryMapEntry { region_type: 2, ..usable }.is_usable());
        assert!(!MemoryMapEntry { attributes: 0, ..usable }.is_usable());
    }
}
