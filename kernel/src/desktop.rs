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

    draw_file_icon(8,25);
    draw_terminal_icon(92,25);
    draw_settings_icon(176,25);
    console::draw_text_at(25,103,"Files",8);
    console::draw_text_at(104,103,"Terminal",8);
    console::draw_text_at(187,103,"Settings",8);

    console::draw_text_at(7,113,"SYSTEM CONSOLE",7);
    console::fill_rect(4,123,312,54,1);
    console::draw_rect(4,123,312,54,4);

    console::fill_rect(0,180,320,20,15);
    console::fill_rect(6,183,58,14,4);
    console::draw_text_at(15,186,"RUST-OS",9);
    console::draw_text_at(208,186,"KERNEL  |  READY",7);

    crate::serial::write_str("Graphical desktop: VGA mode 13h, 320x200, 75x75 icons.\\n");
}

fn draw_file_icon(x:usize,y:usize) {
    console::fill_rect(x,y,75,75,2);
    console::draw_rect(x,y,75,75,4);
    console::fill_rect(x+15,y+20,45,34,10);
    console::fill_rect(x+18,y+15,22,10,10);
    console::fill_rect(x+18,y+29,39,3,8);
    console::fill_rect(x+18,y+37,32,2,8);
    console::fill_rect(x+18,y+44,25,2,8);
}

fn draw_terminal_icon(x:usize,y:usize) {
    console::fill_rect(x,y,75,75,2);
    console::draw_rect(x,y,75,75,4);
    console::fill_rect(x+13,y+17,49,41,0);
    console::draw_rect(x+13,y+17,49,41,7);
    console::fill_rect(x+14,y+18,47,8,4);
    console::draw_text_at(x+18,y+19,"TERM",8);
    console::draw_text_at(x+20,y+34,">_",11);
    console::fill_rect(x+20,y+48,25,2,6);
}

fn draw_settings_icon(x:usize,y:usize) {
    console::fill_rect(x,y,75,75,2);
    console::draw_rect(x,y,75,75,4);
    let cx=x+37;
    let cy=y+37;
    for angle in 0..8 {
        let (dx,dy)=match angle {
            0=>(0isize,-23isize),1=>(16,-16),2=>(23,0),3=>(16,16),
            4=>(0,23),5=>(-16,16),6=>(-23,0),_=>(-16,-16),
        };
        console::fill_rect((cx as isize+dx-3) as usize,(cy as isize+dy-3) as usize,7,7,12);
    }
    console::draw_circle(cx,cy,17,12);
    console::fill_rect(cx-6,cy-6,13,13,2);
    console::draw_circle(cx,cy,6,8);
}
