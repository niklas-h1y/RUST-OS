# RUST-OS engineering roadmap

## Milestone 0.1 — First kernel foundation

- [x] Establish a freestanding Rust workspace.
- [x] Define a stable x86_64 kernel entry symbol.
- [x] Add bounded polling diagnostics through the PC COM1 UART.
- [x] Provide a panic handler that reports source location and halts.
- [ ] Add a Rust-native boot stage and a reproducible QEMU boot test.
- [ ] Produce the first bootable ISO.

The current kernel is a foundation, not yet a complete bootable operating
system. Its entry point assumes a boot stage has already established a valid
long-mode CPU state and stack.

## Milestone 0.2 — CPU and memory foundations

- Parse and validate the bootloader memory map.
- Establish a kernel-owned physical page allocator.
- Build and activate kernel virtual memory mappings.
- Install a Global Descriptor Table and Task State Segment.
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
- Every milestone must have reproducible builds and tests.
- A feature is marked complete only after it has been built and tested.
