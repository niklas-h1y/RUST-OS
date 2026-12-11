//! IRQ-fed PS/2 set-1 keyboard input with Shift and Caps Lock.
use core::sync::atomic::{AtomicBool,AtomicU8,Ordering};
static LAYOUT:AtomicU8=AtomicU8::new(0); // 0 = US, 1 = German
const CAPACITY:usize=128;
static HEAD:AtomicU8=AtomicU8::new(0);
static TAIL:AtomicU8=AtomicU8::new(0);
static SHIFT:AtomicBool=AtomicBool::new(false);
static CAPS:AtomicBool=AtomicBool::new(false);
static EXTENDED:AtomicBool=AtomicBool::new(false);
static mut QUEUE:[u8;CAPACITY]=[0;CAPACITY];
fn enqueue(byte:u8) {
    let head=HEAD.load(Ordering::Relaxed); let tail=TAIL.load(Ordering::Acquire);
    if head.wrapping_sub(tail) as usize>=CAPACITY{return;}
    unsafe { core::ptr::addr_of_mut!(QUEUE).cast::<u8>().add((head as usize)&(CAPACITY-1)).write(byte); }
    HEAD.store(head.wrapping_add(1),Ordering::Release);
}
fn translate(code:u8,shifted:bool,caps:bool)->Option<u8> {
    let german=LAYOUT.load(Ordering::Relaxed)==1;
    if german && code==0x15 { return Some(if shifted^caps {b'Z'}else{b'z'}); }
    if german && code==0x2c { return Some(if shifted^caps {b'Y'}else{b'y'}); }
    if german { match code { 0x1a=>return Some(if shifted {b'U'}else{b'u'}), 0x27=>return Some(if shifted {b'O'}else{b'o'}), 0x28=>return Some(if shifted {b'A'}else{b'a'}), 0x0c=>return Some(if shifted {b'S'}else{b's'}), _=>{} } }
    let value=match code {
        0x02..=0x0b=>b"1234567890"[(code-2)as usize],
        0x10..=0x19=>b"qwertyuiop"[(code-0x10)as usize],
        0x1e..=0x26=>b"asdfghjkl"[(code-0x1e)as usize],
        0x2c..=0x32=>b"zxcvbnm"[(code-0x2c)as usize],
        0x39=>b' ',0x1c=>b'\n',0x0e=>8,0x0f=>b'\t',
        0x27=>b';',0x28=>b'\'',0x33=>b',',0x34=>b'.',0x35=>b'/',
        0x0c=>if german {b'\\''} else {b'-'},0x0d=>if german {b'`'} else {b'='},0x1a=>if german {b'['} else {b'['},0x1b=>if german {b'+'} else {b']'},_=>return None
    };
    let letter=(0x10..=0x19).contains(&code)||(0x1e..=0x26).contains(&code)||(0x2c..=0x32).contains(&code);
    if letter { return Some(if shifted^caps {value-32}else{value}); }
    Some(if shifted {match value {
        b'1'=>b'!',b'2'=>b'@',b'3'=>b'#',b'4'=>b'$',b'5'=>b'%',b'6'=>b'^',
        b'7'=>if german {b'/'} else {b'&'},b'8'=>b'*',b'9'=>b'(',b'0'=>if german {b'='} else {b')'},b';'=>b':',b'\''=>b'"',
        b','=>b'<',b'.'=>b'>',b'/'=>b'?',b'-'=>b'_',b'='=>b'+',b'['=>b'{',b']'=>b'}',x=>x
    }}else{value})
}
pub fn handle_scancode(code:u8) {
    if code==0xe0 {EXTENDED.store(true,Ordering::Relaxed);return;}
    if EXTENDED.swap(false,Ordering::Relaxed) {return;}
    match code {
        0x2a|0x36=>{SHIFT.store(true,Ordering::Relaxed);return;}
        0xaa|0xb6=>{SHIFT.store(false,Ordering::Relaxed);return;}
        0x3a=>{CAPS.store(!CAPS.load(Ordering::Relaxed),Ordering::Relaxed);return;}
        x if x&0x80!=0=>return,
        x=>if let Some(byte)=translate(x,SHIFT.load(Ordering::Relaxed),CAPS.load(Ordering::Relaxed)){enqueue(byte);}
    }
}
pub fn read_char()->Option<u8> {
    let tail=TAIL.load(Ordering::Relaxed);
    if tail==HEAD.load(Ordering::Acquire){return None;}
    let byte=unsafe{core::ptr::addr_of!(QUEUE).cast::<u8>().add((tail as usize)&(CAPACITY-1)).read()};
    TAIL.store(tail.wrapping_add(1),Ordering::Release); Some(byte)
}

pub fn set_layout(german:bool) { LAYOUT.store(if german {1}else{0},Ordering::Relaxed); }
pub fn layout_name()->&'static str { if LAYOUT.load(Ordering::Relaxed)==1 {"German (de)"} else {"US English (us)"} }
