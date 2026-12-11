//! Minimal 16550-compatible COM1 serial driver.
const COM1:u16=0x3F8;
#[inline] unsafe fn outb(port:u16,value:u8){unsafe{core::arch::asm!("out dx, al",in("dx")port,in("al")value,options(nomem,nostack,preserves_flags));}}
#[inline] unsafe fn inb(port:u16)->u8{let value:u8;unsafe{core::arch::asm!("in al, dx",in("dx")port,out("al")value,options(nomem,nostack,preserves_flags));}value}
pub fn initialize(){unsafe{outb(COM1+1,0);outb(COM1+3,0x80);outb(COM1,3);outb(COM1+1,0);outb(COM1+3,3);outb(COM1+2,0xC7);outb(COM1+4,0x0B);}}
fn transmit_ready()->bool{unsafe{inb(COM1+5)&0x20!=0}}
pub fn write_byte(byte:u8){for _ in 0..1_000_000{if transmit_ready(){unsafe{outb(COM1,byte);}return;}core::hint::spin_loop();}}
pub fn write_str(text:&str){for byte in text.bytes(){if byte==b'\n'{write_byte(b'\r');}write_byte(byte);}}
pub fn write_u32(mut value:u32){let mut buf=[0u8;10];let mut i=10;if value==0{write_byte(b'0');return;}while value>0{i-=1;buf[i]=b'0'+(value%10)as u8;value/=10;}for b in &buf[i..]{write_byte(*b);}}
pub fn write_hex_u64(value:u64){const H:&[u8;16]=b"0123456789ABCDEF";for shift in (0..16).rev(){write_byte(H[((value>>(shift*4))&15)as usize]);}}

/// Emit a structured informational diagnostic on the serial console.
pub fn log_info(message:&str){write_str("[INFO] ");write_str(message);write_str("\n");}
/// Emit a structured warning diagnostic on the serial console.
pub fn log_warn(message:&str){write_str("[WARN] ");write_str(message);write_str("\n");}
/// Emit a structured error diagnostic on the serial console.
pub fn log_error(message:&str){write_str("[ERROR] ");write_str(message);write_str("\n");}
