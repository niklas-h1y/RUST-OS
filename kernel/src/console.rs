//! Scaled framebuffer console. Legacy v1 boots retain VGA mode 13h;
//! VBE v2 boots use a 1024x768x24 linear framebuffer.
use core::ptr::{read_volatile,write_volatile};
use rust_os_boot_core::BootInfo;

const LOGICAL_WIDTH:usize=320;
const LOGICAL_HEIGHT:usize=200;
const FONT:*const u8=0xFFA6E as *const u8;
static mut TEXT_X:usize=32;
static mut TEXT_Y:usize=95;
static mut TEXT_COLUMNS:usize=31;
static mut TEXT_ROWS:usize=8;
static mut COLUMN:usize=0;
static mut ROW:usize=0;
static mut COLOR:u8=8;
static mut FB_BASE:usize=0xA0000;
static mut FB_PITCH:usize=320;
static mut FB_WIDTH:usize=320;
static mut FB_HEIGHT:usize=200;
static mut FB_BPP:usize=8;
static mut SCALE:usize=1;
static mut OFFSET_X:usize=0;
static mut OFFSET_Y:usize=0;
static mut CURSOR_SAVED:bool=false;
static mut CURSOR_X:usize=0;
static mut CURSOR_Y:usize=0;
static mut CURSOR_BACKUP:[[u8;4];15*16]=[[0;4];15*16];
static mut PALETTE:[[u8;3];16]=[
 [0,0,0],[12,16,24],[20,27,40],[28,38,55],
 [40,48,62],[48,55,63],[63,63,63],[45,50,58],
 [55,58,63],[10,40,58],[10,55,42],[55,38,8],
 [40,20,58],[58,12,20],[15,32,58],[2,4,8],
];

#[inline]
pub fn set_palette(index:u8,red:u8,green:u8,blue:u8){
 let i=index as usize;
 if i<16 {unsafe{PALETTE[i]=[red.min(63),green.min(63),blue.min(63)];}}
 if unsafe{FB_BPP==8}{unsafe{outb(0x3c8,index);outb(0x3c9,red.min(63));outb(0x3c9,green.min(63));outb(0x3c9,blue.min(63));}}
}
#[inline]
unsafe fn outb(port:u16,value:u8){unsafe{core::arch::asm!("out dx, al",in("dx")port,in("al")value,options(nomem,nostack,preserves_flags));}}
#[inline]
fn native_pixel(x:usize,y:usize,color:u8){
 let (base,pitch,bpp)=unsafe{(FB_BASE,FB_PITCH,FB_BPP)};
 if x>=unsafe{FB_WIDTH}||y>=unsafe{FB_HEIGHT}{return;}
 let ptr=unsafe{(base as *mut u8).add(y*pitch+x*(bpp/8))};
 if bpp==8 {unsafe{write_volatile(ptr,color);}}
 else {
  let rgb=unsafe{PALETTE[(color as usize).min(15)]};
  let r=(rgb[0] as u16*255/63) as u8;
  let g=(rgb[1] as u16*255/63) as u8;
  let b=(rgb[2] as u16*255/63) as u8;
  unsafe{write_volatile(ptr,b);write_volatile(ptr.add(1),g);write_volatile(ptr.add(2),r);}
  if bpp==32 {unsafe{write_volatile(ptr.add(3),0);}}
 }
}
#[inline]
pub fn pixel(x:usize,y:usize,color:u8){
 if x>=LOGICAL_WIDTH||y>=LOGICAL_HEIGHT{return;}
 let (scale,ox,oy)=unsafe{(SCALE,OFFSET_X,OFFSET_Y)};
 let sx=ox+x*scale;let sy=oy+y*scale;
 for dy in 0..scale{for dx in 0..scale{native_pixel(sx+dx,sy+dy,color);}}
}
pub fn invert_pixel(x:usize,y:usize){
 if x>=LOGICAL_WIDTH||y>=LOGICAL_HEIGHT{return;}
 let (scale,ox,oy,bpp,base,pitch)=unsafe{(SCALE,OFFSET_X,OFFSET_Y,FB_BPP,FB_BASE,FB_PITCH)};
 let bytes=bpp/8;
 for dy in 0..scale{for dx in 0..scale{
  let p=unsafe{(base as *mut u8).add((oy+y*scale+dy)*pitch+(ox+x*scale+dx)*bytes)};
  if bytes==1 {let v=unsafe{read_volatile(p)};unsafe{write_volatile(p,v^0xff);}}
  else {for n in 0..3{let v=unsafe{read_volatile(p.add(n))};unsafe{write_volatile(p.add(n),v^0xff);}}}
 }}
}

const CURSOR_POINTS:[(usize,usize);15]=[(0,0),(0,1),(0,2),(0,3),(0,4),(1,1),(1,2),(1,3),(1,4),(2,2),(2,3),(2,4),(3,3),(3,4),(4,4)];
/// Restore the exact framebuffer bytes covered by the software pointer.
pub fn cursor_restore(){
 unsafe{
  if !CURSOR_SAVED{return;}
  let(base,pitch,bpp,scale,ox,oy)=(FB_BASE,FB_PITCH,FB_BPP,SCALE,OFFSET_X,OFFSET_Y);
  let bytes=bpp/8;
  for(i,(dx,dy))in CURSOR_POINTS.iter().copied().enumerate(){
   if CURSOR_X+dx>=LOGICAL_WIDTH||CURSOR_Y+dy>=LOGICAL_HEIGHT{continue;}
   let x=ox+(CURSOR_X+dx)*scale;let y=oy+(CURSOR_Y+dy)*scale;
   for sy in 0..scale.min(4){for sx in 0..scale.min(4){
    let p=(base as *mut u8).add((y+sy)*pitch+(x+sx)*bytes);
    for b in 0..bytes.min(4){write_volatile(p.add(b),CURSOR_BACKUP[i*16+sy*4+sx][b]);}
   }}
  }
  CURSOR_SAVED=false;
 }
}
/// Draw a single arrow cursor using save-under instead of XOR toggling.
pub fn cursor_draw(x:usize,y:usize){
 cursor_restore();
 unsafe{
  let(base,pitch,bpp,scale,ox,oy)=(FB_BASE,FB_PITCH,FB_BPP,SCALE,OFFSET_X,OFFSET_Y);
  let bytes=bpp/8;
  CURSOR_X=x;CURSOR_Y=y;
  for(i,(dx,dy))in CURSOR_POINTS.iter().copied().enumerate(){
   let lx=x+dx;let ly=y+dy;if lx>=LOGICAL_WIDTH||ly>=LOGICAL_HEIGHT{continue;}
   let px=ox+lx*scale;let py=oy+ly*scale;
   for sy in 0..scale.min(4){for sx in 0..scale.min(4){
    let p=(base as *mut u8).add((py+sy)*pitch+(px+sx)*bytes);
    for b in 0..bytes.min(4){CURSOR_BACKUP[i*16+sy*4+sx][b]=read_volatile(p.add(b));}
   }}
  }
  CURSOR_SAVED=true;
 }
 for(dx,dy)in CURSOR_POINTS{pixel(x+dx,y+dy,0);}
 for(dx,dy)in[(0,0),(0,1),(0,2),(0,3),(1,1),(1,2),(2,2)]{pixel(x+dx,y+dy,6);}
}
pub fn fill_rect(x:usize,y:usize,width:usize,height:usize,color:u8){
 let x_end=x.saturating_add(width).min(LOGICAL_WIDTH);
 let y_end=y.saturating_add(height).min(LOGICAL_HEIGHT);
 for py in y.min(LOGICAL_HEIGHT)..y_end{for px in x.min(LOGICAL_WIDTH)..x_end{pixel(px,py,color);}}
}
pub fn draw_rect(x:usize,y:usize,width:usize,height:usize,color:u8){
 if width==0||height==0{return;}fill_rect(x,y,width,1,color);fill_rect(x,y+height-1,width,1,color);fill_rect(x,y,1,height,color);fill_rect(x+width-1,y,1,height,color);
}
pub fn draw_circle(cx:usize,cy:usize,radius:usize,color:u8){
 let mut x=radius as isize;let mut y=0isize;let mut error=1-x;
 while x>=y{for(px,py)in[(x,y),(y,x),(-y,x),(-x,y),(-x,-y),(-y,-x),(y,-x),(x,-y)]{let px=cx as isize+px;let py=cy as isize+py;if px>=0&&py>=0{pixel(px as usize,py as usize,color);}}y+=1;if error<0{error+=2*y+1;}else{x-=1;error+=2*(y-x)+1;}}
}
pub fn draw_text_at(x:usize,y:usize,text:&str,color:u8){for(index,byte)in text.bytes().enumerate(){draw_glyph(x+index*8,y,byte,color);}}
fn draw_glyph(x:usize,y:usize,character:u8,color:u8){for row in 0..8{let bits=unsafe{read_volatile(FONT.add(character as usize*8+row))};for column in 0..8{if bits&(0x80>>column)!=0{pixel(x+column,y+row,color);}}}}
fn clear_terminal(){let(x,y,columns,rows)=unsafe{(TEXT_X,TEXT_Y,TEXT_COLUMNS,TEXT_ROWS)};fill_rect(x,y,columns*8,rows*8,1);}
pub fn set_terminal_area(x:usize,y:usize,columns:usize,rows:usize){unsafe{TEXT_X=x.min(320);TEXT_Y=y.min(200);TEXT_COLUMNS=columns.max(1).min((320-TEXT_X)/8);TEXT_ROWS=rows.max(1).min((200-TEXT_Y)/8);COLUMN=0;ROW=0;}clear_terminal();}
pub fn clear(){clear_terminal();unsafe{COLUMN=0;ROW=0;}}
pub fn set_color(color:u8){unsafe{COLOR=color;}}
fn scroll(){
 let (scale,ox,oy,pitch,bpp,text_x,text_y,text_columns,text_rows)=unsafe{(SCALE,OFFSET_X,OFFSET_Y,FB_PITCH,FB_BPP,TEXT_X,TEXT_Y,TEXT_COLUMNS,TEXT_ROWS)};
 let bytes=bpp/8;let row_bytes=text_columns*8*scale*bytes;
 let start_x=ox+text_x*scale;let start_y=oy+text_y*scale;
 let rows=(text_rows*8-8)*scale;
 for row in 0..rows{
  let src=unsafe{(FB_BASE as *const u8).add((start_y+row+8*scale)*pitch+start_x*bytes)};
  let dst=unsafe{(FB_BASE as *mut u8).add((start_y+row)*pitch+start_x*bytes)};
  // Framebuffers are device memory: copy through volatile byte accesses
  // rather than allowing LLVM to turn the scroll into a vectorized memcpy.
  for offset in 0..row_bytes{
   let value=unsafe{read_volatile(src.add(offset))};
   unsafe{write_volatile(dst.add(offset),value);}
  }
 }
 fill_rect(text_x,text_y+(text_rows-1)*8,text_columns*8,8,1);
 unsafe{ROW=text_rows-1;}
}
pub fn write_byte(byte:u8){
 if !crate::desktop::terminal_visible(){return;}
 unsafe{match byte{b'\n'=>{COLUMN=0;ROW+=1;},b'\r'=>COLUMN=0,b'\t'=>{let next=(COLUMN+4)&!3;while COLUMN<next{write_byte(b' ');}},8=>{if COLUMN>0{COLUMN-=1;fill_rect(TEXT_X+COLUMN*8,TEXT_Y+ROW*8,8,8,1);}},0x20..=0x7e=>{draw_glyph(TEXT_X+COLUMN*8,TEXT_Y+ROW*8,byte,COLOR);COLUMN+=1;if COLUMN>=TEXT_COLUMNS{COLUMN=0;ROW+=1;}},_=>{}}if ROW>=TEXT_ROWS{scroll();}}
}
pub fn write_str(text:&str){for byte in text.bytes(){write_byte(byte);}}
pub fn write_line(text:&str){write_str(text);write_byte(b'\n');}
pub fn initialize(info:&BootInfo){
 unsafe{
  if info.version>=2{
   FB_BASE=info.framebuffer_address as usize;FB_PITCH=info.framebuffer_pitch as usize;FB_WIDTH=info.framebuffer_width as usize;FB_HEIGHT=info.framebuffer_height as usize;FB_BPP=info.framebuffer_bpp as usize;
   SCALE=(FB_WIDTH/LOGICAL_WIDTH).min(FB_HEIGHT/LOGICAL_HEIGHT).max(1);
   OFFSET_X=(FB_WIDTH-LOGICAL_WIDTH*SCALE)/2;OFFSET_Y=(FB_HEIGHT-LOGICAL_HEIGHT*SCALE)/2;
  }else{FB_BASE=0xA0000;FB_PITCH=320;FB_WIDTH=320;FB_HEIGHT=200;FB_BPP=8;SCALE=1;OFFSET_X=0;OFFSET_Y=0;}
  COLUMN=0;ROW=0;
  for y in 0..FB_HEIGHT { for x in 0..FB_WIDTH { native_pixel(x,y,15); } }
 }
 if info.version>=2 {
  crate::serial::write_str("Framebuffer active: ");
  crate::serial::write_u32(info.framebuffer_width);
  crate::serial::write_str("x");
  crate::serial::write_u32(info.framebuffer_height);
  crate::serial::write_str("x");
  crate::serial::write_u32(info.framebuffer_bpp);
  crate::serial::write_str("\n");
 } else {
  crate::serial::write_str("Framebuffer active: VGA mode 13h 320x200x8\n");
 }
 crate::desktop::initialize();set_color(8);
}
pub fn write_u32(mut value:u32){let mut buffer=[0u8;10];let mut cursor=buffer.len();if value==0{write_byte(b'0');return;}while value>0{cursor-=1;buffer[cursor]=b'0'+(value%10)as u8;value/=10;}for byte in &buffer[cursor..]{write_byte(*byte);}}
