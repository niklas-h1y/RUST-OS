//! Early x86_64 physical page allocator. The BIOS bootstrap identity-maps
//! the first GiB; this allocator manages only that range for now.
use rust_os_boot_core::{
    BootInfo, MemoryMapEntry, MAX_PHYSICAL_ADDRESS, MAX_MEMORY_MAP_ENTRIES,
};

pub const PAGE_SIZE: u64 = 4096;
const PAGE_COUNT: usize = (MAX_PHYSICAL_ADDRESS / PAGE_SIZE) as usize;
const BITMAP_BYTES: usize = PAGE_COUNT / 8;

static mut PAGE_BITMAP: [u8; BITMAP_BYTES] = [0xff; BITMAP_BYTES];
static mut FREE_PAGES: usize = 0;
static mut INITIALIZED: bool = false;

extern "C" {
    static __kernel_end: u8;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryError {
    InvalidBootInfo,
    InvalidMemoryMap,
    NoUsableMemory,
}

/// # Safety
/// boot_info_ptr must point to the BIOS handoff block; the first GiB is
/// identity-mapped and the E820 table remains readable during initialization.
pub unsafe fn initialize(boot_info_ptr: *const BootInfo) -> Result<(), MemoryError> {
    if boot_info_ptr.is_null() {
        return Err(MemoryError::InvalidBootInfo);
    }
    let info = unsafe { core::ptr::read_unaligned(boot_info_ptr) };
    if !info.is_valid() || info.memory_map_entries == 0 {
        return Err(MemoryError::InvalidBootInfo);
    }

    unsafe {
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8,
            0xff,
            BITMAP_BYTES,
        );
        FREE_PAGES = 0;
    }

    if info.memory_map_entries as usize > MAX_MEMORY_MAP_ENTRIES {
        return Err(MemoryError::InvalidMemoryMap);
    }
    let map_ptr = info.memory_map_address as *const MemoryMapEntry;
    if map_ptr.is_null() {
        return Err(MemoryError::InvalidMemoryMap);
    }

    for index in 0..info.memory_map_entries as usize {
        let entry = unsafe { core::ptr::read_unaligned(map_ptr.add(index)) };
        if !entry.is_usable() {
            continue;
        }
        let Some(end) = entry.end() else { continue };
        let start = entry.base.max(0x10_0000);
        let end = end.min(MAX_PHYSICAL_ADDRESS);
        if start >= end {
            continue;
        }
        let first_page = ((start + PAGE_SIZE - 1) / PAGE_SIZE) as usize;
        let last_page = (end / PAGE_SIZE) as usize;
        for page in first_page..last_page {
            unsafe { mark_free(page); }
        }
    }

    // Reserve firmware/low memory and every page occupied by the kernel image.
    let kernel_end = unsafe { core::ptr::addr_of!(__kernel_end) as u64 };
    let reserved_end = kernel_end.max(0x10_0000).min(MAX_PHYSICAL_ADDRESS);
    let reserved_pages = ((reserved_end + PAGE_SIZE - 1) / PAGE_SIZE) as usize;
    for page in 0..reserved_pages {
        unsafe { mark_used(page); }
    }

    if unsafe { FREE_PAGES } == 0 {
        return Err(MemoryError::NoUsableMemory);
    }
    unsafe { INITIALIZED = true; }
    Ok(())
}

unsafe fn mark_free(page: usize) {
    if page >= PAGE_COUNT { return; }
    let byte = page / 8;
    let mask = 1u8 << (page % 8);
    let bitmap = core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8;
    let was_used = unsafe { bitmap.add(byte).read() & mask != 0 };
    if was_used {
        unsafe {
            bitmap.add(byte).write(bitmap.add(byte).read() & !mask);
            FREE_PAGES += 1;
        }
    }
}

unsafe fn mark_used(page: usize) {
    if page >= PAGE_COUNT { return; }
    let byte = page / 8;
    let mask = 1u8 << (page % 8);
    let bitmap = core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8;
    let was_free = unsafe { bitmap.add(byte).read() & mask == 0 };
    if was_free {
        unsafe {
            bitmap.add(byte).write(bitmap.add(byte).read() | mask);
            FREE_PAGES -= 1;
        }
    }
}

/// Allocate one physical page and return its identity-mapped address.
pub fn allocate_page() -> Option<u64> {
    if !unsafe { INITIALIZED } { return None; }
    let bitmap = core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8;
    for byte_index in 0..BITMAP_BYTES {
        let byte = unsafe { bitmap.add(byte_index).read() };
        if byte == 0xff { continue; }
        let bit = byte.trailing_zeros() as usize;
        let page = byte_index * 8 + bit;
        if page >= PAGE_COUNT { return None; }
        unsafe { mark_used(page); }
        return Some(page as u64 * PAGE_SIZE);
    }
    None
}

/// Return a page to the allocator. Callers must only free pages they own.
pub fn free_page(address: u64) -> bool {
    if address % PAGE_SIZE != 0 || address >= MAX_PHYSICAL_ADDRESS {
        return false;
    }
    if !unsafe { INITIALIZED } { return false; }
    unsafe { mark_free((address / PAGE_SIZE) as usize); }
    true
}

pub fn free_page_count() -> usize {
    if !unsafe { INITIALIZED } { return 0; }
    unsafe { FREE_PAGES }
}

pub fn total_managed_pages() -> usize {
    PAGE_COUNT
}
