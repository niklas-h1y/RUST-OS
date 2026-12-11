#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicU32, Ordering};

const COM1: u16 = 0x3F8;
const VGA_BUFFER: *mut u16 = 0xB8000 as *mut u16;
const VGA_WIDTH: usize = 80;
const VGA_HEIGHT: usize = 25;
const IDT_ENTRIES: usize = 256;
const PIC1_COMMAND: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_COMMAND: u16 = 0xA0;
const PIC2_DATA: u16 = 0xA1;
const PIT_COMMAND: u16 = 0x43;
const PIT_CHANNEL0: u16 = 0x40;
const PIT_HZ: u32 = 100;

static TICKS: AtomicU32 = AtomicU32::new(0);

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

fn vga_clear() {
    // SAFETY: VGA text memory is available at this address on the BIOS display path.
    unsafe {
        for i in 0..(VGA_WIDTH * VGA_HEIGHT) {
            core::ptr::write_volatile(VGA_BUFFER.add(i), 0x0F20);
        }
    }
}

fn vga_write(text: &str, row: usize, column: usize, color: u8) {
    let mut x = column;
    let mut y = row;
    for byte in text.bytes() {
        if byte == b'\n' {
            y += 1;
            x = 0;
            continue;
        }
        if y >= VGA_HEIGHT || x >= VGA_WIDTH { break; }
        let cell = ((color as u16) << 8) | byte as u16;
        // SAFETY: coordinates are checked against the VGA text dimensions.
        unsafe { core::ptr::write_volatile(VGA_BUFFER.add(y * VGA_WIDTH + x), cell); }
        x += 1;
    }
}

fn display(text: &str, row: usize, color: u8) {
    vga_write(text, row, 2, color);
    serial_write(text);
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
    fn isr_28(); fn isr_29(); fn isr_30(); fn isr_31();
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
        for (vector, handler) in handlers.iter().enumerate() {
            core::ptr::write(base.add(vector), IdtEntry::interrupt_gate(*handler));
        }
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
        outb(PIC1_DATA, 0xFC);
        outb(PIC2_DATA, 0xFF);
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
            // Drain the PS/2 data byte for now; the input queue is the next milestone.
            let _scancode = unsafe { inb(0x60) };
            // SAFETY: acknowledge the master PIC keyboard interrupt.
            unsafe { outb(PIC1_COMMAND, 0x20); }
        }
        _ => {
            serial_write("\nRUST-OS CPU exception, vector ");
            serial_byte(b'0' + (vector % 10) as u8);
            serial_write(". System halted.\n");
            vga_write("CPU EXCEPTION - SYSTEM HALTED", 24, 2, 0x4F);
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
pub extern "C" fn _start() -> ! {
    serial_init();
    vga_clear();
    vga_write("RUST-OS | 32-BIT KERNEL", 1, 2, 0x0B);
    vga_write("==============================================", 2, 2, 0x0B);
    display("RUST-OS 32-bit kernel 0.2.0", 4, 0x0F);
    display("Independent i686 kernel entry reached.", 6, 0x0A);
    display("BIOS boot and protected-mode handoff: OK", 8, 0x0A);
    display("VGA text console: OK", 9, 0x0A);

    install_idt();
    serial_write("IDT exception gates: OK\n");
    unsafe {
        remap_pic();
        init_pit();
    }
    serial_write("PIC remapped; PIT configured for 100 Hz.\n");
    // SAFETY: IDT, PIC and timer are ready before enabling maskable interrupts.
    unsafe { core::arch::asm!("sti", options(nomem, nostack)); }

    display("CPU interrupts enabled.", 12, 0x0E);
    let mut timer_reported = false;
    loop {
        if !timer_reported && TICKS.load(Ordering::Relaxed) >= 100 {
            display("PIT timer interrupt: OK (100 ticks)", 14, 0x0A);
            serial_write("Kernel interrupt test passed.\n");
            timer_reported = true;
        }
        // SAFETY: halt until the next hardware interrupt; IF remains enabled.
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)); }
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    serial_write("\nRUST-OS 32-bit kernel panic.\n");
    vga_write("KERNEL PANIC - system halted", 24, 2, 0x4F);
    halt()
}
