//! PS/2 auxiliary-port mouse packet decoder and bounded desktop pointer state.
use core::sync::atomic::{AtomicU8,AtomicU32,Ordering};
static X:AtomicU32=AtomicU32::new(160);
static Y:AtomicU32=AtomicU32::new(100);
static BUTTONS:AtomicU8=AtomicU8::new(0);
static CLICK_X:AtomicU32=AtomicU32::new(160);
static CLICK_Y:AtomicU32=AtomicU32::new(100);
static PENDING_CLICKS:AtomicU8=AtomicU8::new(0);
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
fn decode_packet(packet:[u8;3])->Option<(i32,i32,u8)>{
    let flags=packet[0];
    if flags&0x08==0||flags&0xC0!=0{return None;}
    Some((packet[1] as i8 as i32,packet[2] as i8 as i32,flags&7))
}
pub fn handle_byte(byte:u8){
    unsafe{
        if INDEX==0&&byte&8==0{return;}
        PACKET[INDEX as usize]=byte;
        INDEX+=1;
        if INDEX<3{return;}
        INDEX=0;
        let packet=[PACKET[0],PACKET[1],PACKET[2]];
        let Some((dx,dy,buttons))=decode_packet(packet) else{return;};
        let x=(X.load(Ordering::Relaxed) as i32+dx).clamp(0,319) as u32;
        let y=(Y.load(Ordering::Relaxed) as i32-dy).clamp(0,199) as u32;
        X.store(x,Ordering::Relaxed);
        Y.store(y,Ordering::Relaxed);
        let previous=BUTTONS.swap(buttons,Ordering::Relaxed);
        let pressed=buttons&!previous;
        if pressed!=0{
            CLICK_X.store(x,Ordering::Relaxed);
            CLICK_Y.store(y,Ordering::Relaxed);
            PENDING_CLICKS.fetch_or(pressed,Ordering::Release);
        }
    }
}
/// Return the most recent button-press edge and its pointer position.
/// Button bits use the PS/2 convention: bit 0 left, bit 1 right, bit 2 middle.
pub fn take_click()->Option<(usize,usize,u8)>{
    let buttons=PENDING_CLICKS.swap(0,Ordering::Acquire);
    if buttons==0{return None;}
    Some((CLICK_X.load(Ordering::Relaxed) as usize,CLICK_Y.load(Ordering::Relaxed) as usize,buttons))
}
pub fn buttons()->u8{BUTTONS.load(Ordering::Relaxed)}
pub fn position()->(usize,usize){(X.load(Ordering::Relaxed) as usize,Y.load(Ordering::Relaxed) as usize)}

#[cfg(test)]
mod tests{
    use super::decode_packet;
    #[test]
    fn decodes_signed_motion_and_button_bits(){assert_eq!(decode_packet([0x09,0xFE,0x03]),Some((-2,3,1)));}
    #[test]
    fn rejects_unsynchronized_and_overflow_packets(){
        assert_eq!(decode_packet([0x00,1,1]),None);
        assert_eq!(decode_packet([0x48,1,1]),None);
        assert_eq!(decode_packet([0x88,1,1]),None);
    }
}
