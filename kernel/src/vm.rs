//! x86_64 four-level page-table manager.
//! Bootstrap 2 MiB identity mappings are split lazily when a 4 KiB mapping is
//! requested. Page-table pages and optionally data frames have explicit owners.
use core::sync::atomic::{AtomicBool, Ordering};
use crate::memory;

extern "C" { static __kernel_end: u8; }

const PAGE_SIZE: u64 = 4096;
const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const HUGE: u64 = 1 << 7;
const OWNED: u64 = 1 << 9;
const ADDRESS_MASK: u64 = 0x000F_FFFF_FFFF_F000;
const HUGE_2M_MASK: u64 = 0x000F_FFFF_FFE0_0000;
const HUGE_1G_MASK: u64 = 0x000F_FFFF_C000_0000;
static LOCK: AtomicBool = AtomicBool::new(false);

struct Guard { restore_interrupts: bool }
impl Guard {
    fn acquire() -> Self {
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

fn current_root() -> *mut u64 {
    let cr3: u64;
    unsafe { core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags)); }
    (cr3 & ADDRESS_MASK) as *mut u64
}
fn table_pointer(entry: u64) -> *mut u64 { (entry & ADDRESS_MASK) as *mut u64 }

unsafe fn allocate_table() -> Option<u64> {
    if memory::lock_is_held() { crate::serial::write_str("VM table: memory lock already held\n"); }
    crate::serial::write_str("VM table: request physical page\n");
    let page = memory::allocate_page()?;
    crate::serial::write_str("VM table: physical page acquired at 0x");
    crate::serial::write_hex_u64(page);
    crate::serial::write_str("; kernel end 0x");
    crate::serial::write_hex_u64(core::ptr::addr_of!(__kernel_end) as u64);
    crate::serial::write_str("\n");
    if page >= 0x4000_0000 {
        crate::serial::write_str("VM table: frame outside bootstrap identity map\n");
        let _ = memory::free_page(page);
        return None;
    }
    let cr0: u64;
    let cr4: u64;
    unsafe {
        core::arch::asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
        core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
    }
    crate::serial::write_str("VM table: CR0=0x");
    crate::serial::write_hex_u64(cr0);
    crate::serial::write_str(" CR4=0x");
    crate::serial::write_hex_u64(cr4);
    crate::serial::write_str("\\nVM table: probe read\\n");
    unsafe { let _ = core::ptr::read_volatile(page as *const u64); }
    crate::serial::write_str("VM table: probe write\\n");
    unsafe { core::ptr::write_volatile(page as *mut u64, 0); }
    crate::serial::write_str("VM table: probe readback\\n");
    unsafe { let _ = core::ptr::read_volatile(page as *const u64); }
    crate::serial::write_str("VM table: clear page\\n");
    // Use volatile stores for page-table memory: this keeps the operation
    // scalar and avoids compiler-selected bulk memset sequences here.
    unsafe {
        let words = page as *mut u64;
        for index in 0..(PAGE_SIZE as usize / core::mem::size_of::<u64>()) {
            words.add(index).write_volatile(0);
        }
    }
    crate::serial::write_str("VM table: page cleared\\n");
    Some(page)
}

unsafe fn split_1g(entry_slot: *mut u64) -> Option<*mut u64> {
    unsafe {
        let old = entry_slot.read();
        let base = old & HUGE_1G_MASK;
        let flags = (old & 0xFFF & !HUGE) | HUGE | PRESENT;
        let page = allocate_table()?;
        let directory = page as *mut u64;
        for index in 0..512 {
            directory.add(index).write(base + index as u64 * 0x20_0000 | flags);
        }
        entry_slot.write(page | PRESENT | WRITABLE | OWNED);
        Some(directory)
    }
}

unsafe fn split_2m(entry_slot: *mut u64) -> Option<*mut u64> {
    unsafe {
        let old = entry_slot.read();
        let base = old & HUGE_2M_MASK;
        // Bit 7 is PS in a PDE but PAT in a PTE; do not carry it across.
        let flags = (old & 0xFFF & !HUGE) | PRESENT;
        let page = allocate_table()?;
        let table = page as *mut u64;
        for index in 0..512 {
            table.add(index).write(base + index as u64 * PAGE_SIZE | flags);
        }
        entry_slot.write(page | PRESENT | WRITABLE | OWNED);
        Some(table)
    }
}

unsafe fn ensure_child(entry_slot: *mut u64) -> Option<*mut u64> {
    unsafe {
        let mut entry = entry_slot.read();
        if entry & PRESENT == 0 {
            let page = allocate_table()?;
            entry = page | PRESENT | WRITABLE | OWNED;
            entry_slot.write(entry);
        }
        Some(table_pointer(entry))
    }
}

fn canonical(address: u64) -> bool {
    let upper = address >> 48;
    let sign = (address >> 47) & 1;
    if sign == 0 { upper == 0 } else { upper == 0xFFFF }
}

/// Map an existing physical page. The caller retains responsibility for it.
pub fn map_page(virtual_address: u64, physical_address: u64, flags: u64) -> bool {
    if virtual_address % PAGE_SIZE != 0 || physical_address % PAGE_SIZE != 0
        || !canonical(virtual_address) || physical_address >= 0x4000_0000 { return false; }
    crate::serial::write_str("VM map: acquire lock\n");
    let _guard = Guard::acquire();
    crate::serial::write_str("VM map: lock acquired\n");
    unsafe {
        let pml4 = current_root();
        crate::serial::write_str("VM map: root read\n");
        let pml4_slot = pml4.add(((virtual_address >> 39) & 0x1FF) as usize);
        let Some(pdpt) = ensure_child(pml4_slot) else { crate::serial::write_str("VM map: PML4 alloc failed\n"); return false; };
        crate::serial::write_str("VM map: PDPT ready\n");
        let pdpt_slot = pdpt.add(((virtual_address >> 30) & 0x1FF) as usize);
        let pd = if pdpt_slot.read() & HUGE != 0 {
            let Some(split) = split_1g(pdpt_slot) else { return false; };
            split
        } else {
            let Some(child) = ensure_child(pdpt_slot) else { return false; };
            child
        };
        crate::serial::write_str("VM map: PD ready\n");
        let pd_slot = pd.add(((virtual_address >> 21) & 0x1FF) as usize);
        let pt = if pd_slot.read() & HUGE != 0 {
            let Some(split) = split_2m(pd_slot) else { return false; };
            split
        } else {
            let Some(child) = ensure_child(pd_slot) else { return false; };
            child
        };
        crate::serial::write_str("VM map: PT ready\n");
        let pte = pt.add(((virtual_address >> 12) & 0x1FF) as usize);
        if pte.read() & PRESENT != 0 { return false; }
        pte.write((physical_address & ADDRESS_MASK) | PRESENT | (flags & (WRITABLE | USER)));
        core::arch::asm!("invlpg [{}]", in(reg) virtual_address, options(nostack, preserves_flags));
    }
    crate::serial::write_str("VM map: complete\n");
    true
}

/// Allocate a frame and map it with allocator ownership attached to the PTE.
pub fn map_owned_page(virtual_address: u64, flags: u64) -> bool {
    crate::serial::write_str("VM owned: allocate frame\n");
    let Some(physical) = memory::allocate_page() else { crate::serial::write_str("VM owned: frame alloc failed\n"); return false; };
    crate::serial::write_str("VM owned: frame allocated\n");
    if !map_page(virtual_address, physical, flags) {
        let _ = memory::free_page(physical);
        return false;
    }
    crate::serial::write_str("VM owned: mark PTE\n");
    let _guard = Guard::acquire();
    unsafe {
        let pml4 = current_root();
        let pdpt = table_pointer(pml4.add(((virtual_address >> 39) & 0x1FF) as usize).read());
        let pd = table_pointer(pdpt.add(((virtual_address >> 30) & 0x1FF) as usize).read());
        let pt = table_pointer(pd.add(((virtual_address >> 21) & 0x1FF) as usize).read());
        let pte = pt.add(((virtual_address >> 12) & 0x1FF) as usize);
        pte.write(pte.read() | OWNED);
    }
    true
}

pub fn translate(virtual_address: u64) -> Option<u64> {
    if !canonical(virtual_address) { return None; }
    let _guard = Guard::acquire();
    unsafe {
        let pml4 = current_root();
        let e4 = pml4.add(((virtual_address >> 39) & 0x1FF) as usize).read();
        if e4 & PRESENT == 0 { return None; }
        let pdpt = table_pointer(e4);
        let e3 = pdpt.add(((virtual_address >> 30) & 0x1FF) as usize).read();
        if e3 & PRESENT == 0 { return None; }
        if e3 & HUGE != 0 { return Some((e3 & HUGE_1G_MASK) | (virtual_address & 0x3FFF_FFFF)); }
        let pd = table_pointer(e3);
        let e2 = pd.add(((virtual_address >> 21) & 0x1FF) as usize).read();
        if e2 & PRESENT == 0 { return None; }
        if e2 & HUGE != 0 { return Some((e2 & HUGE_2M_MASK) | (virtual_address & 0x1F_FFFF)); }
        let pt = table_pointer(e2);
        let e1 = pt.add(((virtual_address >> 12) & 0x1FF) as usize).read();
        if e1 & PRESENT == 0 { return None; }
        Some((e1 & ADDRESS_MASK) | (virtual_address & 0xFFF))
    }
}

unsafe fn table_empty(table: *mut u64) -> bool {
    unsafe {
        for index in 0..512 { if table.add(index).read() & PRESENT != 0 { return false; } }
        true
    }
}

/// Remove a 4 KiB mapping. Allocator-owned data and empty owned page tables
/// are returned to the physical allocator; bootstrap page tables are retained.
pub fn unmap_page(virtual_address: u64) -> bool {
    if virtual_address % PAGE_SIZE != 0 || !canonical(virtual_address) { return false; }
    let _guard = Guard::acquire();
    unsafe {
        let pml4 = current_root();
        let pml4_slot = pml4.add(((virtual_address >> 39) & 0x1FF) as usize);
        let e4 = pml4_slot.read();
        if e4 & PRESENT == 0 { return false; }
        let pdpt = table_pointer(e4);
        let pdpt_slot = pdpt.add(((virtual_address >> 30) & 0x1FF) as usize);
        let e3 = pdpt_slot.read();
        if e3 & PRESENT == 0 || e3 & HUGE != 0 { return false; }
        let pd = table_pointer(e3);
        let pd_slot = pd.add(((virtual_address >> 21) & 0x1FF) as usize);
        let e2 = pd_slot.read();
        if e2 & PRESENT == 0 || e2 & HUGE != 0 { return false; }
        let pt = table_pointer(e2);
        let pte_slot = pt.add(((virtual_address >> 12) & 0x1FF) as usize);
        let pte = pte_slot.read();
        if pte & PRESENT == 0 { return false; }
        pte_slot.write(0);
        core::arch::asm!("invlpg [{}]", in(reg) virtual_address, options(nostack, preserves_flags));
        if pte & OWNED != 0 { let _ = memory::free_page(pte & ADDRESS_MASK); }

        if e2 & OWNED != 0 && table_empty(pt) {
            pd_slot.write(0);
            let _ = memory::free_page(e2 & ADDRESS_MASK);
        }
        if e3 & OWNED != 0 && table_empty(pd) {
            pdpt_slot.write(0);
            let _ = memory::free_page(e3 & ADDRESS_MASK);
        }
        if e4 & OWNED != 0 && table_empty(pdpt) {
            pml4_slot.write(0);
            let _ = memory::free_page(e4 & ADDRESS_MASK);
        }
    }
    true
}

pub unsafe fn run_stress_test() -> bool {
    unsafe {
        let before = memory::free_page_count();
        const TEST_VIRTUAL: u64 = 0x4000_0000;
        crate::serial::write_str("VM test: allocate/map\n");
        if !map_owned_page(TEST_VIRTUAL, WRITABLE) { crate::serial::write_str("VM test: map failed\n"); return false; }
        crate::serial::write_str("VM test: translate\n");
        let Some(physical) = translate(TEST_VIRTUAL) else { crate::serial::write_str("VM test: translate failed\n"); return false; };
        crate::serial::write_str("VM test: access\n");
        (TEST_VIRTUAL as *mut u64).write_volatile(0x5255_5354_4F53_3634);
        if (TEST_VIRTUAL as *const u64).read_volatile() != 0x5255_5354_4F53_3634 { crate::serial::write_str("VM test: data mismatch\n"); return false; }
        crate::serial::write_str("VM test: unmap\n");
        if physical % PAGE_SIZE != 0 || !unmap_page(TEST_VIRTUAL) { crate::serial::write_str("VM test: unmap failed\n"); return false; }
        crate::serial::write_str("VM test: verify reclaim\n");
        if translate(TEST_VIRTUAL).is_some() || unmap_page(TEST_VIRTUAL) { crate::serial::write_str("VM test: stale mapping\n"); return false; }
        memory::free_page_count() == before
    }
}
