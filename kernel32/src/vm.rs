//! 32-bit non-PAE paging: a 512 MiB identity map plus owned dynamic tables.
use core::sync::atomic::{AtomicBool, Ordering};
use crate::memory;

const PAGE_SIZE: u32 = 4096;
const PRESENT: u32 = 1;
const WRITABLE: u32 = 2;
const USER: u32 = 4;
const OWNED: u32 = 1 << 9;
const IDENTITY_MIB: usize = 512;
const IDENTITY_TABLE_COUNT: usize = IDENTITY_MIB / 4;

// x86 requires the physical page directory and every page table to be
// aligned to 4 KiB. Rust's default alignment for [u32; 1024] is only 4 bytes.
#[repr(align(4096))]
struct AlignedPageTable([u32; 1024]);

static mut PAGE_DIRECTORY: AlignedPageTable = AlignedPageTable([0; 1024]);
static mut IDENTITY_TABLES: [AlignedPageTable; IDENTITY_TABLE_COUNT] =
    [const { AlignedPageTable([0; 1024]) }; IDENTITY_TABLE_COUNT];
static LOCK: AtomicBool = AtomicBool::new(false);
static mut ACTIVE: bool = false;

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

pub unsafe fn initialize() {
    unsafe {
        let directory = core::ptr::addr_of_mut!(PAGE_DIRECTORY).cast::<AlignedPageTable>().cast::<u32>();
        let tables = core::ptr::addr_of_mut!(IDENTITY_TABLES).cast::<AlignedPageTable>().cast::<u32>();
        crate::serial_write("i686 VM init: page structures located and aligned\n");
        core::ptr::write_bytes(directory, 0, 1024);
        crate::serial_write("i686 VM init: directory cleared\n");
        for table_index in 0..IDENTITY_TABLE_COUNT {
            let table = tables.add(table_index * 1024);
            for entry in 0..1024 {
                let physical = (table_index as u32 * 4 * 1024 * 1024) + (entry as u32 * PAGE_SIZE);
                table.add(entry).write(physical | PRESENT | WRITABLE);
            }
            directory.add(table_index).write(table as u32 | PRESENT | WRITABLE);
            if table_index == 0 || table_index == IDENTITY_TABLE_COUNT / 2 || table_index + 1 == IDENTITY_TABLE_COUNT {
                crate::serial_write("i686 VM init: identity map progress\n");
            }
        }
        crate::serial_write("i686 VM init: identity map populated\n");
        let cr3 = directory as u32;
        if cr3 & 0xFFF != 0 {
            crate::serial_write("i686 VM init: ERROR page directory is not 4 KiB aligned\n");
            return;
        }
        crate::serial_write("i686 VM init: loading CR3\n");
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack, preserves_flags));
        crate::serial_write("i686 VM init: CR3 loaded\n");
        let cr0: u32;
        core::arch::asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
        core::arch::asm!("mov cr0, {}", in(reg) (cr0 | (1 << 31) | (1 << 16)), options(nostack, preserves_flags));
        ACTIVE = true;
        crate::serial_write("i686 VM init: paging enabled\n");
    }
}

pub fn is_active() -> bool { unsafe { ACTIVE } }

fn table_pointer(directory_entry: u32) -> *mut u32 {
    (directory_entry & 0xFFFF_F000) as *mut u32
}

fn ensure_table(directory_index: usize) -> Option<*mut u32> {
    unsafe {
        let directory = core::ptr::addr_of_mut!(PAGE_DIRECTORY).cast::<u32>();
        let slot = directory.add(directory_index);
        let entry = slot.read();
        if entry & PRESENT != 0 { return Some(table_pointer(entry)); }
        let page = memory::allocate_page()?;
        core::ptr::write_bytes(page as *mut u8, 0, PAGE_SIZE as usize);
        slot.write(page | PRESENT | WRITABLE | OWNED);
        Some(page as *mut u32)
    }
}

/// Map an existing physical page. The mapping does not take ownership of it.
pub fn map_page(virtual_address: u32, physical_address: u32, flags: u32) -> bool {
    if !unsafe { ACTIVE } || virtual_address % PAGE_SIZE != 0 || physical_address % PAGE_SIZE != 0
        { return false; }
    let _guard = Guard::acquire();
    let directory_index = (virtual_address >> 22) as usize;
    let table_index = ((virtual_address >> 12) & 0x3FF) as usize;
    let Some(table) = ensure_table(directory_index) else { return false; };
    unsafe {
        let pte = table.add(table_index);
        if pte.read() & PRESENT != 0 { return false; }
        pte.write(physical_address | PRESENT | (flags & (WRITABLE | USER)));
        core::arch::asm!("invlpg [{}]", in(reg) virtual_address, options(nostack, preserves_flags));
    }
    true
}

/// Allocate a physical frame and map it; unmap_page will release that frame.
pub fn map_owned_page(virtual_address: u32, flags: u32) -> bool {
    let Some(physical) = memory::allocate_page() else { return false; };
    if map_page(virtual_address, physical, flags) {
        let _guard = Guard::acquire();
        unsafe {
            let directory = core::ptr::addr_of!(PAGE_DIRECTORY).cast::<u32>();
            let pde = directory.add((virtual_address >> 22) as usize).read();
            let table = table_pointer(pde);
            let pte = table.add(((virtual_address >> 12) & 0x3FF) as usize);
            pte.write(pte.read() | OWNED);
        }
        true
    } else {
        let _ = memory::free_page(physical);
        false
    }
}

pub fn translate(virtual_address: u32) -> Option<u32> {
    if !unsafe { ACTIVE } { return None; }
    unsafe {
        let directory = core::ptr::addr_of!(PAGE_DIRECTORY).cast::<u32>();
        let pde = directory.add((virtual_address >> 22) as usize).read();
        if pde & PRESENT == 0 { return None; }
        let table = table_pointer(pde);
        let pte = table.add(((virtual_address >> 12) & 0x3FF) as usize).read();
        if pte & PRESENT == 0 { return None; }
        Some((pte & 0xFFFF_F000) | (virtual_address & 0xFFF))
    }
}

/// Remove a mapping, release an owned data frame, and reclaim an empty
/// dynamically allocated page table. Bootstrap identity tables are permanent.
pub fn unmap_page(virtual_address: u32) -> bool {
    if !unsafe { ACTIVE } || virtual_address % PAGE_SIZE != 0 { return false; }
    let _guard = Guard::acquire();
    unsafe {
        let directory = core::ptr::addr_of_mut!(PAGE_DIRECTORY).cast::<u32>();
        let pde_slot = directory.add((virtual_address >> 22) as usize);
        let pde = pde_slot.read();
        if pde & PRESENT == 0 { return false; }
        let table = table_pointer(pde);
        let pte_slot = table.add(((virtual_address >> 12) & 0x3FF) as usize);
        let pte = pte_slot.read();
        if pte & PRESENT == 0 { return false; }
        pte_slot.write(0);
        core::arch::asm!("invlpg [{}]", in(reg) virtual_address, options(nostack, preserves_flags));
        if pte & OWNED != 0 { let _ = memory::free_page(pte & 0xFFFF_F000); }

        if pde & OWNED != 0 {
            let mut any_present = false;
            for index in 0..1024 {
                if table.add(index).read() & PRESENT != 0 { any_present = true; break; }
            }
            if !any_present {
                pde_slot.write(0);
                let _ = memory::free_page(pde & 0xFFFF_F000);
            }
        }
    }
    true
}

pub unsafe fn run_stress_test() -> bool {
    unsafe {
        let before = memory::free_page_count();
        const TEST_VIRTUAL: u32 = 0xC000_0000;
        crate::serial_write("i686 VM test: map\n");
        if !map_owned_page(TEST_VIRTUAL, WRITABLE) { crate::serial_write("i686 VM test: map failed\n"); return false; }
        crate::serial_write("i686 VM test: translate\n");
        let Some(physical) = translate(TEST_VIRTUAL) else { crate::serial_write("i686 VM test: translate failed\n"); return false; };
        crate::serial_write("i686 VM test: access\n");
        (TEST_VIRTUAL as *mut u32).write_volatile(0x5255_5354);
        if (TEST_VIRTUAL as *const u32).read_volatile() != 0x5255_5354 { crate::serial_write("i686 VM test: data mismatch\n"); return false; }
        crate::serial_write("i686 VM test: unmap\n");
        if physical % PAGE_SIZE != 0 || !unmap_page(TEST_VIRTUAL) { crate::serial_write("i686 VM test: unmap failed\n"); return false; }
        if translate(TEST_VIRTUAL).is_some() || unmap_page(TEST_VIRTUAL) { crate::serial_write("i686 VM test: stale mapping\n"); return false; }
        memory::free_page_count() == before
    }
}


/// Map the BIOS VBE linear framebuffer into a reserved high virtual window.
/// The framebuffer is device memory and is accessed only through this window.
pub fn map_framebuffer(physical_address: u32, byte_len: usize) -> bool {
    if !unsafe { ACTIVE } || physical_address == 0 || byte_len == 0 { return false; }
    const WINDOW: u32 = 0xE000_0000;
    let start = physical_address & !(PAGE_SIZE - 1);
    let offset = physical_address - start;
    let Some(span) = byte_len.checked_add(offset as usize) else { return false; };
    let Some(rounded) = span.checked_add(PAGE_SIZE as usize - 1) else { return false; };
    let pages = rounded / PAGE_SIZE as usize;
    if pages == 0 || pages > 4096 { return false; }
    for index in 0..pages {
        let Some(physical) = start.checked_add(index as u32 * PAGE_SIZE) else { return false; };
        let Some(virtual_address) = WINDOW.checked_add(index as u32 * PAGE_SIZE) else { return false; };
        if !map_page(virtual_address, physical, WRITABLE) { return false; }
    }
    true
}
