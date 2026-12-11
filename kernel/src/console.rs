//! VGA text-mode console for the legacy PC display path.
//!
//! The driver is deliberately tiny and uses volatile writes because the VGA
//! text buffer is device memory. UEFI/GOP framebuffer support will be a
//! separate backend; this module is for the BIOS-compatible VGA text mode.

use core::ptr::{read_volatile, write_volatile};

const WIDTH: usize = 80;
const HEIGHT: usize = 25;
const VGA_BUFFER: *mut u16 = 0xb8000 as *mut u16;
const DEFAULT_COLOR: u8 = 0x0f;
const HEADER_COLOR: u8 = 0x0b;
const MUTED_COLOR: u8 = 0x08;

static mut COLUMN: usize = 0;
static mut ROW: usize = 0;
static mut COLOR: u8 = DEFAULT_COLOR;

#[inline]
fn cell(character: u8, color: u8) -> u16 {
    ((color as u16) << 8) | character as u16
}

unsafe fn put_at(column: usize, row: usize, value: u16) {
    // SAFETY: caller constrains coordinates to the 80x25 VGA text buffer.
    unsafe { write_volatile(VGA_BUFFER.add(row * WIDTH + column), value); }
}

pub fn clear() {
    // SAFETY: VGA text memory is present in legacy VGA text mode.
    unsafe {
        for row in 0..HEIGHT {
            for column in 0..WIDTH {
                put_at(column, row, cell(b' ', DEFAULT_COLOR));
            }
        }
        COLUMN = 0;
        ROW = 0;
        COLOR = DEFAULT_COLOR;
    }
}

fn scroll() {
    // SAFETY: all source and destination indices stay within the VGA buffer.
    unsafe {
        for row in 1..HEIGHT {
            for column in 0..WIDTH {
                let value = read_volatile(VGA_BUFFER.add(row * WIDTH + column));
                put_at(column, row - 1, value);
            }
        }
        for column in 0..WIDTH {
            put_at(column, HEIGHT - 1, cell(b' ', DEFAULT_COLOR));
        }
        ROW = HEIGHT - 1;
    }
}

pub fn set_color(color: u8) {
    // SAFETY: single-core early boot console state.
    unsafe { COLOR = color; }
}

pub fn write_byte(byte: u8) {
    // SAFETY: single-core early boot console state; VGA writes are volatile.
    unsafe {
        match byte {
            b'\n' => { COLUMN = 0; ROW += 1; }
            b'\r' => COLUMN = 0,
            b'\t' => {
                let next = (COLUMN + 4) & !3;
                while COLUMN < next { write_byte(b' '); }
            }
            0x20..=0x7e => {
                put_at(COLUMN, ROW, cell(byte, COLOR));
                COLUMN += 1;
                if COLUMN >= WIDTH { COLUMN = 0; ROW += 1; }
            }
            _ => {}
        }
        if ROW >= HEIGHT { scroll(); }
    }
}

pub fn write_str(text: &str) {
    for byte in text.bytes() { write_byte(byte); }
}

pub fn write_line(text: &str) {
    write_str(text);
    write_byte(b'\n');
}

pub fn initialize() {
    clear();
    set_color(HEADER_COLOR);
    write_line("RUST-OS  |  KERNEL CONSOLE");
    set_color(MUTED_COLOR);
    write_line("-------------------------------------------------------------------------------");
    set_color(DEFAULT_COLOR);
}

/// Write an unsigned integer in decimal form.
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
