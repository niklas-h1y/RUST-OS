//! Page-backed Rust global allocator with contiguous multi-page support.
//! Small allocations currently consume one page each; a slab cache is a later
//! optimization, while correctness and ownership checks take priority.
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, Ordering};
use crate::memory::PAGE_SIZE;

pub struct PageHeap;
static LOCK: AtomicBool = AtomicBool::new(false);
struct Guard;
impl Guard {
    fn acquire() -> Self {
        while LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        Self
    }
}
impl Drop for Guard { fn drop(&mut self) { LOCK.store(false, Ordering::Release); } }

unsafe impl GlobalAlloc for PageHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() as u64 > PAGE_SIZE { return null_mut(); }
        let bytes = layout.size().max(1) as u64;
        let pages = ((bytes + PAGE_SIZE - 1) / PAGE_SIZE) as usize;
        let _guard = Guard::acquire();
        match crate::memory::allocate_pages(pages) {
            Some(address) => address as *mut u8,
            None => null_mut(),
        }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if pointer.is_null() || layout.align() as u64 > PAGE_SIZE { return; }
        let bytes = layout.size().max(1) as u64;
        let pages = ((bytes + PAGE_SIZE - 1) / PAGE_SIZE) as usize;
        let _guard = Guard::acquire();
        let _ = crate::memory::free_pages(pointer as u64, pages);
    }
}
