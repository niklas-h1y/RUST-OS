#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

// Keep the shared process ABI linked into each independent architecture kernel.
const _: u8 = rust_os_process_abi::SYSCALL_VECTOR;

mod memory;
mod heap;
mod vm;

#[global_allocator]
static GLOBAL_ALLOCATOR: heap::PageHeap = heap::PageHeap;

const COM1: u16 = 0x3F8;
const SCREEN_W: usize = 320;
static FB_BASE: AtomicU32 = AtomicU32::new(0xA0000);
static FB_PHYSICAL: AtomicU32 = AtomicU32::new(0);
static FB_PITCH: AtomicU32 = AtomicU32::new(320);
static FB_VBE: AtomicBool = AtomicBool::new(false);
const SCREEN_H: usize = 200;
const IDT_ENTRIES: usize = 256;
const PIC1_COMMAND: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_COMMAND: u16 = 0xA0;
const PIC2_DATA: u16 = 0xA1;
const PIT_COMMAND: u16 = 0x43;
const PIT_CHANNEL0: u16 = 0x40;
const PIT_HZ: u32 = 100;

static TICKS: AtomicU32 = AtomicU32::new(0);
static PCI_DEVICES: AtomicU32 = AtomicU32::new(0);
static KEY_HEAD: AtomicU8 = AtomicU8::new(0);
static KEY_TAIL: AtomicU8 = AtomicU8::new(0);
static mut KEY_QUEUE: [u8; 128] = [0; 128];
static KEY_SHIFT: AtomicBool = AtomicBool::new(false);
static KEY_CAPS: AtomicBool = AtomicBool::new(false);
static KEY_EXTENDED: AtomicBool = AtomicBool::new(false);
static KEY_LAYOUT: AtomicU8 = AtomicU8::new(0); // 0 = US, 1 = German
static MOUSE_X: AtomicU32 = AtomicU32::new(160);
static MOUSE_Y: AtomicU32 = AtomicU32::new(100);
static MOUSE_BUTTONS: AtomicU8 = AtomicU8::new(0);
static MOUSE_CLICK_X: AtomicU32 = AtomicU32::new(160);
static MOUSE_CLICK_Y: AtomicU32 = AtomicU32::new(100);
static MOUSE_PENDING_CLICKS: AtomicU8 = AtomicU8::new(0);
static MOUSE_PACKET_INDEX: AtomicU8 = AtomicU8::new(0);
static mut MOUSE_PACKET: [u8; 3] = [0; 3];
static mut ACTIVE_WINDOW: u8 = 0;
static mut SELECTED_FILE: u8 = 0;
static mut WINDOW_X: usize = 20;
static mut WINDOW_Y: usize = 30;
static mut WINDOW_MAXIMIZED: bool = false;
static mut WINDOW_DRAGGING: bool = false;
static mut DRAG_OFFSET_X: usize = 0;
static mut DRAG_OFFSET_Y: usize = 0;
static mut LAST_TITLE_CLICK_TICK: u32 = 0;
static mut LAST_TITLE_CLICK_POS: (usize,usize) = (usize::MAX,usize::MAX);
static mut TERM_X: usize = 36;
static mut TERM_Y: usize = 102;
static mut VGA_ROW: usize = 0;
static mut VGA_COLUMN: usize = 0;
static mut FS_READ_BUFFER: [u8; rust_os_vfs::MAX_FILE_SIZE] = [0; rust_os_vfs::MAX_FILE_SIZE];

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    zero: u8,
    attributes: u8,
    offset_high: u16,
}

impl IdtEntry {
    const MISSING: Self = Self {
        offset_low: 0,
        selector: 0,
        zero: 0,
        attributes: 0,
        offset_high: 0,
    };

    fn interrupt_gate(handler: usize) -> Self {
        Self {
            offset_low: handler as u16,
            selector: 0x08,
            zero: 0,
            attributes: 0x8E,
            offset_high: (handler >> 16) as u16,
        }
    }
}

#[repr(C, packed)]
struct Idtr {
    limit: u16,
    base: u32,
}

#[repr(C)]
struct InterruptFrame {
    _edi: u32,
    _esi: u32,
    _ebp: u32,
    _saved_esp: u32,
    _ebx: u32,
    _edx: u32,
    _ecx: u32,
    _eax: u32,
    vector: u32,
    _error_code: u32,
    _eip: u32,
    _cs: u32,
    _eflags: u32,
}

static mut IDT: [IdtEntry; IDT_ENTRIES] = [IdtEntry::MISSING; IDT_ENTRIES];

extern "C" {
    static mut __bss_start: u8;
    static mut __bss_end: u8;
}

unsafe fn zero_bss() {
    let mut current = unsafe { core::ptr::addr_of_mut!(__bss_start) };
    let end = unsafe { core::ptr::addr_of_mut!(__bss_end) };
    while current < end {
        unsafe {
            core::ptr::write_volatile(current, 0);
            current = current.add(1);
        }
    }
}

fn configure_framebuffer(boot_info_address: u32) {
    let info = boot_info_address as *const u32;
    let version = unsafe { core::ptr::read_unaligned(info.add(2)) };
    if version != 2 { return; }
    let physical = unsafe { core::ptr::read_unaligned(info.add(10)) };
    let physical_high = unsafe { core::ptr::read_unaligned(info.add(11)) };
    let pitch = unsafe { core::ptr::read_unaligned(info.add(12)) };
    let width = unsafe { core::ptr::read_unaligned(info.add(13)) };
    let height = unsafe { core::ptr::read_unaligned(info.add(14)) };
    let bpp = unsafe { core::ptr::read_unaligned(info.add(15)) };
    if physical == 0 || physical_high != 0 || pitch < 1024 * 3 || width != 1024 || height != 768 || bpp != 24 { return; }
    FB_PHYSICAL.store(physical, Ordering::Relaxed);
    FB_PITCH.store(pitch, Ordering::Relaxed);
}

fn serial_hex(value: u32) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for shift in (0..8).rev() {
        serial_byte(HEX[((value >> (shift * 4)) & 0xF) as usize]);
    }
}

unsafe fn outb(port: u16, value: u8) {
    // SAFETY: caller is executing in ring 0 and selects a hardware I/O port.
    unsafe { core::arch::asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags)); }
}

unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: caller is executing in ring 0 and selects a hardware I/O port.
    unsafe { core::arch::asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags)); }
    value
}

unsafe fn pci_read(address:u32)->u32 {
    unsafe {
        core::arch::asm!("out dx, eax",in("dx")0x0cf8u16,in("eax")address,options(nomem,nostack,preserves_flags));
        let value:u32;
        core::arch::asm!("in eax, dx",in("dx")0x0cfcu16,out("eax")value,options(nomem,nostack,preserves_flags));
        value
    }
}
fn pci_config(bus:u8,device:u8,function:u8,offset:u8)->u32 {
    let address=0x8000_0000u32|((bus as u32)<<16)|((device as u32)<<11)|((function as u32)<<8)|((offset as u32)&0xfc);
    unsafe{pci_read(address)}
}
fn pci_discover()->u32 {
    let mut found=0u32;
    let mut storage=0u32;
    for bus in 0..=u8::MAX { for device in 0..32u8 {
        let id=pci_config(bus,device,0,0);
        if id as u16==0xffff {continue;}
        let header=pci_config(bus,device,0,0x0c);
        let functions=if (header>>23)&1!=0 {8u8}else{1u8};
        for function in 0..functions {
            let value=if function==0{id}else{pci_config(bus,device,function,0)};
            if value as u16!=0xffff {
                found+=1;
                let class=pci_config(bus,device,function,0x08);
                if (class>>24) as u8==0x01 {
                    storage+=1;
                    log_info("PCI storage controller detected");
                    serial_write("PCI storage controller class/subclass/prog-if=0x");
                    serial_hex((class>>8)&0x00ff_ffff);
                    serial_write("\n");
                }
            }
        }
    }}
    if storage==0 { log_warn("No PCI mass-storage controller detected"); }
    serial_write("PCI storage controllers found: ");
    let mut s=storage; let mut sd=[0u8;10]; let mut sl=0;
    if s==0 {sd[0]=b'0';sl=1;}
    while s>0 {sd[sl]=b'0'+(s%10)as u8;s/=10;sl+=1;}
    while sl>0 {sl-=1;serial_byte(sd[sl]);}
    serial_write("\n");
    serial_write("PCI discovery complete; devices found: ");
    let mut n=found; let mut digits=[0u8;10]; let mut len=0;
    if n==0 {digits[0]=b'0';len=1;}
    while n>0 {digits[len]=b'0'+(n%10)as u8;n/=10;len+=1;}
    while len>0 {len-=1;serial_byte(digits[len]);}
    serial_write("\n");
    PCI_DEVICES.store(found, Ordering::Relaxed);
    found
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

fn log_info(message: &str) { serial_write("[INFO] "); serial_write(message); serial_write("\n"); }
fn log_warn(message: &str) { serial_write("[WARN] "); serial_write(message); serial_write("\n"); }
fn log_error(message: &str) { serial_write("[ERROR] "); serial_write(message); serial_write("\n"); }

fn palette_rgb(index: u8) -> (u8, u8, u8) {
    const COLORS: [(u8, u8, u8); 16] = [
        (0,0,0),(35,38,48),(128,128,128),(192,192,192),
        (120,70,45),(220,55,55),(55,190,100),(235,205,70),
        (55,110,220),(45,190,210),(175,90,220),(245,245,245),
        (90,65,150),(35,145,155),(220,120,65),(255,255,255),
    ];
    COLORS[(index & 15) as usize]
}
fn pixel(x: usize, y: usize, color: u8) {
    if x >= SCREEN_W || y >= SCREEN_H { return; }
    let base = FB_BASE.load(Ordering::Relaxed) as *mut u8;
    if FB_VBE.load(Ordering::Relaxed) {
        let pitch = FB_PITCH.load(Ordering::Relaxed) as usize;
        let (r,g,b) = palette_rgb(color);
        let origin_x = 32 + x * 3;
        let origin_y = 84 + y * 3;
        for sy in 0..3 {
            for sx in 0..3 {
                let p = unsafe { base.add((origin_y + sy) * pitch + (origin_x + sx) * 3) };
                unsafe {
                    core::ptr::write_volatile(p, b);
                    core::ptr::write_volatile(p.add(1), g);
                    core::ptr::write_volatile(p.add(2), r);
                }
            }
        }
    } else {
        unsafe { core::ptr::write_volatile(base.add(y * SCREEN_W + x), color); }
    }
}
fn fill_rect(x: usize, y: usize, w: usize, h: usize, color: u8) {
    for py in y..core::cmp::min(y + h, SCREEN_H) {
        for px in x..core::cmp::min(x + w, SCREEN_W) { pixel(px, py, color); }
    }
}
fn rounded_panel(x: usize, y: usize, w: usize, h: usize, fill: u8, border: u8) {
    let radius = 7usize.min(w / 2).min(h / 2);
    for row in 0..h {
        let dy = if row < radius { radius - row } else if row >= h - radius { row - (h - radius - 1) } else { 0 };
        let mut inset = 0usize;
        if dy > 0 {
            let limit = radius * radius - dy * dy;
            while (inset + 1) * (inset + 1) <= limit { inset += 1; }
            inset = radius - inset;
        }
        let left = x + inset;
        let width = w.saturating_sub(inset * 2);
        if width == 0 { continue; }
        fill_rect(left, y + row, width, 1, fill);
        if row == 0 || row + 1 == h { fill_rect(left, y + row, width, 1, border); }
        else if inset > 0 { pixel(left, y + row, border); pixel(left + width - 1, y + row, border); }
        else { pixel(x, y + row, border); pixel(x + w - 1, y + row, border); }
    }
}
fn window_close_button(x: usize, y: usize) {
    rounded_panel(x, y, 13, 13, 5, 5);
    for i in 0..5 { pixel(x + 4 + i, y + 4 + i, 15); pixel(x + 8 - i, y + 4 + i, 15); }
}
fn glyph(ch: u8, x: usize, y: usize, color: u8) {
    let font = (0xFFA6Eu32 as *const u8).wrapping_add((ch as usize) * 8);
    for row in 0..8 {
        let bits = unsafe { core::ptr::read_volatile(font.add(row)) };
        for col in 0..8 { if bits & (0x80 >> col) != 0 { pixel(x + col, y + row, color); } }
    }
}
fn vga_write(text: &str, row: usize, column: usize, color: u8) {
    let mut x = column * 8;
    let mut y = row * 8;
    for b in text.bytes() {
        if b == b'\n' { y += 8; x = column * 8; continue; }
        if x + 8 > SCREEN_W || y + 8 > SCREEN_H { break; }
        glyph(b, x, y, color);
        x += 8;
    }
}
fn draw_text_at(x:usize,y:usize,text:&str,color:u8){
    for(index,byte)in text.bytes().enumerate(){glyph(byte,x+index*8,y,color);}
}
fn window_control(x:usize,y:usize,kind:u8){
    let color=match kind{0=>5,1=>7,_=>6};
    rounded_panel(x,y,13,13,color,color);
    match kind{
        0=>for i in 0..5{pixel(x+4+i,y+4+i,15);pixel(x+8-i,y+4+i,15);},
        1=>fill_rect(x+3,y+8,7,2,15),
        _=>{pixel(x+3,y+3,15);pixel(x+9,y+3,15);pixel(x+3,y+9,15);pixel(x+9,y+9,15);fill_rect(x+3,y+3,7,1,15);fill_rect(x+3,y+9,7,1,15);}
    }
}
fn render_active_window(){
    cursor_restore();
    let(active,x,y,maximized)=unsafe{(ACTIVE_WINDOW,WINDOW_X,WINDOW_Y,WINDOW_MAXIMIZED)};
    if active==0{return;}
    let(w,h)=if maximized{(312usize,157usize)}else{(280,142)};
    rounded_panel(x,y,w,h,1,4);
    rounded_panel(x+1,y+1,w-2,22,3,4);
    draw_text_at(x+12,y+7,match active{1=>"File Explorer",2=>"Terminal",_=>"Settings"},11);
    window_control(x+w-20,y+5,0);
    window_control(x+w-38,y+5,2);
    window_control(x+w-56,y+5,1);
    fill_rect(x+8,y+24,w-16,1,4);
    match active{
        1=>{
            draw_text_at(x+16,y+36,"HOME",11);
            let labels=["PROGRAMS","DESKTOP","DOWNLOADS"];
            for i in 0..3{
                let yy=y+54+i*22;let selected=unsafe{SELECTED_FILE==i as u8};
                rounded_panel(x+12,yy,w-24,19,if selected{4}else{1},if selected{14}else{4});
                draw_text_at(x+22,yy+5,labels[i],if selected{15}else{7});
            }
            draw_text_at(x+16,y+h-17,"RAM FILESYSTEM",7);
        },
        2=>{
            draw_text_at(x+16,y+36,"RUST-OS KERNEL SHELL",11);
            draw_text_at(x+16,y+49,"Type help to see available commands.",7);
            unsafe{TERM_X=x+16;TERM_Y=y+72;VGA_ROW=0;VGA_COLUMN=0;}
            fill_rect(x+12,y+68,w-24,h-80,0);
            console_write("RUST-OS> ");
        },
        _=>{
            draw_text_at(x+16,y+36,"DISPLAY SETTINGS",11);
            draw_text_at(x+16,y+58,"Themes",7);
            for i in 0..3{
                let px=x+16+i*78;
                rounded_panel(px,y+78,68,24,if unsafe{SELECTED_FILE==i as u8}{4}else{2},if unsafe{SELECTED_FILE==i as u8}{14}else{4});
                draw_text_at(px+8,y+86,["DARK","BLUE","LIGHT"][i],7);
            }
        }
    }
}
fn desktop_initialize() {
    cursor_restore();
    unsafe { ACTIVE_WINDOW = 0; WINDOW_DRAGGING=false; WINDOW_MAXIMIZED=false; }
    fill_rect(0, 0, SCREEN_W, SCREEN_H, 1);
    fill_rect(0, 0, SCREEN_W, 184, 2);
    fill_rect(0, 92, SCREEN_W, 92, 1);
    rounded_panel(22, 34, 48, 52, 2, 4); rounded_panel(29, 40, 34, 30, 1, 14);
    fill_rect(39, 48, 14, 13, 14); vga_write("FILES", 10, 3, 15);
    rounded_panel(91, 34, 48, 52, 2, 4); rounded_panel(98, 40, 34, 30, 1, 11);
    fill_rect(107, 47, 16, 15, 11); vga_write("TERMINAL", 10, 11, 15);
    rounded_panel(184, 34, 48, 52, 2, 4); rounded_panel(191, 40, 34, 30, 1, 13);
    fill_rect(200, 47, 16, 15, 13); vga_write("SETTINGS", 10, 22, 15);
    rounded_panel(0, 181, 320, 19, 0, 4);
    vga_write("RUST-OS", 23, 2, 11); vga_write("READY", 23, 34, 7);
    serial_write("Graphical desktop: rounded i686 launcher UI initialized.\n");
}
fn mouse_handle_byte(byte: u8) {
    // IRQ12 is the only writer of the packet buffer and index. The first
    // byte's always-one bit re-synchronizes the stream after dropped bytes.
    let index = MOUSE_PACKET_INDEX.load(Ordering::Relaxed);
    if index == 0 && byte & 0x08 == 0 { return; }
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(MOUSE_PACKET).cast::<u8>().add(index as usize),
            byte,
        );
    }
    if index < 2 {
        MOUSE_PACKET_INDEX.store(index + 1, Ordering::Relaxed);
        return;
    }
    MOUSE_PACKET_INDEX.store(0, Ordering::Relaxed);

    let packet = unsafe { core::ptr::addr_of!(MOUSE_PACKET).cast::<u8>() };
    let flags = unsafe { core::ptr::read_volatile(packet) };
    let raw_x = unsafe { core::ptr::read_volatile(packet.add(1)) };
    let raw_y = unsafe { core::ptr::read_volatile(packet.add(2)) };
    // Discard overflowed motion rather than allowing wrapped coordinates.
    if flags & 0xC0 != 0 { return; }

    let dx = raw_x as i8 as i32;
    let dy = raw_y as i8 as i32;
    let x = (MOUSE_X.load(Ordering::Relaxed) as i32 + dx).clamp(0, 319) as u32;
    let y = (MOUSE_Y.load(Ordering::Relaxed) as i32 - dy).clamp(0, 199) as u32;
    MOUSE_X.store(x, Ordering::Relaxed);
    MOUSE_Y.store(y, Ordering::Relaxed);

    // Record press edges in IRQ context; desktop hit-testing and drawing run
    // later in the shell loop, never inside the interrupt handler.
    let buttons = flags & 7;
    let previous = MOUSE_BUTTONS.swap(buttons, Ordering::Relaxed);
    let pressed = buttons & !previous;
    if pressed != 0 {
        MOUSE_CLICK_X.store(x, Ordering::Relaxed);
        MOUSE_CLICK_Y.store(y, Ordering::Relaxed);
        MOUSE_PENDING_CLICKS.fetch_or(pressed, Ordering::Release);
    }
}

/// Consume accumulated PS/2 button-press edges and the pointer position at
/// the most recent press. Bit 0 is left, bit 1 right and bit 2 middle.
fn mouse_take_click() -> Option<(usize, usize, u8)> {
    let buttons = MOUSE_PENDING_CLICKS.swap(0, Ordering::Acquire);
    if buttons == 0 { return None; }
    Some((
        MOUSE_CLICK_X.load(Ordering::Relaxed) as usize,
        MOUSE_CLICK_Y.load(Ordering::Relaxed) as usize,
        buttons,
    ))
}
const CURSOR_POINTS:[(usize,usize);15]=[(0,0),(0,1),(0,2),(0,3),(0,4),(1,1),(1,2),(1,3),(1,4),(2,2),(2,3),(2,4),(3,3),(3,4),(4,4)];
static mut CURSOR_SAVED:bool=false;
static mut CURSOR_X:usize=0;
static mut CURSOR_Y:usize=0;
static mut CURSOR_BACKUP:[[u8;4];15*16]=[[0;4];15*16];
fn cursor_restore(){
    unsafe{
        if !CURSOR_SAVED{return;}
        let base=FB_BASE.load(Ordering::Relaxed) as *mut u8;
        let pitch=FB_PITCH.load(Ordering::Relaxed) as usize;
        let vbe=FB_VBE.load(Ordering::Relaxed);
        let scale=if vbe{3}else{1};let bytes=if vbe{3}else{1};
        for(i,(dx,dy))in CURSOR_POINTS.iter().copied().enumerate(){
            let x=CURSOR_X+dx;let y=CURSOR_Y+dy;
            if x>=SCREEN_W||y>=SCREEN_H{continue;}
            let ox=if vbe{32+x*3}else{x};let oy=if vbe{84+y*3}else{y};
            for sy in 0..scale{for sx in 0..scale{
                let p=base.add((oy+sy)*pitch+(ox+sx)*bytes);
                for b in 0..bytes{core::ptr::write_volatile(p.add(b),CURSOR_BACKUP[i*16+sy*4+sx][b]);}
            }}
        }
        CURSOR_SAVED=false;
    }
}
fn cursor_draw(x:usize,y:usize){
    cursor_restore();
    unsafe{
        let base=FB_BASE.load(Ordering::Relaxed) as *mut u8;
        let pitch=FB_PITCH.load(Ordering::Relaxed) as usize;
        let vbe=FB_VBE.load(Ordering::Relaxed);
        let scale=if vbe{3}else{1};let bytes=if vbe{3}else{1};
        CURSOR_X=x;CURSOR_Y=y;
        for(i,(dx,dy))in CURSOR_POINTS.iter().copied().enumerate(){
            let px=x+dx;let py=y+dy;if px>=SCREEN_W||py>=SCREEN_H{continue;}
            let ox=if vbe{32+px*3}else{px};let oy=if vbe{84+py*3}else{py};
            for sy in 0..scale{for sx in 0..scale{
                let p=base.add((oy+sy)*pitch+(ox+sx)*bytes);
                for b in 0..bytes{CURSOR_BACKUP[i*16+sy*4+sx][b]=core::ptr::read_volatile(p.add(b));}
            }}
        }
        CURSOR_SAVED=true;
    }
    for(dx,dy)in CURSOR_POINTS{pixel(x+dx,y+dy,0);}
    for(dx,dy)in[(0,0),(0,1),(0,2),(0,3),(1,1),(1,2),(2,2)]{pixel(x+dx,y+dy,15);}
}
fn mouse_cursor_poll() {
    let x=MOUSE_X.load(Ordering::Relaxed) as usize;
    let y=MOUSE_Y.load(Ordering::Relaxed) as usize;
    cursor_restore();
    if let Some((cx,cy,buttons))=mouse_take_click(){
        if buttons&1!=0{
            let active=unsafe{ACTIVE_WINDOW};
            if active!=0{
                let(wx,wy,maximized)=unsafe{(WINDOW_X,WINDOW_Y,WINDOW_MAXIMIZED)};
                let(w,_h)=if maximized{(312usize,157usize)}else{(280,142)};
                if (wx+w-21..wx+w-7).contains(&cx)&&(wy+4..wy+20).contains(&cy){
                    desktop_initialize();
                    unsafe{VGA_ROW=0;VGA_COLUMN=0;}
                }else if (wx+w-39..wx+w-25).contains(&cx)&&(wy+4..wy+20).contains(&cy){
                    unsafe{WINDOW_MAXIMIZED=!maximized;WINDOW_X=if maximized{20}else{4};WINDOW_Y=if maximized{30}else{20};}
                    render_active_window();
                }else if (wx+w-57..wx+w-43).contains(&cx)&&(wy+4..wy+20).contains(&cy){
                    desktop_initialize();
                }else if (wx..wx+w).contains(&cx)&&(wy..wy+25).contains(&cy){
                    let now=TICKS.load(Ordering::Relaxed);
                    let twice=unsafe{LAST_TITLE_CLICK_POS==(cx,cy)&&now.wrapping_sub(LAST_TITLE_CLICK_TICK)<=35};
                    unsafe{LAST_TITLE_CLICK_POS=(cx,cy);LAST_TITLE_CLICK_TICK=now;}
                    if twice{
                        unsafe{WINDOW_MAXIMIZED=!maximized;WINDOW_X=if maximized{20}else{4};WINDOW_Y=if maximized{30}else{20};}
                        render_active_window();
                    }else if !maximized{
                        unsafe{WINDOW_DRAGGING=true;DRAG_OFFSET_X=cx-wx;DRAG_OFFSET_Y=cy-wy;}
                    }
                }else if active==1&&(wy+54..wy+120).contains(&cy){
                    let row=((cy-(wy+54))/22).min(2) as u8;
                    unsafe{SELECTED_FILE=row;}
                    render_active_window();
                }else if active==3&&(wy+74..wy+108).contains(&cy)&&(cx>=wx+16)&&(cx<wx+250){
                    let selected=((cx-wx-16)/78).min(2) as u8;
                    unsafe{SELECTED_FILE=selected;}
                    render_active_window();
                }
            }else{
                let selected=if(22..70).contains(&cx)&&(34..86).contains(&cy){Some(0u8)}
                    else if(91..139).contains(&cx)&&(34..86).contains(&cy){Some(1u8)}
                    else if(184..232).contains(&cx)&&(34..86).contains(&cy){Some(2u8)}else{None};
                if let Some(app)=selected{
                    unsafe{ACTIVE_WINDOW=app+1;WINDOW_X=20;WINDOW_Y=30;WINDOW_MAXIMIZED=false;VGA_ROW=0;VGA_COLUMN=0;}
                    render_active_window();
                    serial_write("Desktop single-click opened a window.\n");
                }
            }
        }
    }
    if unsafe{WINDOW_DRAGGING}{
        if MOUSE_BUTTONS.load(Ordering::Relaxed)&1==0{unsafe{WINDOW_DRAGGING=false;}}
        else{
            let(dx,dy,wx,wy)=unsafe{(DRAG_OFFSET_X,DRAG_OFFSET_Y,WINDOW_X,WINDOW_Y)};
            let nx=x.saturating_sub(dx).min(40);
            let ny=y.saturating_sub(dy).min(38);
            if nx!=wx||ny!=wy{unsafe{WINDOW_X=nx;WINDOW_Y=ny;}render_active_window();}
        }
    }
    cursor_draw(x,y);
}
fn vga_clear() {
    if unsafe { ACTIVE_WINDOW == 2 } {
        let(x,y) = unsafe{(TERM_X,TERM_Y)}; fill_rect(x, y, 256, 48, 0);
        unsafe { VGA_ROW = 0; VGA_COLUMN = 0; }
    } else {
        desktop_initialize();
        unsafe { VGA_ROW = 0; VGA_COLUMN = 0; }
    }
}
fn display(text: &str, _row: usize, _color: u8) {
    // Boot diagnostics stay on serial instead of being painted over the desktop.
    serial_write(text); serial_write("\n");
}
fn console_put(byte: u8) {
    if unsafe { ACTIVE_WINDOW != 2 } {
        if byte == 10 { serial_byte(13); }
        serial_byte(byte);
        return;
    }
    unsafe {
        match byte {
            10 => { VGA_COLUMN = 0; VGA_ROW += 1; }
            8 => {
                if VGA_COLUMN > 0 {
                    VGA_COLUMN -= 1;
                    fill_rect(unsafe{TERM_X} + VGA_COLUMN * 8, unsafe{TERM_Y} + VGA_ROW * 8, 8, 8, 0);
                }
            }
            32..=126 => {
                if VGA_COLUMN >= 31 { VGA_COLUMN = 0; VGA_ROW += 1; }
                if VGA_ROW >= 6 {
                    fill_rect(TERM_X, TERM_Y, 256, 48, 0);
                    VGA_ROW = 0;
                }
                glyph(byte, TERM_X + VGA_COLUMN * 8, TERM_Y + VGA_ROW * 8, 7);
                VGA_COLUMN += 1;
            }
            _ => {}
        }
    }
    if byte == 10 { serial_byte(13); }
    serial_byte(byte);
}
fn console_write(s: &str) { for b in s.bytes() { console_put(b); } }
fn key_enqueue(b: u8) {
    let h = KEY_HEAD.load(Ordering::Relaxed);
    let n = h.wrapping_add(1) & 0x7F;
    if n != KEY_TAIL.load(Ordering::Acquire) {
        unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(KEY_QUEUE).cast::<u8>().add(h as usize), b); }
        KEY_HEAD.store(n, Ordering::Release);
    }
}
fn key_dequeue() -> Option<u8> {
    let t = KEY_TAIL.load(Ordering::Relaxed);
    if t == KEY_HEAD.load(Ordering::Acquire) { return None; }
    let b = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(KEY_QUEUE).cast::<u8>().add(t as usize)) };
    KEY_TAIL.store(t.wrapping_add(1) & 0x7F, Ordering::Release);
    Some(b)
}
fn keyboard_scancode(sc: u8) {
    if sc == 0xE0 { KEY_EXTENDED.store(true, Ordering::Relaxed); return; }
    if KEY_EXTENDED.swap(false, Ordering::Relaxed) { return; }
    match sc {
        0x2A | 0x36 => { KEY_SHIFT.store(true, Ordering::Relaxed); return; }
        0xAA | 0xB6 => { KEY_SHIFT.store(false, Ordering::Relaxed); return; }
        0x3A => { KEY_CAPS.store(!KEY_CAPS.load(Ordering::Relaxed), Ordering::Relaxed); return; }
        _ => {}
    }
    if sc & 0x80 != 0 { return; }
    let shift = KEY_SHIFT.load(Ordering::Relaxed);
    let caps = KEY_CAPS.load(Ordering::Relaxed);
    let german = KEY_LAYOUT.load(Ordering::Relaxed) == 1;
    if german {
        let translated = match sc {
            0x15 => Some(if shift ^ caps { b'Z' } else { b'z' }),
            0x2C => Some(if shift ^ caps { b'Y' } else { b'y' }),
            0x1A => Some(if shift { b'U' } else { b'u' }),
            0x27 => Some(if shift { b'O' } else { b'o' }),
            0x28 => Some(if shift { b'A' } else { b'a' }),
            0x0C => Some(if shift { b'S' } else { b's' }),
            0x0D => Some(b'`'), 0x1B => Some(if shift { b'*' } else { b'+' }),
            0x35 => Some(if shift { b'_' } else { b'-' }),
            _ => None,
        };
        if let Some(byte) = translated { key_enqueue(byte); return; }
    }
    let (a, b, letter) = match sc {
        0x01 => (27, 27, false), 0x02 => (49, 33, false), 0x03 => (50, 64, false), 0x04 => (51, 35, false),
        0x05 => (52, 36, false), 0x06 => (53, 37, false), 0x07 => (54, 94, false),
        0x08 => (55, 38, false), 0x09 => (56, 42, false), 0x0A => (57, 40, false),
        0x0B => (48, 41, false), 0x0E => (8, 8, false), 0x1C => (10, 10, false),
        0x10 => (113, 81, true), 0x11 => (119, 87, true), 0x12 => (101, 69, true),
        0x13 => (114, 82, true), 0x14 => (116, 84, true), 0x15 => (121, 89, true),
        0x16 => (117, 85, true), 0x17 => (105, 73, true), 0x18 => (111, 79, true),
        0x19 => (112, 80, true), 0x1E => (97, 65, true), 0x1F => (115, 83, true),
        0x20 => (100, 68, true), 0x21 => (102, 70, true), 0x22 => (103, 71, true),
        0x23 => (104, 72, true), 0x24 => (106, 74, true), 0x25 => (107, 75, true),
        0x26 => (108, 76, true), 0x2C => (122, 90, true), 0x2D => (120, 88, true),
        0x2E => (99, 67, true), 0x2F => (118, 86, true), 0x30 => (98, 66, true),
        0x31 => (110, 78, true), 0x32 => (109, 77, true), 0x39 => (32, 32, false),
        0x33 => (44, 60, false), 0x34 => (46, 62, false), 0x35 => (47, 63, false),
        _ => return,
    };
    key_enqueue(if letter { if shift ^ caps { b } else { a } } else if shift { b } else { a });
}
unsafe fn ps2_wait_input_empty() -> bool {
    for _ in 0..100_000 {
        if unsafe { inb(0x64) } & 2 == 0 { return true; }
        core::hint::spin_loop();
    }
    false
}

unsafe fn ps2_wait_output_full() -> bool {
    for _ in 0..100_000 {
        if unsafe { inb(0x64) } & 1 != 0 { return true; }
        core::hint::spin_loop();
    }
    false
}

unsafe fn init_keyboard() {
    // Configure the controller itself, not just the PIC: enable IRQ1 and
    // ensure the first PS/2 port clock is enabled before starting the device.
    if unsafe { ps2_wait_input_empty() } {
        unsafe { outb(0x64, 0x20); } // Read controller configuration byte.
        if unsafe { ps2_wait_output_full() } {
            let config = unsafe { inb(0x60) };
            let config = (config | 0x03) & !0x10; // IRQ1 and IRQ12 enabled.
            if unsafe { ps2_wait_input_empty() } {
                unsafe { outb(0x64, 0x60); }
                if unsafe { ps2_wait_input_empty() } {
                    unsafe { outb(0x60, config); }
                }
            }
        }
    }

    if unsafe { ps2_wait_input_empty() } {
        unsafe { outb(0x64, 0xAE); } // Enable first PS/2 port.
    }
    if unsafe { ps2_wait_input_empty() } {
        unsafe { outb(0x60, 0xF4); } // Enable keyboard scanning.
        if unsafe { ps2_wait_output_full() } {
            let response = unsafe { inb(0x60) };
            if response == 0xFA { return; } // ACK
        }
    }
    // Drain any stale or unexpected controller/device bytes. Timeouts above
    // are bounded so a missing keyboard cannot hang boot.
    for _ in 0..32 {
        if unsafe { inb(0x64) } & 1 == 0 { break; }
        let _ = unsafe { inb(0x60) };
    }
}
unsafe fn init_mouse() {
    if !unsafe { ps2_wait_input_empty() } { return; }
    unsafe { outb(0x64,0xA8); } // Enable auxiliary PS/2 port.
    if !unsafe { ps2_wait_input_empty() } { return; }
    unsafe { outb(0x64,0x20); }
    if !unsafe { ps2_wait_output_full() } { return; }
    let config=unsafe { inb(0x60) } | 0x02;
    if !unsafe { ps2_wait_input_empty() } { return; }
    unsafe { outb(0x64,0x60); }
    if !unsafe { ps2_wait_input_empty() } { return; }
    unsafe { outb(0x60,config); }
    if !unsafe { ps2_wait_input_empty() } { return; }
    unsafe { outb(0x64,0xD4); }
    if !unsafe { ps2_wait_input_empty() } { return; }
    unsafe { outb(0x60,0xF4); } // Stream packets.
    if unsafe { ps2_wait_output_full() } && unsafe { inb(0x60) }==0xFA {
        serial_write("PS/2 mouse IRQ12: ready\n");
    } else { serial_write("PS/2 mouse: unavailable\n"); }
}

fn filesystem_command(command: &str) -> bool {
    use rust_os_vfs::{NodeKind, MAX_FILE_SIZE, MAX_NAME};
    let (verb, rest) = match command.split_once(' ') { Some(v) => v, None => (command, "") };
    match verb {
        "ls" => {
            let path = if rest.is_empty() { "/" } else { rest };
            serial_write("Filesystem ls: reading directory.\n");
            let mut ordinal = 0usize;
            let mut name = [0u8; MAX_NAME];
            let mut name_len = 0usize;
            let mut kind = NodeKind::File;
            let mut size = 0u16;
            loop {
                if rust_os_vfs::list_entry(path, ordinal, &mut name, &mut name_len, &mut kind, &mut size) {
                    let entry_name = core::str::from_utf8(&name[..name_len]).unwrap_or("");
                    console_write(if kind == NodeKind::Directory { "[DIR] " } else { "[FILE] " });
                    console_write(entry_name); console_write("\n");
                    serial_write("FS entry: "); serial_write(entry_name); serial_write("\n");
                    ordinal += 1;
                } else {
                    serial_write("Filesystem ls: directory read complete.\n");
                    console_write(path); console_write("\n");
                    break;
                }
            }
        }
        "mkdir" if !rest.is_empty() => console_write(if rust_os_vfs::mkdir(rest).is_ok() { "Directory created.\n" } else { "Filesystem: mkdir failed.\n" }),
        "touch" if !rest.is_empty() => console_write(if rust_os_vfs::write_file(rest, b"").is_ok() { "File created.\n" } else { "Filesystem: touch failed.\n" }),
        "write" if !rest.is_empty() => {
            if let Some((path, data)) = rest.split_once(' ') {
                console_write(if rust_os_vfs::write_file(path, data.as_bytes()).is_ok() { "File written.\n" } else { "Filesystem: write failed.\n" });
            } else { console_write("Usage: write /path text\n"); }
        }
        "cat" if !rest.is_empty() => {
            let data = unsafe { &mut *core::ptr::addr_of_mut!(FS_READ_BUFFER) };
            match rust_os_vfs::read_file(rest, data) {
                Ok(len) => match core::str::from_utf8(&data[..len]) {
                    Ok(text) => { console_write(text); console_write("\n"); }
                    Err(_) => console_write("File is not UTF-8 text.\n"),
                },
                Err(_) => console_write("Filesystem: cannot read that file.\n"),
            }
        }
        "rm" if !rest.is_empty() => console_write(if rust_os_vfs::remove(rest).is_ok() { "Removed.\n" } else { "Filesystem: remove failed.\n" }),
        _ => return false,
    }
    true
}

fn shell() -> ! {
    let mut line = [0u8; 64];
    let mut len = 0usize;
    unsafe { VGA_ROW = 0; VGA_COLUMN = 0; }
    serial_write("PS/2 keyboard IRQ1: ready\n");
    console_write("RUST-OS> ");
    loop {
        mouse_cursor_poll();
        if let Some(b) = key_dequeue() {
            cursor_restore();
            if unsafe { ACTIVE_WINDOW == 0 } && b != 27 {
                unsafe { ACTIVE_WINDOW = 2; VGA_ROW = 0; VGA_COLUMN = 0; WINDOW_X=20; WINDOW_Y=30; }
                render_active_window();
            }
            if unsafe { ACTIVE_WINDOW != 2 } && b != 27 { continue; }
            match b {
                27 => { desktop_initialize(); unsafe { VGA_ROW = 0; VGA_COLUMN = 0; } }
                10 => {
                    console_write("\n");
                    if &line[..len] == b"help" { console_write("Commands: help, about, version, ticks, pci, clear, layout, apps, ls, mkdir, touch, write, cat, rm, fault\n"); }
                    else if filesystem_command(core::str::from_utf8(&line[..len]).unwrap_or("")) {}
                    else if &line[..len] == b"apps" {
                        console_write("Application directories:\n");
                        console_write(rust_os_app_model::PROGRAMS_DIR); console_write("\n");
                        console_write(rust_os_app_model::DESKTOP_DIR); console_write("\n");
                        console_write(rust_os_app_model::DOWNLOADS_DIR); console_write("\n");
                        serial_write("Application directories: ");
                        serial_write(rust_os_app_model::PROGRAMS_DIR); serial_write(" ");
                        serial_write(rust_os_app_model::DESKTOP_DIR); serial_write(" ");
                        serial_write(rust_os_app_model::DOWNLOADS_DIR); serial_write("\n");
                    }
                    else if &line[..len] == b"pci" {
                        console_write("PCI devices detected: ");
                        let mut n=PCI_DEVICES.load(Ordering::Relaxed); let mut d=[0u8;10]; let mut k=0;
                        if n==0 {d[0]=b'0';k=1;}
                        while n>0 {d[k]=b'0'+(n%10)as u8;n/=10;k+=1;}
                        while k>0 {k-=1;console_put(d[k]);}
                        console_write("\n");
                    }
                    else if &line[..len] == b"layout" { console_write(if KEY_LAYOUT.load(Ordering::Relaxed) == 1 { "Keyboard layout: German (ASCII transliteration)\n" } else { "Keyboard layout: US English\n" }); }
                    else if &line[..len] == b"layout us" { KEY_LAYOUT.store(0, Ordering::Relaxed); console_write("Keyboard layout set to US English.\n"); }
                    else if &line[..len] == b"layout de" { KEY_LAYOUT.store(1, Ordering::Relaxed); console_write("Keyboard layout set to German (ASCII transliteration).\n"); }
                    else if &line[..len] == b"about" { console_write("RUST-OS is an original Rust-based OS.\n"); }
                    else if &line[..len] == b"version" { console_write("RUST-OS i686 kernel 0.2.0\n"); }
                    else if &line[..len] == b"ticks" {
                        console_write("PIT ticks: ");
                        let mut n = TICKS.load(Ordering::Relaxed);
                        let mut d = [0u8; 10]; let mut k = 0;
                        if n == 0 { d[0] = 48; k = 1; }
                        while n > 0 { d[k] = 48 + (n % 10) as u8; n /= 10; k += 1; }
                        while k > 0 { k -= 1; console_put(d[k]); }
                        console_write("\n");
                    } else if &line[..len] == b"clear" { vga_clear(); }
                    else if &line[..len] == b"fault" {
                        console_write("TEST: triggering page fault at 0x30000000\n");
                        // SAFETY: this command intentionally writes to an unmapped address to validate #PF diagnostics.
                        unsafe { core::ptr::write_volatile(0x3000_0000usize as *mut u32, 0xDEAD_BEEF); }
                    } else if len != 0 { console_write("Unknown command. Type help.\n"); }
                    len = 0; console_write("RUST-OS> ");
                }
                8 => { if len > 0 { len -= 1; console_write("\x08 \x08"); } }
                32..=126 if len < line.len() => { line[len] = b; len += 1; console_put(b); }
                _ => {}
            }
        } else {
            unsafe { core::arch::asm!("hlt", options(nomem, nostack)); }
        }
    }
}

fn halt() -> ! {
    loop {
        // SAFETY: interrupts are disabled before entering the permanent halt path.
        unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); }
    }
}

extern "C" {
    fn isr_0(); fn isr_1(); fn isr_2(); fn isr_3();
    fn isr_4(); fn isr_5(); fn isr_6(); fn isr_7();
    fn isr_8(); fn isr_9(); fn isr_10(); fn isr_11();
    fn isr_12(); fn isr_13(); fn isr_14(); fn isr_15();
    fn isr_16(); fn isr_17(); fn isr_18(); fn isr_19();
    fn isr_20(); fn isr_21(); fn isr_22(); fn isr_23();
    fn isr_24(); fn isr_25(); fn isr_26(); fn isr_27();
    fn isr_28(); fn isr_29(); fn isr_30(); fn isr_31(); fn irq_12();
    fn irq_0(); fn irq_1();
}

fn install_idt() {
    let handlers: [usize; 34] = [
        isr_0 as usize, isr_1 as usize, isr_2 as usize, isr_3 as usize,
        isr_4 as usize, isr_5 as usize, isr_6 as usize, isr_7 as usize,
        isr_8 as usize, isr_9 as usize, isr_10 as usize, isr_11 as usize,
        isr_12 as usize, isr_13 as usize, isr_14 as usize, isr_15 as usize,
        isr_16 as usize, isr_17 as usize, isr_18 as usize, isr_19 as usize,
        isr_20 as usize, isr_21 as usize, isr_22 as usize, isr_23 as usize,
        isr_24 as usize, isr_25 as usize, isr_26 as usize, isr_27 as usize,
        isr_28 as usize, isr_29 as usize, isr_30 as usize, isr_31 as usize,
        irq_0 as usize, irq_1 as usize,
    ];

    // SAFETY: IDT is initialized before loading its descriptor; handlers are linked ISR stubs.
    unsafe {
        let base = core::ptr::addr_of_mut!(IDT) as *mut IdtEntry;
        for (vector, handler) in handlers.iter().enumerate() { core::ptr::write(base.add(vector), IdtEntry::interrupt_gate(*handler)); }
        core::ptr::write(base.add(44), IdtEntry::interrupt_gate(irq_12 as usize));
        let descriptor = Idtr {
            limit: (core::mem::size_of::<IdtEntry>() * IDT_ENTRIES - 1) as u16,
            base: base as u32,
        };
        core::arch::asm!("lidt [{}]", in(reg) &descriptor, options(readonly, nostack, preserves_flags));
    }
}

unsafe fn remap_pic() {
    let master_mask = unsafe { inb(PIC1_DATA) };
    let slave_mask = unsafe { inb(PIC2_DATA) };
    unsafe {
        outb(PIC1_COMMAND, 0x11);
        outb(PIC2_COMMAND, 0x11);
        outb(PIC1_DATA, 0x20);
        outb(PIC2_DATA, 0x28);
        outb(PIC1_DATA, 0x04);
        outb(PIC2_DATA, 0x02);
        outb(PIC1_DATA, 0x01);
        outb(PIC2_DATA, 0x01);
        let _ = master_mask;
        let _ = slave_mask;
        // Enable only the PIT timer and PS/2 keyboard on the master PIC.
        outb(PIC1_DATA, 0xF8); // Enable PIT, keyboard and slave cascade.
        outb(PIC2_DATA, 0xEF); // Enable IRQ12 for the auxiliary mouse.
    }
}

unsafe fn init_pit() {
    let divisor = 1_193_182u32 / PIT_HZ;
    unsafe {
        outb(PIT_COMMAND, 0x36);
        outb(PIT_CHANNEL0, divisor as u8);
        outb(PIT_CHANNEL0, (divisor >> 8) as u8);
    }
}

#[no_mangle]
pub extern "C" fn rust_interrupt_dispatch(frame: *const InterruptFrame) {
    // SAFETY: the assembly ISR passes a pointer to the saved interrupt stack frame.
    let vector = unsafe { (*frame).vector };
    match vector {
        32 => {
            TICKS.fetch_add(1, Ordering::Relaxed);
            // SAFETY: acknowledge the master PIC timer interrupt.
            unsafe { outb(PIC1_COMMAND, 0x20); }
        }
        33 => {
            let scancode = unsafe { inb(0x60) };
            keyboard_scancode(scancode);
            // SAFETY: acknowledge the master PIC keyboard interrupt.
            unsafe { outb(PIC1_COMMAND, 0x20); }
        }
        44 => {
            let byte=unsafe { inb(0x60) };
            mouse_handle_byte(byte);
            unsafe { outb(PIC2_COMMAND,0x20); outb(PIC1_COMMAND,0x20); }
        }
        _ => {
            // The ISR stub saves EDI, ESI, EBP, saved ESP, EBX, EDX,
            // ECX and EAX before the vector/error/EIP frame.
            let exception = unsafe { &*frame };
            serial_write("\n[FATAL] CPU exception vector=0x");
            serial_hex(exception.vector);
            serial_write(" error=0x");
            serial_hex(exception._error_code);
            serial_write("\n  EIP=0x");
            serial_hex(exception._eip);
            serial_write(" CS=0x");
            serial_hex(exception._cs);
            serial_write(" EFLAGS=0x");
            serial_hex(exception._eflags);
            serial_write("\n  EDI=0x");
            serial_hex(exception._edi);
            serial_write(" ESI=0x");
            serial_hex(exception._esi);
            serial_write(" EBP=0x");
            serial_hex(exception._ebp);
            serial_write(" ESP=0x");
            serial_hex(exception._saved_esp);
            serial_write("\n  EBX=0x");
            serial_hex(exception._ebx);
            serial_write(" EDX=0x");
            serial_hex(exception._edx);
            serial_write(" ECX=0x");
            serial_hex(exception._ecx);
            serial_write(" EAX=0x");
            serial_hex(exception._eax);
            if exception.vector == 14 {
                let cr2: u32;
                // SAFETY: CR2 contains the faulting linear address on #PF.
                unsafe { core::arch::asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags)); }
                serial_write("\n  CR2=0x");
                serial_hex(cr2);
            }
            serial_write("\nSystem halted.\n");
            vga_write(if exception.vector == 14 { "PAGE FAULT - SYSTEM HALTED" } else { "CPU EXCEPTION - SYSTEM HALTED" }, 24, 2, 0x4F);
            vga_write("Register dump available on serial COM1", 23, 2, 0x4F);
            halt();
        }
    }
}

core::arch::global_asm!(
    r#"
    .intel_syntax noprefix
    .macro ISR_NOERR n
      .global isr_\n
      isr_\n:
      push 0
      push \n
      jmp isr_common
    .endm
    .macro ISR_ERR n
      .global isr_\n
      isr_\n:
      push \n
      jmp isr_common
    .endm
    ISR_NOERR 0
    ISR_NOERR 1
    ISR_NOERR 2
    ISR_NOERR 3
    ISR_NOERR 4
    ISR_NOERR 5
    ISR_NOERR 6
    ISR_NOERR 7
    ISR_ERR 8
    ISR_NOERR 9
    ISR_ERR 10
    ISR_ERR 11
    ISR_ERR 12
    ISR_ERR 13
    ISR_ERR 14
    ISR_NOERR 15
    ISR_NOERR 16
    ISR_ERR 17
    ISR_NOERR 18
    ISR_NOERR 19
    ISR_NOERR 20
    ISR_ERR 21
    ISR_NOERR 22
    ISR_NOERR 23
    ISR_NOERR 24
    ISR_NOERR 25
    ISR_NOERR 26
    ISR_NOERR 27
    ISR_NOERR 28
    ISR_ERR 29
    ISR_ERR 30
    ISR_NOERR 31
    .global irq_0
    irq_0:
      push 0
      push 32
      jmp isr_common
    .global irq_1
    irq_1:
      push 0
      push 33
      jmp isr_common
    .global irq_12
    irq_12:
      push 0
      push 44
      jmp isr_common
    .global isr_common
    isr_common:
      pushad
      mov eax, esp
      and esp, 0xfffffff0
      sub esp, 12
      push eax
      call rust_interrupt_dispatch
      mov eax, [esp]
      mov esp, eax
      popad
      add esp, 8
      iretd
    "#
);

#[no_mangle]
pub extern "C" fn _start(boot_info_address: u32) -> ! {
    // Rust's i686 ABI requires SSE2. Enable OS support before any Rust code
    // can execute compiler-generated SSE instructions.
    unsafe {
        core::arch::asm!(
            "mov eax, cr0",
            "and eax, 0xFFFFFFF3",
            "or eax, 0x00000002",
            "mov cr0, eax",
            "mov eax, cr4",
            "or eax, 0x00000600",
            "mov cr4, eax",
            "fninit",
            lateout("eax") _,
            options(nostack)
        );
    }
    // The BIOS flat-binary loader copies PT_LOAD file bytes only. Explicitly
    // initialize the NOLOAD .bss region before touching Rust static state.
    unsafe { zero_bss(); }
    serial_init();
    configure_framebuffer(boot_info_address);
    // Load exception gates before physical-memory, heap and VM stress tests.
    // IF remains clear; PIC/PIT and maskable IRQs are initialized later.
    install_idt();
    serial_write("IDT exception gates: OK\n");
    desktop_initialize();
    display("RUST-OS 32-bit kernel 0.2.0", 4, 0x0F);
    display("Independent i686 kernel entry reached.", 6, 0x0A);
    display("BIOS boot and protected-mode handoff: OK", 8, 0x0A);
    display("VGA mode 13h desktop: OK", 9, 0x0A);

    if let Err(message) = unsafe { memory::initialize(boot_info_address) } {
        serial_write("FATAL: ");
        serial_write(message);
        serial_write("\n");
        halt();
    }
    serial_write("BIOS E820 memory map accepted; i686 physical allocator online.\n");
    if rust_os_vfs::initialize().is_err() { serial_write("FATAL: RAM filesystem initialization failed.\n"); halt(); }
    serial_write("RAM filesystem mounted; default directories created.\n");
    let mut fs_probe = [0u8; rust_os_vfs::MAX_NAME];
    let mut fs_probe_len = 0usize;
    let mut fs_probe_kind = rust_os_vfs::NodeKind::File;
    let mut fs_probe_size = 0u16;
    if rust_os_vfs::list_entry("/", 0, &mut fs_probe, &mut fs_probe_len, &mut fs_probe_kind, &mut fs_probe_size) {
        serial_write("RAM filesystem root listing smoke test: ");
        if let Ok(name) = core::str::from_utf8(&fs_probe[..fs_probe_len]) { serial_write(name); }
        serial_write("\n");
    } else {
        serial_write("FATAL: RAM filesystem root listing failed.\n");
        halt();
    }

    unsafe { vm::initialize(); }
    if FB_PHYSICAL.load(Ordering::Relaxed) != 0 {
        let pitch = FB_PITCH.load(Ordering::Relaxed) as usize;
        if vm::map_framebuffer(FB_PHYSICAL.load(Ordering::Relaxed), pitch * 768) {
            FB_BASE.store(0xE000_0000 + (FB_PHYSICAL.load(Ordering::Relaxed) & 0xFFF), Ordering::Relaxed);
            FB_VBE.store(true, Ordering::Release);
            desktop_initialize();
            serial_write("Framebuffer active: 1024x768x24\n");
        } else {
            serial_write("Framebuffer mapping failed; retaining VGA mode 13h.\n");
        }
    } else {
        serial_write("Framebuffer active: VGA mode 13h fallback\n");
    }
    if !unsafe { vm::run_stress_test() } {
        serial_write("FATAL: i686 virtual-memory mapping test failed.\n");
        halt();
    }
    serial_write("i686 paging, owned mapping and page-table reclamation: OK\n");

    unsafe {
        remap_pic();
        init_pit();
        init_keyboard();
        init_mouse();
    }
    serial_write("PIC remapped; PIT configured for 100 Hz.\n");
    serial_write("PS/2 controller initialized; IRQ1 enabled.\n");
    let _=pci_discover();
    unsafe { core::arch::asm!("sti", options(nomem, nostack)); }

    display("CPU interrupts enabled.", 12, 0x0E);
    loop {
        if TICKS.load(Ordering::Relaxed) >= 100 {
            display("PIT timer interrupt: OK (100 ticks)", 14, 0x0A);
            serial_write("Kernel interrupt test passed.\n");
            serial_write("PS/2 keyboard IRQ1: ready\n");
            shell();
        }
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)); }
    }
}

/// Freestanding C memory primitive used by LLVM's optimized zeroing paths.
#[no_mangle]
pub unsafe extern "C" fn memset(destination: *mut core::ffi::c_void, value: i32, count: usize) -> *mut core::ffi::c_void {
    let bytes = destination.cast::<u8>();
    unsafe {
        for index in 0..count {
            core::ptr::write_volatile(bytes.add(index), value as u8);
        }
    }
    destination
}



/// Freestanding memory-copy primitive required by LLVM's i686 lowering.
#[no_mangle]
pub unsafe extern "C" fn memcpy(
    destination: *mut core::ffi::c_void,
    source: *const core::ffi::c_void,
    count: usize,
) -> *mut core::ffi::c_void {
    let dst = destination.cast::<u8>();
    let src = source.cast::<u8>();
    for index in 0..count {
        let byte = unsafe { core::ptr::read_volatile(src.add(index)) };
        unsafe { core::ptr::write_volatile(dst.add(index), byte); }
    }
    destination
}

/// Freestanding comparison primitive required by LLVM's i686 lowering.
#[no_mangle]
pub unsafe extern "C" fn bcmp(left: *const u8, right: *const u8, count: usize) -> i32 {
    for index in 0..count {
        let a = unsafe { core::ptr::read_volatile(left.add(index)) };
        let b = unsafe { core::ptr::read_volatile(right.add(index)) };
        if a != b {
            return a as i32 - b as i32;
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn rust_eh_personality() {}

#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    log_error("RUST-OS 32-bit kernel panic");
    serial_write("\nRUST-OS 32-bit kernel panic.\n");
    vga_clear();
    vga_write("RUST-OS KERNEL PANIC", 1, 2, 0x4F);
    vga_write("System halted. Details are on serial COM1.", 3, 2, 0x4F);
    if let Some(location) = info.location() { vga_write(location.file(), 5, 2, 0x4F); }
    halt()
}
