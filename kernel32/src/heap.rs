//! i686 reclaiming slab allocator for small objects and contiguous page runs
//! for large allocations. All metadata is stored in the slab's own page.
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::{null_mut, read, write};
use core::sync::atomic::{AtomicBool, Ordering};
use crate::memory::{self, PAGE_SIZE};

const SLAB_MAGIC: u32 = 0x534C_4142;
const CLASS_SIZES: [usize; 8] = [16, 32, 64, 128, 256, 512, 1024, 2048];

#[repr(C)]
struct Slab {
    magic: u32,
    class_index: u8,
    _reserved: u8,
    slot_count: u16,
    free_count: u16,
    data_offset: u16,
    next: *mut Slab,
    bitmap: [u32; 8],
}

pub struct PageHeap;
static LOCK: AtomicBool = AtomicBool::new(false);
static mut FREE_SLABS: [*mut Slab; CLASS_SIZES.len()] = [null_mut(); CLASS_SIZES.len()];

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

fn class_for(layout: Layout) -> Option<usize> {
    let required = layout.size().max(1).max(layout.align());
    CLASS_SIZES.iter().position(|size| *size >= required)
}
fn align_up(value: usize, alignment: usize) -> usize {
    (value + alignment - 1) & !(alignment - 1)
}

unsafe fn remove_free_slab(class: usize, target: *mut Slab) {
    unsafe {
        let mut link = core::ptr::addr_of_mut!(FREE_SLABS).cast::<*mut Slab>().add(class);
        while !(*link).is_null() {
            if *link == target {
                *link = (*target).next;
                (*target).next = null_mut();
                return;
            }
            link = core::ptr::addr_of_mut!((**link).next);
        }
    }
}
unsafe fn push_free_slab(class: usize, slab: *mut Slab) {
    unsafe {
        let head = core::ptr::addr_of_mut!(FREE_SLABS).cast::<*mut Slab>().add(class);
        (*slab).next = *head;
        *head = slab;
    }
}
unsafe fn allocate_from_slab(slab: *mut Slab, class_size: usize) -> *mut u8 {
    unsafe {
        for index in 0..(*slab).slot_count as usize {
            let word = index / 32;
            let bit = 1u32 << (index % 32);
            if (*slab).bitmap[word] & bit == 0 {
                (*slab).bitmap[word] |= bit;
                (*slab).free_count -= 1;
                return (slab as usize + (*slab).data_offset as usize + index * class_size) as *mut u8;
            }
        }
        null_mut()
    }
}
unsafe fn allocate_slab_object(class: usize) -> *mut u8 {
    unsafe {
        let class_size = CLASS_SIZES[class];
        let head = core::ptr::addr_of_mut!(FREE_SLABS).cast::<*mut Slab>().add(class);
        let mut slab = *head;
        while !slab.is_null() {
            if (*slab).free_count != 0 {
                let result = allocate_from_slab(slab, class_size);
                if (*slab).free_count == 0 { remove_free_slab(class, slab); }
                return result;
            }
            slab = (*slab).next;
        }

        let Some(page) = memory::allocate_page() else { return null_mut(); };
        let offset = align_up(core::mem::size_of::<Slab>(), class_size);
        let slots = (PAGE_SIZE as usize - offset) / class_size;
        if slots == 0 || slots > 256 { let _ = memory::free_page(page); return null_mut(); }
        let slab = page as *mut Slab;
        write(slab, Slab {
            magic: SLAB_MAGIC, class_index: class as u8, _reserved: 0,
            slot_count: slots as u16, free_count: slots as u16,
            data_offset: offset as u16, next: null_mut(), bitmap: [0; 8],
        });
        push_free_slab(class, slab);
        let result = allocate_from_slab(slab, class_size);
        if (*slab).free_count == 0 { remove_free_slab(class, slab); }
        result
    }
}
unsafe fn deallocate_slab_object(pointer: *mut u8) -> bool {
    unsafe {
        let page = (pointer as usize & !(PAGE_SIZE as usize - 1)) as *mut Slab;
        if read(core::ptr::addr_of!((*page).magic)) != SLAB_MAGIC { return false; }
        let class = (*page).class_index as usize;
        if class >= CLASS_SIZES.len() { return true; }
        let class_size = CLASS_SIZES[class];
        let offset = pointer as usize - page as usize;
        let data_offset = (*page).data_offset as usize;
        if offset < data_offset { return true; }
        let relative = offset - data_offset;
        if relative % class_size != 0 { return true; }
        let index = relative / class_size;
        if index >= (*page).slot_count as usize { return true; }
        let word = index / 32;
        let bit = 1u32 << (index % 32);
        if (*page).bitmap[word] & bit == 0 { return true; }

        let was_full = (*page).free_count == 0;
        (*page).bitmap[word] &= !bit;
        (*page).free_count += 1;
        if (*page).free_count == (*page).slot_count {
            if !was_full { remove_free_slab(class, page); }
            (*page).magic = 0;
            let _ = memory::free_page(page as u32);
        } else if was_full {
            push_free_slab(class, page);
        }
        true
    }
}

unsafe impl GlobalAlloc for PageHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() as u32 > PAGE_SIZE { return null_mut(); }
        let _guard = Guard::acquire();
        if let Some(class) = class_for(layout) { return unsafe { allocate_slab_object(class) }; }
        let bytes = layout.size().max(1) as u32;
        let pages = ((bytes + PAGE_SIZE - 1) / PAGE_SIZE) as usize;
        match memory::allocate_pages(pages) { Some(address) => address as *mut u8, None => null_mut() }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if pointer.is_null() { return; }
        let _guard = Guard::acquire();
        if unsafe { deallocate_slab_object(pointer) } { return; }
        if layout.align() as u32 > PAGE_SIZE { return; }
        let bytes = layout.size().max(1) as u32;
        let pages = ((bytes + PAGE_SIZE - 1) / PAGE_SIZE) as usize;
        let _ = memory::free_pages(pointer as u32, pages);
    }
}

/// Exercises slab reuse, alignment, large contiguous runs, exhaustion and
/// invalid/double frees before paging is enabled.
fn stress_failure(message: &str) -> bool { crate::serial_write(message); false }

pub unsafe fn run_stress_tests(allocator: &PageHeap) -> bool {
    unsafe {
        let small = Layout::from_size_align(48, 16).unwrap();
        let before = memory::free_page_count();
        let a = allocator.alloc(small);
        let b = allocator.alloc(small);
        let c = allocator.alloc(small);
        if a.is_null() || b.is_null() || c.is_null() { return stress_failure("i686 allocator stress: small allocation failed\n"); }
        if a as usize % 16 != 0 || b as usize % 16 != 0 || c as usize % 16 != 0 { return stress_failure("i686 allocator stress: small alignment failed\n"); }
        if (a as usize & !(PAGE_SIZE as usize - 1)) != (b as usize & !(PAGE_SIZE as usize - 1))
            || (a as usize & !(PAGE_SIZE as usize - 1)) != (c as usize & !(PAGE_SIZE as usize - 1)) { return stress_failure("i686 allocator stress: small slab sharing failed\n"); }
        if memory::free_page_count() + 1 != before { return stress_failure("i686 allocator stress: small page accounting failed\n"); }
        allocator.dealloc(a.add(1), small);
        if memory::free_page_count() + 1 != before { return stress_failure("i686 allocator stress: invalid small free changed accounting\n"); }
        allocator.dealloc(a, small);
        allocator.dealloc(a, small);
        allocator.dealloc(b, small);
        allocator.dealloc(c, small);
        if memory::free_page_count() != before { return stress_failure("i686 allocator stress: small slab reclaim failed\n"); }

        let large = Layout::from_size_align(8192, 4096).unwrap();
        let p = allocator.alloc(large);
        if p.is_null() || p as usize % 4096 != 0 { return stress_failure("i686 allocator stress: large allocation/alignment failed\n"); }
        let after_large = memory::free_page_count();
        if after_large + 2 != before { return stress_failure("i686 allocator stress: large run accounting failed\n"); }
        allocator.dealloc(p.add(4096), large);
        if memory::free_page_count() != after_large { return stress_failure("i686 allocator stress: partial large free changed accounting\n"); }
        allocator.dealloc(p, large);
        allocator.dealloc(p, large);
        if memory::free_page_count() != before { return stress_failure("i686 allocator stress: large run free/double-free failed\n"); }

        let exhaustion_layout = Layout::from_size_align(2048, 8).unwrap();
        let mut head: *mut u8 = null_mut();
        let mut allocations = 0usize;
        loop {
            let item = allocator.alloc(exhaustion_layout);
            if item.is_null() { break; }
            (item as *mut *mut u8).write(head);
            head = item;
            allocations += 1;
        }
        if allocations == 0 { return stress_failure("i686 allocator stress: slab exhaustion did not allocate\n"); }
        while !head.is_null() {
            let next = (head as *mut *mut u8).read();
            allocator.dealloc(head, exhaustion_layout);
            head = next;
        }
        if memory::free_page_count() != before { return stress_failure("i686 allocator stress: slab exhaustion did not reclaim\n"); }
        let reused = allocator.alloc(small);
        if reused.is_null() { return stress_failure("i686 allocator stress: slab reuse failed\n"); }
        allocator.dealloc(reused, small);
        if memory::free_page_count() == before { true } else { stress_failure("i686 allocator stress: reuse did not reclaim slab\\n") }
    }
}
