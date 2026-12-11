#![no_main]
#![no_std]

use uefi::prelude::*;

#[entry]
fn main() -> Status {
    if uefi::helpers::init().is_err() {
        return Status::ABORTED;
    }

    #[cfg(target_pointer_width = "64")]
    let architecture = cstr16!("  [ OK ] 64-bit firmware environment\r\n");
    #[cfg(target_pointer_width = "32")]
    let architecture = cstr16!("  [ OK ] 32-bit firmware environment\r\n");

    let _ = uefi::system::with_stdout(|out| {
        let _ = out.clear();
        let _ = out.set_color(
            uefi::proto::console::text::Color::LightCyan,
            uefi::proto::console::text::Color::Black,
        );
        let _ = out.output_string(cstr16!("\r\n"));
        let _ = out.output_string(cstr16!("  ____  _   _ ____ _____       ___  ____  \r\n"));
        let _ = out.output_string(cstr16!(" |  _ \\| | | / ___|_   _|     / _ \\ / ___| \r\n"));
        let _ = out.output_string(cstr16!(" | |_) | | | \\___ \\| |_____ | | | \\___ \\ \r\n"));
        let _ = out.output_string(cstr16!(" |  _ <| |_| |___) || |_____| | |_| |___) |\r\n"));
        let _ = out.output_string(cstr16!(" |_| \\_\\\\__,_|____/ |_|      \\___/|____/ \r\n"));
        let _ = out.output_string(cstr16!("\r\n"));
        let _ = out.set_color(
            uefi::proto::console::text::Color::White,
            uefi::proto::console::text::Color::Black,
        );
        let _ = out.output_string(cstr16!("  RUST-OS  /  CUSTOM RUST UEFI BOOT MANAGER\r\n"));
        let _ = out.output_string(cstr16!("  ----------------------------------------\r\n\r\n"));
        let _ = out.output_string(cstr16!("  [ OK ] UEFI firmware handoff\r\n"));
        let _ = out.output_string(architecture);
        let _ = out.output_string(cstr16!("  [ OK ] Boot interface initialized\r\n\r\n"));
        let _ = out.set_color(
            uefi::proto::console::text::Color::Yellow,
            uefi::proto::console::text::Color::Black,
        );
        let _ = out.output_string(cstr16!("  [WAIT] Kernel handoff is under development.\r\n\r\n"));
        let _ = out.set_color(
            uefi::proto::console::text::Color::LightGray,
            uefi::proto::console::text::Color::Black,
        );
        let _ = out.output_string(cstr16!("  Original Rust UEFI application.\r\n"));
        let _ = out.output_string(cstr16!("  Reset the machine to leave this screen.\r\n"));
    });

    loop {
        uefi::boot::stall(core::time::Duration::from_millis(250));
    }
}
