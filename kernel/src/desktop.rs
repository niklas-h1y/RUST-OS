//! Theme-aware kernel desktop with double-click launcher panels.
use crate::console;
const NAMES:[&str;7]=["LIGHT","DARK","RED","NEON","CYBER","BLUE","MOONLIGHT"];
const ACCENT:[u8;7]=[9,11,13,10,12,14,7];
static mut THEME:usize=1;
static mut SETTINGS:bool=false;
static mut LAST_APP:usize=usize::MAX;
static mut LAST_TICK:u64=0;
static mut LARGE_CURSOR:bool=false;
static mut SHOW_TASKBAR:bool=true;
static mut CURSOR_X:usize=usize::MAX;
static mut CURSOR_Y:usize=usize::MAX;
fn theme(t:usize){
 let p:[[(u8,u8,u8);4];7]=[
 [(56,58,62),(63,63,63),(48,51,56),(8,18,30)],[(3,5,9),(8,12,19),(17,24,36),(5,9,16)],
 [(8,3,7),(28,7,12),(55,12,18),(63,22,25)],[(2,8,10),(4,25,25),(8,48,42),(0,63,55)],
 [(2,3,13),(9,8,30),(22,18,55),(36,20,63)],[(3,8,19),(8,18,38),(14,31,57),(18,38,63)],
 [(4,5,16),(12,14,34),(24,27,52),(35,38,63)]];
 let a=p[t.min(6)];let c=[a[0],a[1],a[2],a[3],(18,24,34),(28,37,51),(39,49,65),(52,58,67),(63,63,63),(63,63,63),(63,43,15),(16,53,39),(48,25,59),(58,18,25),(22,39,59),(5,9,16)];
 for(i,(r,g,b))in c.iter().copied().enumerate(){console::set_palette(i as u8,r,g,b);}
}
fn panel(x:usize,y:usize,w:usize,h:usize,fill:u8,border:u8){
 for row in 0..h{let inset=if row<5{5-row}else if row>=h.saturating_sub(5){5-(h-1-row)}else{0};console::fill_rect(x+inset,y+row,w.saturating_sub(inset*2),1,fill);if inset==0{console::pixel(x,y+row,border);console::pixel(x+w-1,y+row,border);}}
 console::fill_rect(x+5,y,w.saturating_sub(10),1,border);console::fill_rect(x+5,y+h-1,w.saturating_sub(10),1,border);
}
fn wallpaper(){console::fill_rect(0,0,320,200,15);for y in 0..184{console::fill_rect(0,y,320,1,if y<92{1}else{2});}console::draw_circle(270,48,43,3);console::draw_circle(270,48,30,2);console::draw_text_at(10,7,"RUST-OS",9);console::draw_text_at(242,7,"DESKTOP",7);}
fn launcher(x:usize,label:&str,color:u8){panel(x,34,54,58,2,4);panel(x+8,40,38,34,1,color);console::draw_circle(x+27,57,9,color);console::draw_text_at(x+7,80,label,8);}
fn desktop(){unsafe{CURSOR_X=usize::MAX;CURSOR_Y=usize::MAX;}wallpaper();launcher(18,"FILES",10);launcher(88,"TERMINAL",11);launcher(174,"SETTINGS",12);panel(8,104,304,70,1,4);console::draw_text_at(18,112,"SYSTEM CONSOLE",7);console::draw_text_at(18,132,"Desktop ready.",8);console::draw_text_at(18,145,"Double-click an icon to open.",8);if unsafe{SHOW_TASKBAR}{panel(0,182,320,18,0,4);console::draw_text_at(10,187,"START",9);console::draw_text_at(72,187,"RUST-OS",11);console::draw_text_at(245,187,"READY",7);}}
fn settings(){unsafe{CURSOR_X=usize::MAX;CURSOR_Y=usize::MAX;}wallpaper();panel(8,26,304,150,1,4);console::draw_text_at(18,34,"SETTINGS / THEMES",9);for i in 0..7{let x=18+(i%2)*145;let y=49+(i/2)*23;panel(x,y,132,19,if unsafe{THEME==i}{3}else{2},if unsafe{THEME==i}{ACCENT[i]}else{4});console::fill_rect(x+5,y+5,9,9,ACCENT[i]);console::draw_text_at(x+20,y+6,NAMES[i],8);}console::draw_text_at(18,145,"CURSOR SIZE",7);console::draw_text_at(112,145,if unsafe{LARGE_CURSOR}{"LARGE"}else{"NORMAL"},11);console::draw_text_at(174,145,"TASKBAR",7);console::draw_text_at(246,145,if unsafe{SHOW_TASKBAR}{"ON"}else{"OFF"},11);console::draw_text_at(18,163,"Click a theme or option; ESC returns.",8);}
fn app(app:usize){unsafe{CURSOR_X=usize::MAX;CURSOR_Y=usize::MAX;}wallpaper();panel(20,35,280,130,1,4);panel(20,35,280,20,3,4);console::draw_text_at(31,41,if app==0{"FILES"}else{"TERMINAL"},9);if app==0{console::draw_text_at(34,70,"HOME",11);console::draw_text_at(34,88,"PROGRAMS",8);console::draw_text_at(34,104,"DESKTOP",8);console::draw_text_at(34,120,"DOWNLOADS",8);}else{console::draw_text_at(34,72,"RUST-OS TERMINAL",11);console::draw_text_at(34,94,"Keyboard shell remains available.",8);}console::draw_text_at(34,145,"ESC returns to desktop",7);}
pub fn initialize(){theme(unsafe{THEME});desktop();crate::serial::write_str("Theme-aware desktop initialized.\n");}
fn click(x:usize,y:usize){if unsafe{SETTINGS}{if(49..137).contains(&y){let i=(y-49)/23*2+if x>=163{1}else{0};if i<7{unsafe{THEME=i};theme(i);settings();return;}}if(137..157).contains(&y){if x<160{unsafe{LARGE_CURSOR=!LARGE_CURSOR;}}else{unsafe{SHOW_TASKBAR=!SHOW_TASKBAR;}}settings();}return;}let a=if(18..72).contains(&x)&&(34..92).contains(&y){Some(0)}else if(88..142).contains(&x)&&(34..92).contains(&y){Some(1)}else if(174..228).contains(&x)&&(34..92).contains(&y){Some(2)}else{None};if let Some(a)=a{let now=crate::interrupts::ticks();let twice=unsafe{LAST_APP==a&&now.wrapping_sub(LAST_TICK)<=45};unsafe{LAST_APP=a;LAST_TICK=now;}if twice{if a==2{unsafe{SETTINGS=true};settings();}else{app(a);}crate::serial::write_str("Desktop panel opened; native process launching is not implemented.\n");}else{console::draw_text_at(18,91,"Selected - double-click to open",11);}}}
pub fn poll_mouse(){let(x,y)=crate::mouse::position();unsafe{if CURSOR_X!=usize::MAX{pointer(CURSOR_X,CURSOR_Y);}if CURSOR_X!=x||CURSOR_Y!=y{pointer(x,y);}CURSOR_X=x;CURSOR_Y=y;}if let Some((x,y,b))=crate::mouse::take_click(){if b&1!=0{click(x,y);}}}
pub fn handle_key(b:u8){if b==27{unsafe{SETTINGS=false;LAST_APP=usize::MAX;}desktop();}}
fn pointer(x:usize,y:usize){let p:&[(isize,isize)]=if unsafe{LARGE_CURSOR}{&[(0,0),(1,0),(2,0),(0,1),(1,1),(2,1),(0,2),(1,2),(2,2),(0,3),(0,4)]}else{&[(0,0),(1,1),(2,2),(3,3),(4,4),(1,0),(2,0),(3,0),(1,2),(2,3),(3,4)]};for&(dx,dy)in p{let px=x as isize+dx;let py=y as isize+dy;if px>=0&&py>=0&&px<320&&py<200{let v=unsafe{(0xA0000 as *mut u8).add(py as usize*320+px as usize)};let old=unsafe{core::ptr::read_volatile(v)};unsafe{core::ptr::write_volatile(v,old^0xff);}}}}
