//! IRQ-fed PS/2 set-1 keyboard input.
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

const CAPACITY: usize = 128;
static HEAD: AtomicU8 = AtomicU8::new(0);
static TAIL: AtomicU8 = AtomicU8::new(0);
static SHIFT: AtomicBool = AtomicBool::new(false);
static mut QUEUE: [u8; CAPACITY] = [0; CAPACITY];

fn enqueue(byte: u8) {
    let head = HEAD.load(Ordering::Relaxed);
    let next = head.wrapping_add(1);
    if next == TAIL.load(Ordering::Acquire) { return; }
    // SAFETY: IRQ1 is the sole producer; consumer advances TAIL atomically.
    unsafe { core::ptr::addr_of_mut!(QUEUE)[head as usize].write(byte); }
    HEAD.store(next, Ordering::Release);
}

fn translate(code: u8, shifted: bool) -> Option<u8> {
    let value = match code {
        0x02..=0x0b => b"1234567890"[usize::from(code - 0x02)],
        0x10..=0x19 => b"qwertyuiop"[usize::from(code - 0x10)],
        0x1e..=0x26 => b"asdfghjkl"[usize::from(code - 0x1e)],
        0x2c..=0x32 => b"zxcvbnm"[usize::from(code - 0x2c)],
        0x39 => b' ', 0x1c => b'\n', 0x0e => 8, 0x0f => b'\t',
        0x27 => b';', 0x28 => b'\'', 0x33 => b',', 0x34 => b'.',
        0x35 => b'/', 0x0c => b'-', 0x0d => b'=', 0x1a => b'[', 0x1b => b']',
        _ => return None,
    };
    Some(if shifted {
        match value {
            b'a'..=b'z' => value - 32,
            b'1' => b'!', b'2' => b'@', b'3' => b'#', b'4' => b'$',
            b'5' => b'%', b'6' => b'^', b'7' => b'&', b'8' => b'*',
            b'9' => b'(', b'0' => b')', b';' => b':', b'\'' => b'"',
            b',' => b'<', b'.' => b'>', b'/' => b'?', b'-' => b'_',
            b'=' => b'+', b'[' => b'{', b']' => b'}', other => other,
        }
    } else { value })
}

/// Called only by the IRQ1 dispatcher after reading port 0x60.
pub fn handle_scancode(code: u8) {
    match code {
        0x2a | 0x36 => { SHIFT.store(true, Ordering::Relaxed); return; }
        0xaa | 0xb6 => { SHIFT.store(false, Ordering::Relaxed); return; }
        0xe0 => return,
        value if value & 0x80 != 0 => return,
        value => if let Some(byte) = translate(value, SHIFT.load(Ordering::Relaxed)) { enqueue(byte); },
    }
}

/// Pop one translated character from the interrupt producer queue.
pub fn read_char() -> Option<u8> {
    let tail = TAIL.load(Ordering::Relaxed);
    if tail == HEAD.load(Ordering::Acquire) { return None; }
    // SAFETY: producer publishes the byte before advancing HEAD.
    let byte = unsafe { core::ptr::addr_of!(QUEUE)[tail as usize].read() };
    TAIL.store(tail.wrapping_add(1), Ordering::Release);
    Some(byte)
}
