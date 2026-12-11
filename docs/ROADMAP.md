# RUST-OS engineering roadmap

## Milestone 0.1 — Kernel and firmware-entry foundations

- [x] Establish a freestanding Rust workspace.
- [x] Create separate x86_64 and i686 kernel crates.
- [x] Define kernel entry symbols and serial diagnostics.
- [x] Add an 80x25 VGA text console for the legacy PC display path.
- [x] Add polling PS/2 keyboard input and a first command shell.
- [x] Provide panic handlers and safe halt loops.
- [x] Build custom Rust UEFI applications for x86_64 and IA32.
- [x] Add separate 64-bit and 32-bit CI workflows.
- [x] Package BIOS and UEFI bootable ISO images in the 64-bit CI workflow.
- [x] Add a two-stage BIOS loader that reads, loads, and jumps to the x86_64 kernel.
- [x] Add a QEMU BIOS boot test that checks the kernel serial startup message.
- [ ] Load the x86_64 kernel from the EFI system partition.
- [x] Define a versioned BIOS boot-information structure.
- [x] Collect and hand off the BIOS E820 memory map to the x86_64 kernel.
- [ ] Integrate the shared Rust ELF validator into the BIOS loader.

## Milestone 0.2 — CPU and memory foundations

- [x] Add i686 IDT gates and assembly exception/IRQ entry stubs.
- [x] Remap the legacy PIC and configure a 100 Hz PIT timer on i686.
- [x] Validate the IRQ1 PS/2 set-1 keyboard driver and input queue in QEMU CI.
- [x] Validate the initial i686 interactive command shell in QEMU CI.
- [x] Parse and validate the BIOS memory-map handoff in the x86_64 kernel.
- [x] Establish an x86_64 kernel-owned physical page bitmap allocator.
- [ ] Build and activate general kernel virtual-memory mappings.
- [ ] Install an x86_64 Global Descriptor Table and Task State Segment.
- [ ] Install an x86_64 Interrupt Descriptor Table and exception handlers.
- [x] Add x86_64 timer and legacy PIC interrupt-controller support.
- [x] Add a page-backed kernel global allocator (one physical page per allocation).
- [ ] Add interrupt-safe synchronization and a reclaiming sub-page allocator.
- [x] Add serial panic diagnostics and CPU exception reporting.
- [ ] Add a dedicated VGA panic screen and structured log levels.

The first x86_64 allocator manages page frames below 1 GiB, matching the
current identity map. The global allocator currently dedicates one physical
page to each allocation (up to 4 KiB); sub-page and multi-page allocation,
interrupt-safe ownership, and a dedicated GDT/TSS remain open Phase 1 work.
The i686 and UEFI tracks remain separate architecture/firmware tracks.

## Milestone 0.3 — Hardware and core services

- [ ] Discover PCI devices.
- [ ] Add storage and input drivers.

## Milestone 0.4 — User environment

- [ ] Define a native executable format and system-call ABI.
- [ ] Add process and thread scheduling.
- [ ] Add a filesystem and init process.
- [ ] Build a polished native graphical desktop.

## Milestone 0.5 — Graphical desktop

- [ ] Pass a framebuffer description from firmware/bootloader to the kernel.
- [ ] Add a graphics-mode framebuffer driver and 2D drawing primitives.
- [ ] Add bitmap/font rendering, a mouse cursor and pointer input.
- [ ] Build a window manager and compositing desktop shell.
- [ ] Create the home screen, taskbar, launcher and desktop icons.
- [ ] Add a native app lifecycle and first-party desktop applications.

The visual target is a clean, modern desktop with a wallpaper, centered taskbar,
rounded application windows and a consistent icon system. The desktop is a
planned product milestone, not something the current text-mode kernel provides.

## Engineering constraints

- Kernel and boot-stage implementation is Rust-first and no_std; minimal
  assembly is allowed only where firmware entry and CPU mode switches require it.
- No operating-system source code or files are copied from another repository.
- Dependencies must be reviewed and used as libraries, not as substitute OSes.
- Both architecture tracks must have independent reproducible builds.
- A feature is marked complete only after it has been built and tested.
