# RUST-OS engineering roadmap

## Milestone 0.1 — Kernel and firmware-entry foundations

- [x] Establish a freestanding Rust workspace.
- [x] Create separate x86_64 and i686 kernel crates.
- [x] Define kernel entry symbols and serial diagnostics.
- [x] Add an 80x25 VGA text console for the legacy PC display path.
- [x] Add polling PS/2 keyboard input and a first command shell (`help`, `about`, `version`, `clear`, `info`).
- [x] Provide panic handlers and safe halt loops.
- [x] Build custom Rust UEFI applications for x86_64 and IA32.
- [x] Add separate 64-bit and 32-bit CI workflows.
- [x] Package UEFI boot-application ISO images in CI.
- [ ] Load each kernel image from the EFI system partition.
- [ ] Pass a documented boot-information structure and memory map.
- [ ] Transfer control to each kernel and validate under QEMU.

The current ISO images boot the Rust UEFI application and display the RUST-OS
boot screen. They do not yet start either kernel. This distinction is explicit:
the bootloader's kernel-loading and handoff stages are still under development.

## Milestone 0.2 — CPU and memory foundations

- Parse and validate the firmware memory map.
- Establish a kernel-owned physical page allocator.
- Build and activate kernel virtual memory mappings.
- Install a Global Descriptor Table and Task State Segment (x86).
- Install an Interrupt Descriptor Table and exception handlers.
- Add a panic screen and structured serial logging.

## Milestone 0.3 — Hardware and core services

- Discover PCI devices.
- Add timer and interrupt-controller support.
- Add a heap allocator and kernel synchronization primitives.
- Add storage and input drivers.

## Milestone 0.4 — User environment

- Define a native executable format and system-call ABI.
- Add process and thread scheduling.
- Add a filesystem and init process.
- Build a polished native graphical desktop.

## Engineering constraints

- Kernel and boot-stage implementation is Rust-first and no_std.
- No operating-system source code is copied from another project.
- Dependencies must be reviewed and used as libraries, not as substitute OSes.
- Both architecture tracks must have independent reproducible builds.
- A feature is marked complete only after it has been built and tested.
