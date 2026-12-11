//! Minimal 16550-compatible COM1 serial driver.
//!
//! This is intentionally polling-based until interrupts and a scheduler exist.

const COM1: u16 = 0x3F8;

#[inline]
unsafe fn outb(port: u16, value: u8) {
    // SAFETY: caller ensures the I/O port is valid for the platform.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

#[inline]
unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: caller ensures the I/O port is valid for the platform.
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

/// Configure COM1 for 38400 baud, 8 data bits, no parity, one stop bit.
pub fn initialize() {
    // SAFETY: COM1 is the conventional first PC UART; this driver owns it.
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

fn transmit_ready() -> bool {
    // SAFETY: reading the COM1 line-status register on PC-compatible hardware.
    unsafe { inb(COM1 + 5) & 0x20 != 0 }
}

pub fn write_byte(byte: u8) {
    for _ in 0..1_000_000 {
        if transmit_ready() {
            // SAFETY: COM1 transmit holding register.
            unsafe { outb(COM1, byte); }
            return;
        }
        core::hint::spin_loop();
    }
}

pub fn write_str(text: &str) {
    for byte in text.bytes() {
        if byte == b'\n' {
            write_byte(b'\r');
        }
        write_byte(byte);
    }
}

pub fn write_u32(mut value: u32) {
    let mut buffer = [0u8; 10];
    let mut cursor = buffer.len();
    if value == 0 {
        write_byte(b'0');
        return;
    }
    while value > 0 {
        cursor -= 1;
        buffer[cursor] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    for byte in &buffer[cursor..] {
        write_byte(*byte);
    }
}
