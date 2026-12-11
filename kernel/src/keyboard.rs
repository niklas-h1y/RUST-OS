//! Polling PS/2 keyboard driver for the early single-tasking kernel.
//! Supports the common PC set-1 make codes and US keyboard layout.

const STATUS: u16 = 0x64;
const DATA: u16 = 0x60;
static mut SHIFT: bool = false;

unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: reads the standard PC-compatible PS/2 controller ports.
    unsafe {
        core::arch::asm!("in al, dx", in("dx") port, out("al") value,
            options(nomem, nostack, preserves_flags));
    }
    value
}

fn translate(code: u8, shifted: bool) -> Option<u8> {
    let plain = match code {
        0x02..=0x0b => b"1234567890"[usize::from(code - 0x02)],
        0x10..=0x19 => b"qwertyuiop"[usize::from(code - 0x10)],
        0x1e..=0x26 => b"asdfghjkl"[usize::from(code - 0x1e)],
        0x2c..=0x32 => b"zxcvbnm"[usize::from(code - 0x2c)],
        0x39 => b' ',
        0x1c => b'\n',
        0x0e => 0x08,
        0x0f => b'\t',
        0x27 => b';',
        0x28 => b'\'',
        0x33 => b',',
        0x34 => b'.',
        0x35 => b'/',
        0x0c => b'-',
        0x0d => b'=',
        0x1a => b'[',
        0x1b => b']',
        _ => return None,
    };
    if shifted {
        Some(match plain {
            b'a'..=b'z' => plain - 32,
            b'1' => b'!', b'2' => b'@', b'3' => b'#', b'4' => b'$',
            b'5' => b'%', b'6' => b'^', b'7' => b'&', b'8' => b'*',
            b'9' => b'(', b'0' => b')', b';' => b':', b'\'' => b'"',
            b',' => b'<', b'.' => b'>', b'/' => b'?', b'-' => b'_',
            b'=' => b'+', b'[' => b'{', b']' => b'}', other => other,
        })
    } else {
        Some(plain)
    }
}

/// Return one translated ASCII character if a key is waiting.
pub fn read_char() -> Option<u8> {
    // SAFETY: early boot is single-core and this driver is the sole PS/2 owner.
    unsafe {
        if inb(STATUS) & 1 == 0 { return None; }
        let code = inb(DATA);
        match code {
            0x2a | 0x36 => { SHIFT = true; return None; }
            0xaa | 0xb6 => { SHIFT = false; return None; }
            0xe0 => return None,
            value if value & 0x80 != 0 => return None,
            value => translate(value, SHIFT),
        }
    }
}
