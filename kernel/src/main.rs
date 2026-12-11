#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

//! RUST-OS x86_64 kernel and first interactive shell.

mod console;
mod desktop;
mod keyboard;
mod mouse;
mod interrupts;
mod heap;
mod memory;
mod vm;
mod serial;
mod pci;

use core::panic::PanicInfo;
use core::alloc::{GlobalAlloc, Layout};
use rust_os_boot_core::BootInfo;

// Keep the shared process ABI linked into each independent architecture kernel.
const _: u8 = rust_os_process_abi::SYSCALL_VECTOR;

#[global_allocator]
static GLOBAL_ALLOCATOR: heap::PageHeap = heap::PageHeap;

const VERSION: &str = "0.1.0";
const LINE_CAPACITY: usize = 64;
static mut FS_READ_BUFFER: [u8; rust_os_vfs::MAX_FILE_SIZE] = [0; rust_os_vfs::MAX_FILE_SIZE];

fn banner() {
    console::initialize();
    console::write_line("RUST-OS graphical desktop is running.");
    console::write_line("Kernel console ready. Type 'help'.");
    console::write_line("");
}

fn prompt() {
    console::set_color(11);
    console::write_str("rustos");
    console::set_color(8);
    console::write_str("> ");
}

fn filesystem_command(command: &str) -> bool {
    use rust_os_vfs::{FsError, NodeKind, MAX_FILE_SIZE, MAX_NAME};
    let (verb, rest) = match command.split_once(' ') { Some(v) => v, None => (command, "") };
    match verb {
        "ls" => {
            let path = if rest.is_empty() { "/" } else { rest };
            serial::write_str("Filesystem ls: reading directory.\n");
            let mut ordinal = 0usize;
            let mut name = [0u8; MAX_NAME];
            let mut name_len = 0usize;
            let mut kind = NodeKind::File;
            let mut size = 0u16;
            loop {
                match rust_os_vfs::list_entry(path, ordinal, &mut name, &mut name_len, &mut kind, &mut size) {
                    Ok(true) => {
                        let entry_name = core::str::from_utf8(&name[..name_len]).unwrap_or("");
                        console::write_str(if kind == NodeKind::Directory { "[DIR] " } else { "[FILE] " });
                        console::write_line(entry_name);
                        serial::write_str("FS entry: "); serial::write_str(entry_name); serial::write_str("\n");
                        ordinal += 1;
                    }
                    Ok(false) => {
                        serial::write_str("Filesystem ls: directory read complete.\n");
                        console::write_line(path);
                        break;
                    }
                    Err(_) => {
                        console::write_line("Filesystem: cannot list that directory.");
                        break;
                    }
                }
            }
        }
        "mkdir" if !rest.is_empty() => {
            console::write_line(if rust_os_vfs::mkdir(rest).is_ok() { "Directory created." } else { "Filesystem: mkdir failed." });
        }
        "touch" if !rest.is_empty() => {
            console::write_line(if rust_os_vfs::write_file(rest, b"").is_ok() { "File created." } else { "Filesystem: touch failed." });
        }
        "write" if !rest.is_empty() => {
            if let Some((path, data)) = rest.split_once(' ') {
                console::write_line(if rust_os_vfs::write_file(path, data.as_bytes()).is_ok() { "File written." } else { "Filesystem: write failed." });
            } else { console::write_line("Usage: write /path text"); }
        }
        "cat" if !rest.is_empty() => {
            let data = unsafe { &mut *core::ptr::addr_of_mut!(FS_READ_BUFFER) };
            match rust_os_vfs::read_file(rest, data) {
                Ok(len) => match core::str::from_utf8(&data[..len]) {
                    Ok(text) => console::write_line(text),
                    Err(_) => console::write_line("File is not UTF-8 text."),
                },
                Err(FsError::NotFound) => console::write_line("File not found."),
                Err(_) => console::write_line("Filesystem: cannot read that file."),
            }
        }
        "rm" if !rest.is_empty() => {
            console::write_line(if rust_os_vfs::remove(rest).is_ok() { "Removed." } else { "Filesystem: remove failed." });
        }
        _ => return false,
    }
    true
}

fn execute(line:&[u8]) {
    let command=core::str::from_utf8(line).unwrap_or("");
    if !command.is_empty() { serial::write_str("Shell command: "); serial::write_str(command); serial::write_str("\n"); }
    if filesystem_command(command) { return; }
    match command {
        ""=>{},
        "help"=>{
            console::write_line("Available commands:");
            console::write_line("  help     Show this command list");
            console::write_line("  about    About this operating system");
            console::write_line("  version  Show kernel version");
            console::write_line("  clear    Clear the display");
            console::write_line("  info     Show current kernel features");
            console::write_line("  memory   Show physical memory allocator status");
            console::write_line("  ticks    Show timer interrupt count");
            console::write_line("  layout   Show keyboard layout");
            console::write_line("  layout us|de  Select US English or German layout");
            console::write_line("  apps     Show the application directory layout");
            console::write_line("  ls [path]  List directory contents");
            console::write_line("  mkdir path | touch path | write path text | cat path | rm path");
        },
        "about"=>{
            console::write_line("RUST-OS is an original operating system written in Rust.");
            console::write_line("A small kernel is being built from the hardware boundary up.");
        },
        "version"=>{console::write_str("RUST-OS kernel ");console::write_line(VERSION);},
        "clear"=>console::clear(),
        "apps"=>{
            console::write_line("Application directories:");
            console::write_line(rust_os_app_model::PROGRAMS_DIR);
            console::write_line(rust_os_app_model::DESKTOP_DIR);
            console::write_line(rust_os_app_model::DOWNLOADS_DIR);
            serial::write_str("Application directories: ");
            serial::write_str(rust_os_app_model::PROGRAMS_DIR); serial::write_str(" ");
            serial::write_str(rust_os_app_model::DESKTOP_DIR); serial::write_str(" ");
            serial::write_str(rust_os_app_model::DOWNLOADS_DIR); serial::write_str("\\n");
        },
        "layout"=>{console::write_str("Keyboard layout: ");console::write_line(keyboard::layout_name());},
        "layout us"=>{keyboard::set_layout(false);console::write_line("Keyboard layout set to US English.");},
        "layout de"=>{keyboard::set_layout(true);console::write_line("Keyboard layout set to German (ASCII transliteration).");},
        "info"=>{
            console::write_line("Architecture: x86_64");
            console::write_line("Execution: freestanding, no_std, ring 0");
            console::write_line("Console: VGA graphics mode 13h (320x200, 8-bit)");
            console::write_line("Input: IRQ1 PS/2 set-1 keyboard queue");
            console::write_line("Boot info: versioned BIOS E820 handoff");
            console::write_line("Memory: Rust physical page bitmap allocator");
            console::write_line("CPU: kernel GDT, TSS and double-fault IST stack");
            console::write_line("Interrupts: IDT, PIC and 100 Hz PIT");
            console::write_line("Heap: contiguous multi-page allocation; small objects are page-backed");
            console::write_line("Hardware: PCI configuration-space discovery");
        },
        "ticks"=>{
            console::write_str("Timer ticks: ");
            console::write_u32(interrupts::ticks() as u32);
            console::write_line("");
        },
        "memory"=>{
            console::write_str("Managed physical pages: ");
            console::write_u32(memory::total_managed_pages() as u32);
            console::write_line("");
            console::write_str("Free physical pages: ");
            console::write_u32(memory::free_page_count() as u32);
            console::write_line("");
            console::write_str("Free memory (KiB): ");
            console::write_u32((memory::free_page_count()*4) as u32);
            console::write_line("");
        },
        _=>{
            console::write_str("Unknown command: ");
            console::write_line(command);
            console::write_line("Type 'help' for available commands.");
        }
    }
}

fn shell()->! {
    let mut line=[0u8;LINE_CAPACITY];
    let mut length=0usize;
    prompt();
    serial::write_str("Interactive shell ready.\n");
    loop {
        desktop::poll_mouse();
        if let Some(byte)=keyboard::read_char() {
            match byte {
                b'\n'=>{
                    console::write_byte(b'\n');
                    execute(&line[..length]);
                    line=[0;LINE_CAPACITY];
                    length=0;
                    prompt();
                },
                0x08=>{
                    if length>0 {length-=1;line[length]=0;console::write_str("\x08 \x08");}
                },
                0x20..=0x7e if length<LINE_CAPACITY=>{
                    line[length]=byte;length+=1;console::write_byte(byte);
                },
                _=>{},
            }
        } else {
            unsafe { core::arch::asm!("hlt",options(nomem,nostack)); }
        }
    }
}

#[no_mangle]
pub extern "C" fn _start(boot_info_address:u64)->! {
    // Establish the floating-point/SSE execution state before Rust code can
    // reach compiler-generated SSE instructions (including write_bytes).
    unsafe {
        core::arch::asm!(
            "mov rax, cr0",
            "and rax, -13", // Clear CR0.EM and CR0.TS.
            "or rax, 0x2",  // Set CR0.MP.
            "mov cr0, rax",
            "mov rax, cr4",
            "or rax, 0x600", // CR4.OSFXSR | CR4.OSXMMEXCPT.
            "mov cr4, rax",
            "fninit",
            lateout("rax") _,
            options(nostack)
        );
    }

    // Install GDT/TSS and all CPU exception gates before allocator and VM
    // stress tests. initialize() deliberately leaves IF clear.
    interrupts::initialize();
    serial::initialize();
    serial::write_str("\nRUST-OS | kernel ");
    serial::write_str(VERSION);
    serial::write_str("\nKernel entry reached. Starting memory initialization.\n");
    let boot_info=boot_info_address as *const BootInfo;
    // SAFETY: BIOS passes a fixed boot-info address in RDI and identity-maps the first GiB.
    match unsafe{memory::initialize(boot_info)} {
        Ok(())=>serial::write_str("BIOS E820 map accepted; physical allocator online.\n"),
        Err(_)=>{
            serial::write_str("FATAL: BIOS memory map missing or invalid.\n");
            loop{unsafe{core::arch::asm!("cli; hlt",options(nomem,nostack));}}
        }
    }

    if rust_os_vfs::initialize().is_err() {
        serial::write_str("FATAL: RAM filesystem initialization failed.\\n");
        loop { unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); } }
    }
    serial::write_str("RAM filesystem mounted; default directories created.\\n");
    let mut fs_probe = [0u8; rust_os_vfs::MAX_NAME];
    let mut fs_probe_len = 0usize;
    let mut fs_probe_kind = rust_os_vfs::NodeKind::File;
    let mut fs_probe_size = 0u16;
    match rust_os_vfs::list_entry("/", 0, &mut fs_probe, &mut fs_probe_len, &mut fs_probe_kind, &mut fs_probe_size) {
        Ok(true) => {
            serial::write_str("RAM filesystem root listing smoke test: ");
            if let Ok(name) = core::str::from_utf8(&fs_probe[..fs_probe_len]) { serial::write_str(name); }
            serial::write_str("\n");
        }
        _ => {
            serial::write_str("FATAL: RAM filesystem root listing failed.\n");
            loop { unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); } }
        }
    }

    let layout=Layout::from_size_align(8192,8).unwrap();
    let test=unsafe{GLOBAL_ALLOCATOR.alloc(layout)};
    if test.is_null() {
        serial::write_str("FATAL: page-backed heap smoke test failed.\n");
        loop{unsafe{core::arch::asm!("cli; hlt",options(nomem,nostack));}}
    }
    unsafe{GLOBAL_ALLOCATOR.dealloc(test,layout);}
    serial::write_str("Multi-page heap allocation test: OK\n");
    if !unsafe { heap::run_stress_tests(&GLOBAL_ALLOCATOR) } {
        serial::write_str("FATAL: slab/heap allocator stress tests failed.\n");
        loop { unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); } }
    }
    serial::write_str("Slab allocator alignment/exhaustion/reuse/invalid-free tests: OK\n");
    if !unsafe { vm::run_stress_test() } {
        serial::write_str("FATAL: x86_64 virtual-memory mapping test failed.\n");
        loop { unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); } }
    }
    serial::write_str("x86_64 page mapping, owned frames and page-table reclamation: OK\n");
    if let Some(run)=memory::allocate_pages(3) {
        if !memory::free_pages(run,3) || memory::free_pages(run,3) {
            serial::write_str("FATAL: physical page ownership test failed.\n");
            loop{unsafe{core::arch::asm!("cli; hlt",options(nomem,nostack));}}
        }
        serial::write_str("Physical page ownership/double-free test: OK\n");
    } else {
        serial::write_str("FATAL: contiguous physical allocation test failed.\n");
        loop{unsafe{core::arch::asm!("cli; hlt",options(nomem,nostack));}}
    }
    let _=pci::discover();

    serial::write_str("x86_64 GDT/TSS, IDT, PIC and 100 Hz PIT online.\n");
    serial::write_str("PS/2 keyboard IRQ1 enabled.\n");
    interrupts::enable();
    while interrupts::ticks()==0 {
        unsafe{core::arch::asm!("hlt",options(nomem,nostack));}
    }
    serial::write_str("PIT timer interrupt: OK\n");
    banner();
    shell()
}

struct SerialWriter;
impl core::fmt::Write for SerialWriter {
    fn write_str(&mut self,text:&str)->core::fmt::Result {serial::write_str(text);Ok(())}
}


#[panic_handler]
fn panic(info:&PanicInfo<'_>)->! {
    serial::log_error("RUST-OS kernel panic");
    serial::write_str("\n*** RUST-OS KERNEL PANIC ***\n");
    let _=core::fmt::write(&mut SerialWriter,format_args!("Panic: {}\n",info.message()));
    console::set_color(13);
    console::write_line("");
    console::clear();
    console::set_color(13);
    console::write_line("*** RUST-OS KERNEL PANIC ***");
    console::write_line("System halted. Details are available on serial COM1.");
    if let Some(location)=info.location() {
        serial::write_str("Source: ");
        serial::write_str(location.file());
        serial::write_str(":");
        serial::write_u32(location.line());
        serial::write_str("\n");
        console::write_str("Source: ");
        console::write_line(location.file());
    }
    loop{unsafe{core::arch::asm!("cli; hlt",options(nomem,nostack));}}
}
