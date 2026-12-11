//! Page-backed bootstrap global allocator. Each allocation owns one 4 KiB
//! physical page; requests larger than one page are rejected until a slab or
//! multi-page virtual allocator is introduced.
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, Ordering};

pub struct PageHeap;
static LOCK: AtomicBool = AtomicBool::new(false);
struct Guard;
impl Guard { fn acquire()->Self { while LOCK.compare_exchange_weak(false,true,Ordering::Acquire,Ordering::Relaxed).is_err(){core::hint::spin_loop();} Self } }
impl Drop for Guard { fn drop(&mut self){LOCK.store(false,Ordering::Release);} }

unsafe impl GlobalAlloc for PageHeap {
    unsafe fn alloc(&self, layout:Layout)->*mut u8 {
        if layout.size()>4096 || layout.align()>4096 { return null_mut(); }
        let _guard=Guard::acquire();
        match crate::memory::allocate_page() { Some(address)=>address as *mut u8, None=>null_mut() }
    }
    unsafe fn dealloc(&self, pointer:*mut u8, layout:Layout) {
        if pointer.is_null() || layout.size()>4096 || layout.align()>4096 { return; }
        let _guard=Guard::acquire();
        let _=crate::memory::free_page(pointer as u64);
    }
}
