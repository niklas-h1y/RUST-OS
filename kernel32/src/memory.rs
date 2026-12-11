//! i686 E820-backed physical page allocator. All returned frames are below
//! 512 MiB, which the bootstrap page tables identity-map for kernel access.
use core::sync::atomic::{AtomicBool, Ordering};

pub const PAGE_SIZE: u32 = 4096;
const MAX_PHYSICAL_ADDRESS: u32 = 0x2000_0000;
const PAGE_COUNT: usize = (MAX_PHYSICAL_ADDRESS / PAGE_SIZE) as usize;
const BITMAP_BYTES: usize = PAGE_COUNT / 8;
const BOOT_INFO_MAGIC: u64 = 0x4942_534F_5453_5552;

#[repr(C)]
#[derive(Clone, Copy)]
struct BootInfo {
    magic: u64,
    version: u32,
    size: u32,
    memory_map_address: u64,
    memory_map_entries: u32,
    memory_map_entry_size: u32,
    boot_drive: u8,
    reserved: [u8; 7],
    framebuffer_address: u64,
    framebuffer_pitch: u32,
    framebuffer_width: u32,
    framebuffer_height: u32,
    framebuffer_bpp: u32,
    framebuffer_reserved: [u32; 2],
}
#[repr(C)]
#[derive(Clone, Copy)]
struct MemoryMapEntry {
    base: u64,
    length: u64,
    region_type: u32,
    attributes: u32,
}

static mut PAGE_BITMAP: [u8; BITMAP_BYTES] = [0xff; BITMAP_BYTES];
static mut ALLOCATED_BITMAP: [u8; BITMAP_BYTES] = [0; BITMAP_BYTES];
static mut ALLOCATION_HEAD_BITMAP: [u8; BITMAP_BYTES] = [0; BITMAP_BYTES];
static mut ALLOCATION_TAIL_BITMAP: [u8; BITMAP_BYTES] = [0; BITMAP_BYTES];
static mut FREE_PAGES: usize = 0;
static mut NEXT_FIT_PAGE: usize = 0;
static mut INITIALIZED: bool = false;
static LOCK: AtomicBool = AtomicBool::new(false);
extern "C" { static __kernel_end: u8; }

struct Guard { restore_interrupts: bool }
impl Guard {
    fn acquire() -> Self {
        let flags: u32;
        unsafe {
            core::arch::asm!("pushfd", "pop {}", out(reg) flags, options(nomem, preserves_flags));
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

pub unsafe fn initialize(boot_info_address: u32) -> Result<(), &'static str> {
    if boot_info_address < 0x1000 || boot_info_address >= 0x10_0000 { return Err("BootInfo address out of range"); }
    let info = unsafe { core::ptr::read_unaligned(boot_info_address as *const BootInfo) };
    if info.magic != BOOT_INFO_MAGIC || !(info.version == 1 && info.size >= 40 || info.version == 2 && info.size >= 72)
        || info.memory_map_entries == 0 || info.memory_map_entries > 64
        || info.memory_map_entry_size != 24
        || info.memory_map_address < 0x1000 || info.memory_map_address >= 0x10_0000
        || info.memory_map_entries as u64 > (0x10_0000 - info.memory_map_address) / 24 {
        return Err("Invalid BIOS memory-map handoff");
    }

    unsafe {
        core::ptr::write_bytes(core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8, 0xff, BITMAP_BYTES);
        core::ptr::write_bytes(core::ptr::addr_of_mut!(ALLOCATED_BITMAP) as *mut u8, 0, BITMAP_BYTES);
        core::ptr::write_bytes(core::ptr::addr_of_mut!(ALLOCATION_HEAD_BITMAP) as *mut u8, 0, BITMAP_BYTES);
        core::ptr::write_bytes(core::ptr::addr_of_mut!(ALLOCATION_TAIL_BITMAP) as *mut u8, 0, BITMAP_BYTES);
        FREE_PAGES = 0;
        NEXT_FIT_PAGE = 0;
    }

    for index in 0..info.memory_map_entries as usize {
        let entry = unsafe { core::ptr::read_unaligned((info.memory_map_address as u32 as *const MemoryMapEntry).add(index)) };
        if entry.region_type != 1 || entry.attributes & 1 == 0 || entry.length == 0 { continue; }
        let Some(end) = entry.base.checked_add(entry.length) else { continue; };
        let start = entry.base.max(0x10_0000);
        let end = end.min(MAX_PHYSICAL_ADDRESS as u64);
        if start >= end { continue; }
        let first = ((start + PAGE_SIZE as u64 - 1) / PAGE_SIZE as u64) as usize;
        let last = (end / PAGE_SIZE as u64) as usize;
        for page in first..last { unsafe { mark_free(page); } }
    }

    let kernel_end = core::ptr::addr_of!(__kernel_end) as u32;
    let reserved_end = kernel_end.max(0x10_0000).min(MAX_PHYSICAL_ADDRESS);
    for page in 0..((reserved_end + PAGE_SIZE - 1) / PAGE_SIZE) as usize {
        unsafe { mark_used(page); }
    }
    if unsafe { FREE_PAGES } == 0 { return Err("No usable physical memory below 512 MiB"); }
    unsafe { INITIALIZED = true; }
    Ok(())
}

unsafe fn mark_free(page: usize) {
    if page >= PAGE_COUNT { return; }
    let bitmap = core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8;
    let slot = unsafe { bitmap.add(page / 8) };
    let mask = 1u8 << (page % 8);
    let value = unsafe { slot.read() };
    if value & mask != 0 { unsafe { slot.write(value & !mask); FREE_PAGES += 1; } }
}
unsafe fn mark_used(page: usize) {
    if page >= PAGE_COUNT { return; }
    let bitmap = core::ptr::addr_of_mut!(PAGE_BITMAP) as *mut u8;
    let slot = unsafe { bitmap.add(page / 8) };
    let mask = 1u8 << (page % 8);
    let value = unsafe { slot.read() };
    if value & mask == 0 { unsafe { slot.write(value | mask); FREE_PAGES -= 1; } }
}
unsafe fn is_free(page: usize) -> bool {
    let bitmap = core::ptr::addr_of!(PAGE_BITMAP) as *const u8;
    unsafe { bitmap.add(page / 8).read() & (1 << (page % 8)) == 0 }
}
unsafe fn is_allocated(page: usize) -> bool {
    let bitmap = core::ptr::addr_of!(ALLOCATED_BITMAP) as *const u8;
    unsafe { bitmap.add(page / 8).read() & (1 << (page % 8)) != 0 }
}
unsafe fn set_allocated(page: usize, value: bool) {
    let bitmap = core::ptr::addr_of_mut!(ALLOCATED_BITMAP) as *mut u8;
    let slot = unsafe { bitmap.add(page / 8) };
    let mask = 1u8 << (page % 8);
    let old = unsafe { slot.read() };
    unsafe { slot.write(if value { old | mask } else { old & !mask }); }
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

pub fn allocate_pages(count: usize) -> Option<u32> {
    if count == 0 || count > PAGE_COUNT || !unsafe { INITIALIZED } { return None; }
    let _guard = Guard::acquire();
    let hint = unsafe { NEXT_FIT_PAGE.min(PAGE_COUNT - 1) };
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
                    return Some(run_start as u32 * PAGE_SIZE);
                }
            } else { run = 0; }
        }
    }
    None
}
pub fn allocate_page() -> Option<u32> { allocate_pages(1) }

pub fn free_pages(address: u32, count: usize) -> bool {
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
    for page in first..end { if !unsafe { is_allocated(page) } { return false; } }
    for page in first..end { unsafe { set_allocated(page, false); mark_free(page); } }
    unsafe {
        set_marker(core::ptr::addr_of_mut!(ALLOCATION_HEAD_BITMAP) as *mut u8, first, false);
        set_marker(core::ptr::addr_of_mut!(ALLOCATION_TAIL_BITMAP) as *mut u8, end - 1, false);
        if first < NEXT_FIT_PAGE { NEXT_FIT_PAGE = first; }
    }
    true
}
pub fn free_page(address: u32) -> bool { free_pages(address, 1) }
pub fn free_page_count() -> usize {
    if !unsafe { INITIALIZED } { return 0; }
    let _guard = Guard::acquire();
    unsafe { FREE_PAGES }
}
pub fn total_managed_pages() -> usize { PAGE_COUNT }

/// Physical allocator stress tests run before paging is enabled, so every
/// returned frame is directly addressable through the initial flat mapping.
pub unsafe fn run_stress_tests() -> bool {
    unsafe {
        let before = free_page_count();
        let Some(run) = allocate_pages(3) else { return false; };
        if run % PAGE_SIZE != 0 || free_pages(run, 2) { return false; }
        if free_pages(run + PAGE_SIZE, 2) { return false; }
        if !free_pages(run, 3) || free_pages(run, 3) { return false; }
        if free_page_count() != before { return false; }

        let Some(reused) = allocate_page() else { return false; };
        if reused % PAGE_SIZE != 0 || !free_page(reused) || free_page_count() != before { return false; }

        let Some(large_run) = allocate_pages(8) else { return false; };
        let valid = large_run % PAGE_SIZE == 0 && free_pages(large_run, 8)
            && !free_pages(large_run, 8) && free_page_count() == before;
        valid
    }
}
