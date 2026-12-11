# RUST-OS engineering roadmap

## Milestone 0.1 — Kernel and firmware-entry foundations

- [x] Establish a freestanding Rust workspace.
- [x] Create separate x86_64 and i686 kernel crates.
- [x] Define kernel entry symbols and serial diagnostics.
- [x] Add an 80x25 VGA text console for the legacy PC display path.
- [x] Add polling PS/2 keyboard input and a first command shell (help, about, version, clear, info).
- [x] Provide panic handlers and safe halt loops.
- [x] Build custom Rust UEFI applications for x86_64 and IA32.
- [x] Add separate 64-bit and 32-bit CI workflows.
- [x] Package BIOS and UEFI bootable ISO images in the 64-bit CI workflow.
- [x] Add a two-stage BIOS loader that reads, loads, and jumps to the x86_64 kernel.
- [x] Add a QEMU BIOS boot test that checks the kernel serial startup message.
- [ ] Load the x86_64 kernel from the EFI system partition.
- [ ] Pass a documented boot-information structure and firmware memory map.
- [ ] Add a BIOS memory map handoff and integrate the shared ELF validator.

The x86_64 BIOS path is now intended to reach the kernel shell. The UEFI
applications still display their own boot screen and do not yet start either
kernel. The i686 kernel also remains a separate bring-up track.

## Milestone 0.2 — CPU and memory foundations

- [x] Add i686 IDT gates and assembly exception/IRQ entry stubs (initial implementation; QEMU validation in CI).
- [x] Remap the legacy PIC and configure a 100 Hz PIT timer on i686 (QEMU tick assertion in CI).
- [ ] Validate the IRQ1 PS/2 set-1 keyboard driver and single-producer/single-consumer input queue in QEMU CI.
- [ ] Validate the initial i686 interactive command shell (help, about, version, ticks, clear) in QEMU CI.
- [ ] Parse and validate the firmware/BIOS memory map.
- [ ] Establish a kernel-owned physical page allocator.
- [ ] Build and activate kernel virtual memory mappings.
- [ ] Install a Global Descriptor Table and Task State Segment (x86).
- [ ] Install an Interrupt Descriptor Table and exception handlers.
- [ ] Replace polling keyboard input with IRQ1-driven input on i686 (implementation added; QEMU validation pending).
- [ ] Add a panic screen and structured serial logging.

## Milestone 0.3 — Hardware and core services

- [ ] Discover PCI devices.
- [ ] Add timer and interrupt-controller support.
- [ ] Add a heap allocator and kernel synchronization primitives.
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
  assembly is allowed where required for firmware entry and CPU mode switches.
- No operating-system source code is copied from another project.
- Dependencies must be reviewed and used as libraries, not as substitute OSes.
- Both architecture tracks must have independent reproducible builds.
- A feature is marked complete only after it has been built and tested.
