//! VGA mode 13h pixel console for the first graphical desktop.
//! The BIOS supplies the standard 320x200x256 mode and its resident 8x8 font.

use core::ptr::{read_volatile,write_volatile};

const WIDTH:usize=320;
const HEIGHT:usize=200;
const VIDEO:*mut u8=0xA0000 as *mut u8;
const FONT:*const u8=0xFFA6E as *const u8;
const TEXT_X:usize=6;
const TEXT_Y:usize=128;
const TEXT_COLUMNS:usize=38;
const TEXT_ROWS:usize=6;
static mut COLUMN:usize=0;
static mut ROW:usize=0;
static mut COLOR:u8=8;

#[inline]
pub fn set_palette(index:u8,red:u8,green:u8,blue:u8) {
    unsafe {
        outb(0x3c8,index);
        outb(0x3c9,red.min(63));
        outb(0x3c9,green.min(63));
        outb(0x3c9,blue.min(63));
    }
}

#[inline]
unsafe fn outb(port:u16,value:u8) {
    unsafe { core::arch::asm!("out dx, al",in("dx")port,in("al")value,options(nomem,nostack,preserves_flags)); }
}

#[inline]
pub fn pixel(x:usize,y:usize,color:u8) {
    if x<WIDTH && y<HEIGHT {
        unsafe { write_volatile(VIDEO.add(y*WIDTH+x),color); }
    }
}

pub fn fill_rect(x:usize,y:usize,width:usize,height:usize,color:u8) {
    let x_end=x.saturating_add(width).min(WIDTH);
    let y_end=y.saturating_add(height).min(HEIGHT);
    for py in y.min(HEIGHT)..y_end {
        for px in x.min(WIDTH)..x_end { pixel(px,py,color); }
    }
}

pub fn draw_rect(x:usize,y:usize,width:usize,height:usize,color:u8) {
    if width==0 || height==0 { return; }
    fill_rect(x,y,width,1,color);
    fill_rect(x,y+height-1,width,1,color);
    fill_rect(x,y,1,height,color);
    fill_rect(x+width-1,y,1,height,color);
}

pub fn draw_circle(cx:usize,cy:usize,radius:usize,color:u8) {
    let mut x=radius as isize;
    let mut y=0isize;
    let mut error=1-x;
    while x>=y {
        for (px,py) in [(x,y),(y,x),(-y,x),(-x,y),(-x,-y),(-y,-x),(y,-x),(x,-y)] {
            let px=cx as isize+px;
            let py=cy as isize+py;
            if px>=0 && py>=0 { pixel(px as usize,py as usize,color); }
        }
        y+=1;
        if error<0 { error+=2*y+1; } else { x-=1; error+=2*(y-x)+1; }
    }
}

pub fn draw_text_at(x:usize,y:usize,text:&str,color:u8) {
    for (index,byte) in text.bytes().enumerate() {
        draw_glyph(x+index*8,y,byte,color);
    }
}

fn draw_glyph(x:usize,y:usize,character:u8,color:u8) {
    for row in 0..8 {
        let bits=unsafe { read_volatile(FONT.add(character as usize*8+row)) };
        for column in 0..8 {
            if bits & (0x80>>column)!=0 { pixel(x+column,y+row,color); }
        }
    }
}

fn clear_terminal() {
    fill_rect(6,128,308,48,1);
}

pub fn clear() {
    clear_terminal();
    unsafe { COLUMN=0; ROW=0; }
}

pub fn set_color(color:u8) {
    unsafe { COLOR=color; }
}

fn scroll() {
    for y in 8..TEXT_ROWS*8 {
        for x in 0..TEXT_COLUMNS*8 {
            let value=unsafe { read_volatile(VIDEO.add((TEXT_Y+y)*WIDTH+TEXT_X+x)) };
            pixel(TEXT_X+x,TEXT_Y+y-8,value);
        }
    }
    fill_rect(TEXT_X,TEXT_Y+(TEXT_ROWS-1)*8,TEXT_COLUMNS*8,8,1);
    unsafe { ROW=TEXT_ROWS-1; }
}

pub fn write_byte(byte:u8) {
    unsafe {
        match byte {
            b'\n'=>{COLUMN=0;ROW+=1;}
            b'\r'=>COLUMN=0,
            b'\t'=>{
                let next=(COLUMN+4)&!3;
                while COLUMN<next { write_byte(b' '); }
            }
            8=>{
                if COLUMN>0 {
                    COLUMN-=1;
                    fill_rect(TEXT_X+COLUMN*8,TEXT_Y+ROW*8,8,8,1);
                }
            }
            0x20..=0x7e=>{
                draw_glyph(TEXT_X+COLUMN*8,TEXT_Y+ROW*8,byte,COLOR);
                COLUMN+=1;
                if COLUMN>=TEXT_COLUMNS {COLUMN=0;ROW+=1;}
            }
            _=>{}
        }
        if ROW>=TEXT_ROWS {scroll();}
    }
}

pub fn write_str(text:&str) {
    for byte in text.bytes() { write_byte(byte); }
}

pub fn write_line(text:&str) {
    write_str(text);
    write_byte(b'\n');
}

pub fn initialize() {
    crate::desktop::initialize();
    clear();
    set_color(8);
}

pub fn write_u32(mut value:u32) {
    let mut buffer=[0u8;10];
    let mut cursor=buffer.len();
    if value==0 {write_byte(b'0');return;}
    while value>0 {
        cursor-=1;
        buffer[cursor]=b'0'+(value%10) as u8;
        value/=10;
    }
    for byte in &buffer[cursor..] {write_byte(*byte);}
}
