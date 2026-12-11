//! x86_64 physical page allocator for the BIOS identity-mapped first GiB.
use core::sync::atomic::{AtomicBool, Ordering};
use rust_os_boot_core::{BootInfo, MemoryMapEntry, MAX_PHYSICAL_ADDRESS, MAX_MEMORY_MAP_ENTRIES};

pub const PAGE_SIZE: u64 = 4096;
const PAGE_COUNT: usize = (MAX_PHYSICAL_ADDRESS / PAGE_SIZE) as usize;
const BITMAP_BYTES: usize = PAGE_COUNT / 8;

static mut PAGE_BITMAP: [u8; BITMAP_BYTES] = [0xff; BITMAP_BYTES];
static mut ALLOCATED_BITMAP: [u8; BITMAP_BYTES] = [0; BITMAP_BYTES];
// Run boundary bitmaps validate exact frees without a per-frame length array.
static mut ALLOCATION_HEAD_BITMAP: [u8; BITMAP_BYTES] = [0; BITMAP_BYTES];
static mut ALLOCATION_TAIL_BITMAP: [u8; BITMAP_BYTES] = [0; BITMAP_BYTES];
static mut FREE_PAGES: usize = 0;
static mut NEXT_FIT_PAGE: usize = 0;
static mut INITIALIZED: bool = false;
static LOCK: AtomicBool = AtomicBool::new(false);

extern "C" { static __kernel_end: u8; }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryError { InvalidBootInfo, InvalidMemoryMap, NoUsableMemory }

struct Guard { restore_interrupts: bool }
impl Guard {
    fn acquire() -> Self {
        // Prevent a local interrupt handler from pre-empting a lock holder and
        // then spinning forever on the same lock. Preserve the caller's IF.
        let flags: u64;
        unsafe {
            core::arch::asm!("pushfq", "pop {}", out(reg) flags, options(nomem, preserves_flags));
            core::arch::asm!("cli", options(nomem, nostack));
        }
        while LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        Self { restore_interrupts: flags & (1 << 9) != 0 }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        LOCK.store(false, Ordering::Release);
        if self.restore_interrupts {
            unsafe { core::arch::asm!("sti", options(nomem, nostack)); }
        }
    }
}

pub unsafe fn initialize(boot_info_ptr: *const BootInfo) -> Result<(), MemoryError> {
    if boot_info_ptr.is_null() { return Err(MemoryError::InvalidBootInfo); }
    let info = unsafe { core::ptr::read_unaligned(boot_info_ptr) };
    if !info.is_valid() || info.memory_map_entries == 0 { return Err(MemoryError::InvalidBootInfo); }
    if info.memory_map_entries as usize > MAX_MEMORY_MAP_ENTRIES { return Err(MemoryError::InvalidMemoryMap); }

    unsafe {
        core::ptr::write_bytes(core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8, 0xff, BITMAP_BYTES);
        core::ptr::write_bytes(core::ptr::addr_of_mut!(ALLOCATED_BITMAP) as *mut u8, 0, BITMAP_BYTES);
        core::ptr::write_bytes(core::ptr::addr_of_mut!(ALLOCATION_HEAD_BITMAP) as *mut u8, 0, BITMAP_BYTES);
        core::ptr::write_bytes(core::ptr::addr_of_mut!(ALLOCATION_TAIL_BITMAP) as *mut u8, 0, BITMAP_BYTES);
        FREE_PAGES = 0;
        NEXT_FIT_PAGE = 0;
    }
    let map_ptr = info.memory_map_address as *const MemoryMapEntry;
    if map_ptr.is_null() { return Err(MemoryError::InvalidMemoryMap); }
    for index in 0..info.memory_map_entries as usize {
        let entry = unsafe { core::ptr::read_unaligned(map_ptr.add(index)) };
        if !entry.is_usable() { continue; }
        let Some(end) = entry.end() else { continue };
        let start = entry.base.max(0x10_0000);
        let end = end.min(MAX_PHYSICAL_ADDRESS);
        if start >= end { continue; }
        let first = ((start + PAGE_SIZE - 1) / PAGE_SIZE) as usize;
        let last = (end / PAGE_SIZE) as usize;
        for page in first..last { unsafe { mark_free(page); } }
    }
    // Keep the BIOS stage-2 bootstrap paging structures and stack reserved.
    // They live below 1 MiB and are already excluded by the usable-range clamp
    // above; explicitly mark the range as well so this invariant remains clear
    // if the allocator's low-memory policy changes later.
    const BOOTSTRAP_RESERVED_START: u64 = 0x9_0000;
    const BOOTSTRAP_RESERVED_END: u64 = 0xA_0000;
    for page in (BOOTSTRAP_RESERVED_START / PAGE_SIZE) as usize
        ..(BOOTSTRAP_RESERVED_END / PAGE_SIZE) as usize
    {
        unsafe { mark_used(page); }
    }

    let kernel_end = core::ptr::addr_of!(__kernel_end) as u64;
    let reserved_end = kernel_end.max(0x10_0000).min(MAX_PHYSICAL_ADDRESS);
    for page in 0..((reserved_end + PAGE_SIZE - 1) / PAGE_SIZE) as usize {
        unsafe { mark_used(page); }
    }
    if unsafe { FREE_PAGES } == 0 { return Err(MemoryError::NoUsableMemory); }
    unsafe { INITIALIZED = true; }
    Ok(())
}

unsafe fn mark_free(page: usize) {
    if page >= PAGE_COUNT { return; }
    let bitmap = core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8;
    let mask = 1u8 << (page % 8);
    let slot = unsafe { bitmap.add(page / 8) };
    let value = unsafe { slot.read() };
    if value & mask != 0 {
        unsafe { slot.write(value & !mask); FREE_PAGES += 1; }
    }
}
unsafe fn mark_used(page: usize) {
    if page >= PAGE_COUNT { return; }
    let bitmap = core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8;
    let mask = 1u8 << (page % 8);
    let slot = unsafe { bitmap.add(page / 8) };
    let value = unsafe { slot.read() };
    if value & mask == 0 {
        unsafe { slot.write(value | mask); FREE_PAGES -= 1; }
    }
}
unsafe fn is_free(page: usize) -> bool {
    let bitmap = core::ptr::addr_of!(PAGE_BITMAP) as *const u8;
    unsafe { bitmap.add(page / 8).read() & (1 << (page % 8)) == 0 }
}
unsafe fn is_allocated(page: usize) -> bool {
    let bitmap = core::ptr::addr_of!(ALLOCATED_BITMAP) as *const u8;
    unsafe { bitmap.add(page / 8).read() & (1 << (page % 8)) != 0 }
}
unsafe fn set_allocated(page: usize, allocated: bool) {
    let bitmap = core::ptr::addr_of_mut!(ALLOCATED_BITMAP) as *mut u8;
    let slot = unsafe { bitmap.add(page / 8) };
    let mask = 1u8 << (page % 8);
    let value = unsafe { slot.read() };
    unsafe { slot.write(if allocated { value | mask } else { value & !mask }); }
}

unsafe fn set_marker(bitmap: *mut u8, page: usize, value: bool) {
    let slot = unsafe { bitmap.add(page / 8) };
    let mask = 1u8 << (page % 8);
    let old = unsafe { slot.read() };
    unsafe { slot.write(if value { old | mask } else { old & !mask }); }
}
unsafe fn has_marker(bitmap: *const u8, page: usize) -> bool {
    unsafe { bitmap.add(page / 8).read() & (1 << (page % 8)) != 0 }
}

/// Allocate a contiguous run of identity-mapped 4 KiB pages.
pub fn allocate_pages(count: usize) -> Option<u64> {
    if count == 0 || count > PAGE_COUNT || !unsafe { INITIALIZED } { return None; }
    let _guard = Guard::acquire();
    let hint = unsafe { NEXT_FIT_PAGE.min(PAGE_COUNT - 1) };
    // Next-fit keeps repeated small allocations linear rather than rescanning
    // all earlier allocated frames on every request.
    for pass in 0..2 {
        let (begin, finish) = if pass == 0 { (hint, PAGE_COUNT) } else { (0, hint) };
        let mut run = 0usize;
        let mut run_start = begin;
        for page in begin..finish {
            if unsafe { is_free(page) } {
                if run == 0 { run_start = page; }
                run += 1;
                if run == count {
                    for p in run_start..run_start + count {
                        unsafe { mark_used(p); set_allocated(p, true); }
                    }
                    unsafe {
                        set_marker(core::ptr::addr_of_mut!(ALLOCATION_HEAD_BITMAP) as *mut u8, run_start, true);
                        set_marker(core::ptr::addr_of_mut!(ALLOCATION_TAIL_BITMAP) as *mut u8, run_start + count - 1, true);
                        NEXT_FIT_PAGE = run_start + count;
                        if NEXT_FIT_PAGE >= PAGE_COUNT { NEXT_FIT_PAGE = 0; }
                    }
                    return Some(run_start as u64 * PAGE_SIZE);
                }
            } else {
                run = 0;
            }
        }
    }
    None
}
pub fn allocate_page() -> Option<u64> { allocate_pages(1) }

/// Free only a complete run owned by the allocator; reserved/free pages and
/// repeated frees are rejected without changing allocator state.
pub fn free_pages(address: u64, count: usize) -> bool {
    if count == 0 || address % PAGE_SIZE != 0 || !unsafe { INITIALIZED } { return false; }
    let first = (address / PAGE_SIZE) as usize;
    let Some(end) = first.checked_add(count) else { return false; };
    if end > PAGE_COUNT { return false; }
    let _guard = Guard::acquire();
    let heads = core::ptr::addr_of!(ALLOCATION_HEAD_BITMAP) as *const u8;
    let tails = core::ptr::addr_of!(ALLOCATION_TAIL_BITMAP) as *const u8;
    if !unsafe { has_marker(heads, first) && has_marker(tails, end - 1) } { return false; }
    // Reject a range that accidentally spans adjacent allocations.
    if count > 1 {
        if unsafe { has_marker(tails, first) || has_marker(heads, end - 1) } { return false; }
        for page in (first + 1)..(end - 1) {
            if unsafe { has_marker(heads, page) || has_marker(tails, page) } { return false; }
        }
    }
    for page in first..end {
        if !unsafe { is_allocated(page) } { return false; }
    }
    for page in first..end {
        unsafe { set_allocated(page, false); mark_free(page); }
    }
    unsafe {
        set_marker(core::ptr::addr_of_mut!(ALLOCATION_HEAD_BITMAP) as *mut u8, first, false);
        set_marker(core::ptr::addr_of_mut!(ALLOCATION_TAIL_BITMAP) as *mut u8, end - 1, false);
        if first < NEXT_FIT_PAGE { NEXT_FIT_PAGE = first; }
    }
    true
}
pub fn free_page(address: u64) -> bool { free_pages(address, 1) }
pub fn lock_is_held() -> bool { LOCK.load(Ordering::Relaxed) }

pub fn free_page_count() -> usize {
    if !unsafe { INITIALIZED } { return 0; }
    let _guard = Guard::acquire();
    unsafe { FREE_PAGES }
}
pub fn total_managed_pages() -> usize { PAGE_COUNT }
