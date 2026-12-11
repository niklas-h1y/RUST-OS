#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

use core::panic::PanicInfo;

const COM1: u16 = 0x3F8;
const VGA_BUFFER: *mut u16 = 0xB8000 as *mut u16;
const VGA_WIDTH: usize = 80;
const VGA_HEIGHT: usize = 25;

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

fn serial_byte(byte: u8) {
    for _ in 0..100_000 {
        if unsafe { inb(COM1 + 5) } & 0x20 != 0 {
            unsafe { outb(COM1, byte); }
            return;
        }
        core::hint::spin_loop();
    }
}

fn serial_write(text: &str) {
    for byte in text.bytes() {
        if byte == b'\n' { serial_byte(b'\r'); }
        serial_byte(byte);
    }
}

fn vga_clear() {
    // SAFETY: VGA text memory is mapped at the legacy physical address in BIOS mode.
    unsafe {
        for i in 0..(VGA_WIDTH * VGA_HEIGHT) {
            core::ptr::write_volatile(VGA_BUFFER.add(i), 0x0F20);
        }
    }
}

fn vga_write(text: &str, row: usize, column: usize, color: u8) {
    let mut x = column;
    let mut y = row;
    for byte in text.bytes() {
        if byte == b'\n' {
            y += 1;
            x = 0;
            continue;
        }
        if y >= VGA_HEIGHT || x >= VGA_WIDTH { break; }
        let cell = ((color as u16) << 8) | byte as u16;
        // SAFETY: bounded coordinates within the 80x25 VGA text buffer.
        unsafe { core::ptr::write_volatile(VGA_BUFFER.add(y * VGA_WIDTH + x), cell); }
        x += 1;
    }
}

fn display(text: &str, row: usize, color: u8) {
    vga_write(text, row, 2, color);
    serial_write(text);
}

fn halt() -> ! {
    loop {
        // SAFETY: halt the processor until the next reset.
        unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); }
    }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    serial_init();
    vga_clear();
    vga_write("RUST-OS | 32-BIT KERNEL", 1, 2, 0x0B);
    vga_write("==============================================", 2, 2, 0x0B);
    display("RUST-OS 32-bit kernel 0.1.0", 4, 0x0F);
    display("Independent i686 kernel entry reached.", 6, 0x0A);
    display("BIOS boot and protected-mode handoff: OK", 8, 0x0A);
    display("Basic VGA text output: OK", 9, 0x0A);
    display("Next: interrupts, timer and physical memory.", 12, 0x0E);
    vga_write("Kernel is running. CPU halted safely.", 22, 2, 0x07);
    serial_write("\nKernel reached stable halt state.\n");
    halt()
}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    serial_write("\nRUST-OS 32-bit kernel panic.\n");
    vga_write("KERNEL PANIC - system halted", 24, 2, 0x4F);
    halt()
}
