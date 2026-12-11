//! x86_64 legacy interrupt foundation: GDT/TSS, IDT, PIC, PIT and IRQ dispatch.
//! Rust owns descriptor construction and dispatch; assembly is only the CPU
//! register-save/restore and iretq boundary.

use core::sync::atomic::{AtomicU64, Ordering};

const IDT_LEN: usize = 256;
const PIC1_CMD: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD: u16 = 0xa0;
const PIC2_DATA: u16 = 0xa1;
const PIT_CMD: u16 = 0x43;
const PIT_CH0: u16 = 0x40;
static TICKS: AtomicU64 = AtomicU64::new(0);

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    low: u16, selector: u16, ist: u8, flags: u8,
    mid: u16, high: u32, reserved: u32,
}
impl IdtEntry {
    const MISSING: Self = Self { low:0, selector:0, ist:0, flags:0, mid:0, high:0, reserved:0 };
    fn gate(handler: usize, ist: u8) -> Self {
        Self { low:handler as u16, selector:0x08, ist:ist & 7, flags:0x8e,
            mid:(handler >> 16) as u16, high:(handler >> 32) as u32, reserved:0 }
    }
}
#[repr(C, packed)]
struct Idtr { limit:u16, base:u64 }
#[repr(C, packed)]
struct Gdtr { limit:u16, base:u64 }
#[repr(C, packed)]
struct TaskStateSegment {
    reserved0:u32, rsp:[u64;3], reserved1:u64, ist:[u64;7],
    reserved2:u64, reserved3:u16, iomap_base:u16,
}
#[repr(C, align(16))]
struct Stack([u8;4096]);
#[repr(C, align(16))]
struct TssStorage(TaskStateSegment);

static mut GDT:[u64;5]=[0;5];
static mut TSS:TssStorage=TssStorage(TaskStateSegment {
    reserved0:0, rsp:[0;3], reserved1:0, ist:[0;7],
    reserved2:0, reserved3:0, iomap_base:104,
});
static mut RING0_STACK:Stack=Stack([0;4096]);
static mut DOUBLE_FAULT_STACK:Stack=Stack([0;4096]);
static mut IDT:[IdtEntry;IDT_LEN]=[IdtEntry::MISSING;IDT_LEN];

#[repr(C)]
struct InterruptFrame { _regs:[u64;15], vector:u64, error:u64, rip:u64, cs:u64, rflags:u64 }

extern "C" {
    fn isr_default();
    fn isr_0(); fn isr_1(); fn isr_2(); fn isr_3(); fn isr_4(); fn isr_5();
    fn isr_6(); fn isr_7(); fn isr_8(); fn isr_9(); fn isr_10(); fn isr_11();
    fn isr_12(); fn isr_13(); fn isr_14(); fn isr_15(); fn isr_16(); fn isr_17();
    fn isr_18(); fn isr_19(); fn isr_20(); fn isr_21(); fn isr_22(); fn isr_23();
    fn isr_24(); fn isr_25(); fn isr_26(); fn isr_27(); fn isr_28(); fn isr_29();
    fn isr_30(); fn isr_31(); fn irq_timer(); fn irq_keyboard(); fn irq_mouse();
}

#[inline]
unsafe fn outb(port:u16, value:u8) {
    unsafe { core::arch::asm!("out dx, al", in("dx")port, in("al")value, options(nomem,nostack,preserves_flags)); }
}
#[inline]
unsafe fn inb(port:u16)->u8 {
    let value:u8;
    unsafe { core::arch::asm!("in al, dx", in("dx")port, out("al")value, options(nomem,nostack,preserves_flags)); }
    value
}

unsafe fn install_gdt() {
    let ring0_top = unsafe { core::ptr::addr_of!(RING0_STACK.0) as u64 + 4096 };
    let double_fault_top = unsafe { core::ptr::addr_of!(DOUBLE_FAULT_STACK.0) as u64 + 4096 };
    let tss = TaskStateSegment {
        reserved0:0, rsp:[ring0_top,0,0], reserved1:0,
        ist:[double_fault_top,0,0,0,0,0,0], reserved2:0,
        reserved3:0, iomap_base:core::mem::size_of::<TaskStateSegment>() as u16,
    };
    unsafe { core::ptr::addr_of_mut!(TSS.0).write(tss); }
    let base = unsafe { core::ptr::addr_of!(TSS.0) as u64 };
    let limit = (core::mem::size_of::<TaskStateSegment>() - 1) as u64;
    let tss_low = (limit & 0xffff)
        | ((base & 0x00ff_ffff) << 16)
        | (0x89u64 << 40)
        | ((limit & 0x000f_0000) << 32)
        | ((base & 0xff00_0000) << 32);
    let gdt = unsafe { core::ptr::addr_of_mut!(GDT).cast::<u64>() };
    unsafe {
        gdt.add(0).write(0);
        gdt.add(1).write(0x00af_9a00_0000_ffff);
        gdt.add(2).write(0x00cf_9200_0000_ffff);
        gdt.add(3).write(tss_low);
        gdt.add(4).write(base >> 32);
    }
    let descriptor = Gdtr { limit:(5 * 8 - 1) as u16, base:gdt as u64 };
    unsafe {
        core::arch::asm!(
            "lgdt [{gdtr}]",
            "push 0x08",
            "lea rax, [rip + 2f]",
            "push rax",
            "retfq",
            "2:",
            "mov ax, 0x10",
            "mov ds, ax",
            "mov es, ax",
            "mov ss, ax",
            "mov ax, 0x18",
            "ltr ax",
            gdtr=in(reg) &descriptor,
            lateout("rax") _,
        );
    }
}

pub fn initialize() {
    // SAFETY: BIOS enters with IF clear. Install GDT/TSS before IDT and STI.
    unsafe { install_gdt(); }
    let handlers:[usize;34] = [
        isr_0 as *const () as usize,isr_1 as *const () as usize,isr_2 as *const () as usize,isr_3 as *const () as usize,
        isr_4 as *const () as usize,isr_5 as *const () as usize,isr_6 as *const () as usize,isr_7 as *const () as usize,
        isr_8 as *const () as usize,isr_9 as *const () as usize,isr_10 as *const () as usize,isr_11 as *const () as usize,
        isr_12 as *const () as usize,isr_13 as *const () as usize,isr_14 as *const () as usize,isr_15 as *const () as usize,
        isr_16 as *const () as usize,isr_17 as *const () as usize,isr_18 as *const () as usize,isr_19 as *const () as usize,
        isr_20 as *const () as usize,isr_21 as *const () as usize,isr_22 as *const () as usize,isr_23 as *const () as usize,
        isr_24 as *const () as usize,isr_25 as *const () as usize,isr_26 as *const () as usize,isr_27 as *const () as usize,
        isr_28 as *const () as usize,isr_29 as *const () as usize,isr_30 as *const () as usize,isr_31 as *const () as usize,
        irq_timer as *const () as usize,irq_keyboard as *const () as usize,
    ];
    // SAFETY: static IDT is populated before LIDT; CPU interrupts remain off.
    unsafe {
        let table = core::ptr::addr_of_mut!(IDT) as *mut IdtEntry;
        for i in 0..IDT_LEN { table.add(i).write(IdtEntry::gate(isr_default as *const () as usize,0)); }
        for (i,handler) in handlers.iter().enumerate() { table.add(i).write(IdtEntry::gate(*handler,if i==8 {1} else {0})); }
        table.add(44).write(IdtEntry::gate(irq_mouse as *const () as usize,0));
        let idtr = Idtr { limit:(core::mem::size_of::<IdtEntry>()*IDT_LEN-1) as u16, base:table as u64 };
        core::arch::asm!("lidt [{}]", in(reg)&idtr, options(readonly,nostack,preserves_flags));

        let _ = inb(PIC1_DATA);
        let _ = inb(PIC2_DATA);
        outb(PIC1_CMD,0x11); outb(PIC2_CMD,0x11);
        outb(PIC1_DATA,0x20); outb(PIC2_DATA,0x28);
        outb(PIC1_DATA,0x04); outb(PIC2_DATA,0x02);
        outb(PIC1_DATA,0x01); outb(PIC2_DATA,0x01);
        outb(PIC1_DATA,0xf8); outb(PIC2_DATA,0xef);
        let divisor=1_193_182u32/100;
        outb(PIT_CMD,0x36); outb(PIT_CH0,divisor as u8); outb(PIT_CH0,(divisor>>8) as u8);
        // Enable the first PS/2 port and its IRQ in the controller command
        // byte, then explicitly enable keyboard scanning (F4).
        for _ in 0..100_000 { if inb(0x64)&2==0 { break; } }
        outb(0x64,0x20); // Read controller configuration byte.
        for _ in 0..100_000 { if inb(0x64)&1!=0 { break; } }
        let config=inb(0x60);
        let config=(config|0x03)&!0x10; // IRQ1 on, first-port clock enabled.
        for _ in 0..100_000 { if inb(0x64)&2==0 { break; } }
        outb(0x64,0x60);
        for _ in 0..100_000 { if inb(0x64)&2==0 { break; } }
        outb(0x60,config);
        for _ in 0..100_000 { if inb(0x64)&2==0 { break; } }
        outb(0x64,0xae); // Enable first PS/2 port.
        for _ in 0..100_000 { if inb(0x64)&2==0 { break; } }
        outb(0x60,0xf4); // Enable keyboard scanning.
        for _ in 0..100_000 { if inb(0x64)&1!=0 { let response=inb(0x60); if response==0xfa { break; } } }
        crate::mouse::initialize();
    }
}

/// Enable maskable interrupts only after early memory/VM initialization and
/// diagnostics have completed.
pub fn enable() {
    unsafe { core::arch::asm!("sti", options(nomem,nostack)); }
}

pub fn ticks()->u64 { TICKS.load(Ordering::Relaxed) }

fn write_exception_register(name: &str, value: u64) {
    crate::serial::write_str("  ");
    crate::serial::write_str(name);
    crate::serial::write_str("=0x");
    crate::serial::write_hex_u64(value);
    crate::serial::write_str("\n");
}

/// The assembly stub pushes registers in this order; the stack therefore
/// presents them in reverse order at the start of InterruptFrame._regs.
fn log_exception(frame: &InterruptFrame) {
    crate::serial::write_str("\n[FATAL] CPU exception vector ");
    crate::serial::write_u32(frame.vector as u32);
    crate::serial::write_str(" error=0x");
    crate::serial::write_hex_u64(frame.error);
    crate::serial::write_str("\n");
    crate::serial::write_str("  RIP=0x");
    crate::serial::write_hex_u64(frame.rip);
    crate::serial::write_str(" CS=0x");
    crate::serial::write_hex_u64(frame.cs);
    crate::serial::write_str(" RFLAGS=0x");
    crate::serial::write_hex_u64(frame.rflags);
    crate::serial::write_str("\n");

    let r = &frame._regs;
    write_exception_register("R15", r[0]);
    write_exception_register("R14", r[1]);
    write_exception_register("R13", r[2]);
    write_exception_register("R12", r[3]);
    write_exception_register("R11", r[4]);
    write_exception_register("R10", r[5]);
    write_exception_register("R9", r[6]);
    write_exception_register("R8", r[7]);
    write_exception_register("RDI", r[8]);
    write_exception_register("RSI", r[9]);
    write_exception_register("RBP", r[10]);
    write_exception_register("RDX", r[11]);
    write_exception_register("RCX", r[12]);
    write_exception_register("RBX", r[13]);
    write_exception_register("RAX", r[14]);

    if frame.vector == 14 {
        let cr2: u64;
        unsafe { core::arch::asm!("mov {}, cr2", out(reg) cr2, options(nomem,nostack,preserves_flags)); }
        write_exception_register("CR2", cr2);
    }
}

#[no_mangle]
pub extern "C" fn rust_interrupt_dispatch(frame:*const InterruptFrame) {
    // SAFETY: common ISR stub passes a pointer to its saved register frame.
    let vector=unsafe{(*frame).vector};
    match vector {
        32 => { TICKS.fetch_add(1,Ordering::Relaxed); unsafe{outb(PIC1_CMD,0x20);} }
        33 => { let code=unsafe{inb(0x60)}; crate::keyboard::handle_scancode(code); unsafe{outb(PIC1_CMD,0x20);} }
        44 => { let byte=unsafe{inb(0x60)}; crate::mouse::handle_byte(byte); unsafe{outb(PIC2_CMD,0x20);outb(PIC1_CMD,0x20);} }
        _ => {
            let exception_frame = unsafe { &*frame };
            log_exception(exception_frame);
            unsafe{core::arch::asm!("cli",options(nomem,nostack));}
            loop{unsafe{core::arch::asm!("hlt",options(nomem,nostack));}}
        }
    }
}

core::arch::global_asm!(r#"
    .intel_syntax noprefix
    .macro ISR_NOERR n
      .global isr_\n
      isr_\n: push 0; push \n; jmp isr_common
    .endm
    .macro ISR_ERR n
      .global isr_\n
      isr_\n: push \n; jmp isr_common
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
    .global irq_timer
    irq_timer: push 0; push 32; jmp isr_common
    .global irq_keyboard
    irq_keyboard: push 0; push 33; jmp isr_common
    .global irq_mouse
    irq_mouse: push 0; push 44; jmp isr_common
    .global isr_default
    isr_default: push 0; push 255; jmp isr_common
    .global isr_common
    isr_common:
      cld
      push rax; push rbx; push rcx; push rdx; push rbp; push rsi; push rdi
      push r8; push r9; push r10; push r11; push r12; push r13; push r14; push r15
      mov rax, rsp
      and rsp, -16
      sub rsp, 16
      mov [rsp], rax
      mov rdi, rax
      call rust_interrupt_dispatch
      mov rsp, [rsp]
      pop r15; pop r14; pop r13; pop r12; pop r11; pop r10; pop r9; pop r8
      pop rdi; pop rsi; pop rbp; pop rdx; pop rcx; pop rbx; pop rax
      add rsp, 16
      iretq
"#);
