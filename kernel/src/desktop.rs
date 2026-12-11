//! First graphical desktop surface for the legacy BIOS display path.
//! The initial UI is intentionally kernel-resident until native processes exist.

use crate::console;

pub fn initialize() {
    // VGA's BIOS mode 13h palette uses 6-bit DAC channels.
    const PALETTE: [(u8,u8,u8);16] = [
        (2,4,9), (4,9,18), (8,16,30), (12,25,43),
        (18,35,54), (25,46,67), (32,59,80), (42,72,92),
        (50,57,68), (63,63,63), (63,45,16), (25,55,39),
        (42,35,62), (58,28,28), (32,39,50), (5,9,16),
    ];
    for (index,(r,g,b)) in PALETTE.iter().copied().enumerate() {
        console::set_palette(index as u8,r,g,b);
    }

    console::fill_rect(0,0,320,200,0);
    for y in 0..108 {
        let shade = if y < 54 { 1 } else { 2 };
        console::fill_rect(0,y,320,1,shade);
    }
    console::fill_rect(0,18,320,1,4);
    console::draw_text_at(8,5,"RUST-OS",9);
    console::draw_text_at(218,6,"DESKTOP PREVIEW",7);

    // Compact launchers keep the desktop open for additional applications.
    draw_file_icon(10,27);
    draw_terminal_icon(56,27);
    draw_settings_icon(102,27);
    console::draw_text_at(10,65,"Files",8);
    console::draw_text_at(53,65,"Terminal",8);
    console::draw_text_at(102,65,"Settings",8);

    console::draw_text_at(7,91,"SYSTEM CONSOLE",7);
    console::fill_rect(4,101,312,77,1);
    console::draw_rect(4,101,312,77,4);

    // Full-width taskbar with a start button and room for app launchers.
    console::fill_rect(0,180,320,20,15);
    console::fill_rect(5,183,52,14,4);
    console::draw_text_at(12,186,"START",9);
    console::fill_rect(64,183,1,14,8);
    console::draw_text_at(72,186,"RUST-OS",11);
    console::draw_text_at(222,186,"READY",7);

    crate::serial::write_str("Graphical desktop: VGA mode 13h, 320x200, compact 36x36 launchers and taskbar.\n");
}

fn draw_file_icon(x:usize,y:usize) {
    console::fill_rect(x,y,36,32,2); console::draw_rect(x,y,36,32,4);
    console::fill_rect(x+7,y+10,22,15,10); console::fill_rect(x+8,y+7,11,5,10);
    console::fill_rect(x+10,y+15,16,2,8); console::fill_rect(x+10,y+20,12,2,8);
}

fn draw_terminal_icon(x:usize,y:usize) {
    console::fill_rect(x,y,36,32,2); console::draw_rect(x,y,36,32,4);
    console::fill_rect(x+5,y+6,26,20,0); console::draw_rect(x+5,y+6,26,20,7);
    console::fill_rect(x+6,y+7,24,5,4); console::draw_text_at(x+8,y+8,"T",8);
    console::draw_text_at(x+9,y+16,">_",11);
}

fn draw_settings_icon(x:usize,y:usize) {
    console::fill_rect(x,y,36,32,2); console::draw_rect(x,y,36,32,4);
    let cx=x+18; let cy=y+16;
    for (dx,dy) in [(0isize,-9isize),(7,-7),(9,0),(7,7),(0,9),(-7,7),(-9,0),(-7,-7)] {
        console::fill_rect((cx as isize+dx-1) as usize,(cy as isize+dy-1) as usize,3,3,12);
    }
    console::draw_circle(cx,cy,6,12); console::fill_rect(cx-2,cy-2,5,5,2);
}

/// Draw a small XOR pointer. Redrawing the previous position restores the
/// exact pixels beneath it, so pointer movement never leaves trails.
pub fn poll_mouse() {
    static mut LAST_X:usize=usize::MAX;
    static mut LAST_Y:usize=usize::MAX;
    let (x,y)=crate::mouse::position();
    unsafe{
        if LAST_X!=usize::MAX { toggle_pointer(LAST_X,LAST_Y); }
        toggle_pointer(x,y);
        LAST_X=x; LAST_Y=y;
    }
    if let Some((click_x,click_y,buttons))=crate::mouse::take_click(){
        if buttons&1!=0 {
            let selection=if (10..46).contains(&click_x)&&(27..59).contains(&click_y){Some("Files")}
                else if (56..92).contains(&click_x)&&(27..59).contains(&click_y){Some("Terminal")}
                else if (102..138).contains(&click_x)&&(27..59).contains(&click_y){Some("Settings")}
                else{None};
            if let Some(name)=selection{
                console::fill_rect(8,110,240,8,1);
                console::draw_text_at(8,110,"Selected launcher:",7);
                console::draw_text_at(112,110,name,11);
                crate::serial::write_str("Mouse left-click selected launcher: ");
                crate::serial::write_str(name);
                crate::serial::write_str(" (application launch is not implemented).\\n");
            }
        }
    }
}
fn toggle_pointer(x:usize,y:usize){
    let video=0xA0000 as *mut u8;
    for (dx,dy) in [(0isize,0isize),(1,1),(2,2),(3,3),(4,4),(5,5),(1,0),(2,0),(3,0),(1,2),(2,3),(3,4),(4,5)]{
        let px=x as isize+dx;let py=y as isize+dy;
        if px>=0&&py>=0&&px<320&&py<200{
            let p=unsafe{video.add(py as usize*320+px as usize)};
            let old=unsafe{core::ptr::read_volatile(p)};
            unsafe{core::ptr::write_volatile(p,old^0xff);}
        }
    }
}
