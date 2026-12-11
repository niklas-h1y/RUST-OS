//! Small desktop window manager for the x86_64 framebuffer.
use crate::console;

const FILES:usize=1;
const TERMINAL:usize=2;
const SETTINGS:usize=3;
const WINDOW_W:usize=280;
const WINDOW_H:usize=146;
static mut THEME:usize=1;
static mut ACTIVE:usize=0;
static mut WINDOW_X:usize=20;
static mut WINDOW_Y:usize=30;
static mut MAXIMIZED:bool=false;
static mut DRAGGING:bool=false;
static mut DRAG_OFFSET_X:usize=0;
static mut DRAG_OFFSET_Y:usize=0;
static mut FILE_SELECTION:usize=0;
static mut LAST_TITLE_CLICK:u64=0;
static mut LAST_TITLE_POS:(usize,usize)=(0,0);

const NAMES:[&str;7]=["LIGHT","DARK","RED","NEON","CYBER","BLUE","MOONLIGHT"];
const ACCENT:[u8;7]=[9,11,13,10,12,14,7];

fn theme(t:usize){
 let palettes:[[(u8,u8,u8);4];7]=[
 [(56,58,62),(63,63,63),(48,51,56),(8,18,30)],
 [(3,5,9),(8,12,19),(17,24,36),(5,9,16)],
 [(8,3,7),(28,7,12),(55,12,18),(63,22,25)],
 [(2,8,10),(4,25,25),(8,48,42),(0,63,55)],
 [(2,3,13),(9,8,30),(22,18,55),(36,20,63)],
 [(3,8,19),(8,18,38),(14,31,57),(18,38,63)],
 [(4,5,16),(12,14,34),(24,27,52),(35,38,63)]];
 let a=palettes[t.min(6)];
 let colors=[a[0],a[1],a[2],a[3],(18,24,34),(28,37,51),(39,49,65),(52,58,67),(63,63,63),(63,63,63),(63,43,15),(16,53,39),(48,25,59),(58,18,25),(22,39,59),(5,9,16)];
 for(i,(r,g,b))in colors.iter().copied().enumerate(){console::set_palette(i as u8,r,g,b);}
}
fn inset(radius:usize,dy:usize)->usize{let mut x=0usize;let limit=radius*radius-dy*dy;while(x+1)*(x+1)<=limit{x+=1;}radius-x}
fn panel(x:usize,y:usize,w:usize,h:usize,fill:u8,border:u8){
 if w<2||h<2{return;}
 let radius=7usize.min(w/2).min(h/2);
 for row in 0..h{
  let dy=if row<radius{radius-row}else if row>=h-radius{row-(h-radius-1)}else{0};
  let cut=if dy==0{0}else{inset(radius,dy)};
  let left=x+cut;let width=w.saturating_sub(cut*2);if width==0{continue;}
  console::fill_rect(left,y+row,width,1,fill);
  if row==0||row+1==h{console::fill_rect(left,y+row,width,1,border);}
  else{console::pixel(left,y+row,border);console::pixel(left+width-1,y+row,border);}
 }
}
fn wallpaper(){
 console::fill_rect(0,0,320,200,15);
 for y in 0..184{console::fill_rect(0,y,320,1,if y<92{1}else{2});}
 console::draw_circle(270,48,43,3);console::draw_circle(270,48,30,2);
 console::draw_text_at(10,7,"RUST-OS",9);
 panel(0,181,320,19,0,4);
 console::draw_text_at(12,187,"RUST-OS",11);
 console::draw_text_at(272,187,"READY",7);
}
fn launcher(x:usize,label:&str,color:u8){
 panel(x,34,48,52,2,4);panel(x+7,40,34,30,1,color);
 console::draw_circle(x+24,55,8,color);console::draw_text_at(x+4,78,label,8);
}
fn desktop(){
 console::cursor_restore();
 unsafe{ACTIVE=0;DRAGGING=false;MAXIMIZED=false;}
 wallpaper();launcher(22,"FILES",10);launcher(91,"TERMINAL",11);launcher(184,"SETTINGS",12);
}
fn control(x:usize,y:usize,kind:usize){
 let color=match kind{0=>13,1=>11,_=>10};
 panel(x,y,13,13,color,color);
 match kind{
  0=>for i in 0..5{console::pixel(x+4+i,y+4+i,8);console::pixel(x+8-i,y+4+i,8);},
  1=>console::fill_rect(x+3,y+8,7,2,8),
  _=>{console::draw_rect(x+3,y+3,7,7,8);},
 }
}
fn draw_window(){
 console::cursor_restore();
 let(which,x,y,maximized)=unsafe{(ACTIVE,WINDOW_X,WINDOW_Y,MAXIMIZED)};
 if which==0{desktop();return;}
 wallpaper();
 let (x,y,w,h)=if maximized{(4,20,312,157)}else{(x,y,WINDOW_W,WINDOW_H)};
 unsafe{WINDOW_X=x;WINDOW_Y=y;}
 panel(x,y,w,h,1,4);
 panel(x+1,y+1,w-2,22,3,4);
 console::draw_text_at(x+12,y+8,match which{FILES=>"File Explorer",TERMINAL=>"Terminal",_=>"Settings"},11);
 control(x+w-20,y+5,0);
 control(x+w-36,y+5,2);
 control(x+w-52,y+5,1);
 console::fill_rect(x+8,y+25,w-16,1,4);
 match which{
  FILES=>{
   console::draw_text_at(x+16,y+36,"HOME",11);
   for(i,label)in["PROGRAMS","DESKTOP","DOWNLOADS","DOCUMENTS"].iter().enumerate(){
    let ry=y+54+i*21;let selected=unsafe{FILE_SELECTION==i};
    panel(x+12,ry,w-24,18,if selected{3}else{1},if selected{10}else{4});
    console::draw_text_at(x+22,ry+5,label,if selected{11}else{8});
   }
   console::draw_text_at(x+16,y+h-15,"RUST-OS RAM FILESYSTEM",7);
  },
  TERMINAL=>{
   console::draw_text_at(x+16,y+36,"RUST-OS KERNEL SHELL",11);
   console::draw_text_at(x+16,y+49,"Type help to see available commands.",8);
   console::set_terminal_area(x+12,y+65,(w-24)/8,(h-76)/8);
   console::set_color(11);console::write_str("rustos");console::set_color(8);console::write_str("> ");
  },
  _=>{
   console::draw_text_at(x+16,y+36,"ACCENT AND APPEARANCE",11);
   for i in 0..7{
    let px=x+16+(i%2)*124;let py=y+55+(i/2)*20;
    panel(px,py,112,17,if unsafe{THEME==i}{3}else{1},if unsafe{THEME==i}{ACCENT[i]}else{4});
    console::fill_rect(px+6,py+4,8,8,ACCENT[i]);console::draw_text_at(px+20,py+5,NAMES[i],8);
   }
  }
 }
}
fn open(which:usize){
 unsafe{ACTIVE=which;WINDOW_X=20;WINDOW_Y=30;MAXIMIZED=false;DRAGGING=false;}
 draw_window();
 crate::serial::write_str("Desktop window opened.\n");
}
pub fn terminal_visible()->bool{unsafe{ACTIVE==TERMINAL}}
pub fn initialize(){theme(unsafe{THEME});desktop();crate::serial::write_str("Graphical desktop: rounded minimal launcher UI initialized.\n");}
fn click(x:usize,y:usize){
 let active=unsafe{ACTIVE};
 if active==0{
  let selected=if(22..70).contains(&x)&&(34..86).contains(&y){Some(FILES)}
   else if(91..139).contains(&x)&&(34..86).contains(&y){Some(TERMINAL)}
   else if(184..232).contains(&x)&&(34..86).contains(&y){Some(SETTINGS)}else{None};
  if let Some(app)=selected{open(app);}return;
 }
 let(wx,wy,maximized)=unsafe{(WINDOW_X,WINDOW_Y,MAXIMIZED)};
 if (wx+WINDOW_W-21..wx+WINDOW_W-7).contains(&x)&&(wy+4..wy+20).contains(&y){desktop();return;}
 if (wx+WINDOW_W-37..wx+WINDOW_W-23).contains(&x)&&(wy+4..wy+20).contains(&y){unsafe{MAXIMIZED=!maximized;WINDOW_X=if maximized{20}else{4};WINDOW_Y=if maximized{30}else{20};}draw_window();return;}
 if (wx+WINDOW_W-53..wx+WINDOW_W-39).contains(&x)&&(wy+4..wy+20).contains(&y){desktop();return;}
 if !maximized&&(wx..wx+WINDOW_W).contains(&x)&&(wy..wy+25).contains(&y){
  let now=crate::interrupts::ticks();
  let twice=unsafe{LAST_TITLE_POS==(x,y)&&now.wrapping_sub(LAST_TITLE_CLICK)<=35};
  unsafe{LAST_TITLE_CLICK=now;LAST_TITLE_POS=(x,y);}
  if twice{unsafe{MAXIMIZED=true;WINDOW_X=4;WINDOW_Y=20;}}else{unsafe{DRAGGING=true;DRAG_OFFSET_X=x-wx;DRAG_OFFSET_Y=y-wy;}}
  draw_window();return;
 }
 if active==FILES&&(wy+54..wy+138).contains(&y){
  let row=((y-(wy+54))/21).min(3);
  unsafe{FILE_SELECTION=row;}draw_window();return;
 }
 if active==SETTINGS&&(wy+55..wy+132).contains(&y){
  let col=if x>=wx+140{1}else{0};let row=(y-(wy+55))/20;let selected=row*2+col;
  if selected<7{unsafe{THEME=selected;}theme(selected);draw_window();}return;
 }
}
pub fn poll_mouse(){
 let(x,y)=crate::mouse::position();
 console::cursor_restore();
 if let Some((cx,cy,buttons))=crate::mouse::take_click(){if buttons&1!=0{click(cx,cy);}}
 if unsafe{DRAGGING}{
  if crate::mouse::buttons()&1==0{unsafe{DRAGGING=false;}}
  else{
   let(dx,dy,wx,wy)=unsafe{(DRAG_OFFSET_X,DRAG_OFFSET_Y,WINDOW_X,WINDOW_Y)};
   let nx=x.saturating_sub(dx).min(320-WINDOW_W);
   let ny=y.saturating_sub(dy).min(181-WINDOW_H);
   if nx!=wx||ny!=wy{unsafe{WINDOW_X=nx;WINDOW_Y=ny;}draw_window();}
  }
 }
 console::cursor_draw(x,y);
}
pub fn handle_key(byte:u8){
 if byte==27{if unsafe{ACTIVE!=0}{desktop();}return;}
 if unsafe{ACTIVE==0}{open(TERMINAL);}
}
