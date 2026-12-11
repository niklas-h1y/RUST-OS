#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

//! RUST-OS kernel: the first freestanding x86_64 foundation.
//!
//! The initial milestone deliberately keeps the hardware surface small:
//! establish a predictable entry point, initialize serial diagnostics,
//! and stop safely. A Rust-native boot stage will provide this entry point
//! in a later milestone.

mod serial;

use core::panic::PanicInfo;

/// Kernel entry point.
///
/// The future RUST-OS boot stage will transfer control here after setting up
/// the CPU execution environment and a valid stack.
#[no_mangle]
pub extern "C" fn _start() -> ! {
    serial::initialize();
    serial::write_str("\n");
    serial::write_str("RUST-OS | kernel 0.1.0\n");
    serial::write_str("----------------------------------------\n");
    serial::write_str("Rust x86_64 kernel entry reached.\n");
    serial::write_str("Boot foundation: online\n");
    serial::write_str("Next: memory map, exceptions, and interrupts.\n");
    serial::write_str("\nCPU halted safely.\n");

    loop {
        // Until an interrupt controller is installed, keep interrupts disabled
        // and halt instead of spinning and wasting the host CPU.
        // SAFETY: HLT is valid at this ring-0 kernel entry point.
        unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); }
    }
}

#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    serial::write_str("\n*** RUST-OS KERNEL PANIC ***\n");
    if let Some(location) = info.location() {
        serial::write_str("Source: ");
        serial::write_str(location.file());
        serial::write_str(":");
        serial::write_u32(location.line());
        serial::write_str("\n");
    }
    loop {
        // SAFETY: the panic handler runs in the kernel; halting avoids a
        // secondary fault or a busy loop while preserving the diagnostic.
        unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); }
    }
}
