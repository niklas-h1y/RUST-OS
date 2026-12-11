//! PS/2 auxiliary-port mouse packet decoder and bounded desktop pointer state.
use core::sync::atomic::{AtomicU8,AtomicU32,Ordering};
static X:AtomicU32=AtomicU32::new(160);
static Y:AtomicU32=AtomicU32::new(100);
static BUTTONS:AtomicU8=AtomicU8::new(0);
static mut PACKET:[u8;3]=[0;3];
static mut INDEX:u8=0;
#[inline] unsafe fn outb(port:u16,value:u8){unsafe{core::arch::asm!("out dx, al",in("dx")port,in("al")value,options(nomem,nostack,preserves_flags));}}
#[inline] unsafe fn inb(port:u16)->u8{let v:u8;unsafe{core::arch::asm!("in al, dx",in("dx")port,out("al")v,options(nomem,nostack,preserves_flags));}v}
fn wait_input(){for _ in 0..100_000{if unsafe{inb(0x64)}&2==0{return;}core::hint::spin_loop();}}
fn wait_output()->bool{for _ in 0..100_000{if unsafe{inb(0x64)}&1!=0{return true;}core::hint::spin_loop();}false}
pub fn initialize(){
    wait_input();unsafe{outb(0x64,0xA8);}
    wait_input();unsafe{outb(0x64,0x20);}
    if !wait_output(){return;}
    let config=unsafe{inb(0x60)}|0x02;
    wait_input();unsafe{outb(0x64,0x60);}
    wait_input();unsafe{outb(0x60,config);}
    wait_input();unsafe{outb(0x64,0xD4);}
    wait_input();unsafe{outb(0x60,0xF4);}
    if wait_output()&&unsafe{inb(0x60)}==0xFA{crate::serial::write_str("PS/2 mouse IRQ12 enabled.\n");}
}
pub fn handle_byte(byte:u8){
    unsafe{
        if INDEX==0&&byte&8==0{return;}
        PACKET[INDEX as usize]=byte;
        INDEX+=1;
        if INDEX<3{return;}
        INDEX=0;
        let flags=PACKET[0];
        if flags&0xC0!=0{return;}
        let dx=PACKET[1] as i8 as i32;
        let dy=PACKET[2] as i8 as i32;
        X.store((X.load(Ordering::Relaxed) as i32+dx).clamp(0,319) as u32,Ordering::Relaxed);
        Y.store((Y.load(Ordering::Relaxed) as i32-dy).clamp(0,199) as u32,Ordering::Relaxed);
        BUTTONS.store(flags&7,Ordering::Relaxed);
    }
}
pub fn buttons()->u8{BUTTONS.load(Ordering::Relaxed)}
pub fn position()->(usize,usize){(X.load(Ordering::Relaxed) as usize,Y.load(Ordering::Relaxed) as usize)}
