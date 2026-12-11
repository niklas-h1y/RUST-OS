#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

use core::panic::PanicInfo;

const COM1: u16 = 0x3F8;

unsafe fn outb(port: u16, value: u8) {
    // SAFETY: ring-0 access to the selected legacy serial port.
    unsafe { core::arch::asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags)); }
}

unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: ring-0 access to the selected legacy serial port.
    unsafe { core::arch::asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags)); }
    value
}

fn serial_init() {
    unsafe {
        outb(COM1 + 1, 0x00);
        outb(COM1 + 3, 0x80);
        outb(COM1, 0x03);
        outb(COM1 + 1, 0x00);
        outb(COM1 + 3, 0x03);
        outb(COM1 + 2, 0xC7);
        outb(COM1 + 4, 0x0B);
    }
}

fn write_byte(byte: u8) {
    for _ in 0..100_000 {
        if unsafe { inb(COM1 + 5) } & 0x20 != 0 {
            unsafe { outb(COM1, byte); }
            return;
        }
        core::hint::spin_loop();
    }
}

fn write(text: &str) {
    for byte in text.bytes() {
        if byte == b'\n' { write_byte(b'\r'); }
        write_byte(byte);
    }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    serial_init();
    write("\nRUST-OS 32-bit kernel 0.1.0\n");
    write("--------------------------------\n");
    write("Independent i686 kernel entry reached.\n");
    write("Next: protected-mode boot stage and memory manager.\n");
    write("CPU halted safely.\n");
    loop {
        // SAFETY: freestanding ring-0 kernel entry point.
        unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); }
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    write("\nRUST-OS 32-bit kernel panic.\n");
    loop {
        // SAFETY: panic handler runs in ring 0.
        unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); }
    }
}
