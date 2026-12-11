# RUST-OS

An original operating system written in Rust, designed to boot independently on x86_64 hardware and virtual machines.

## Project rules

- System implementation is written in Rust. Kernel and system components use `no_std` where appropriate.
- No copying or vendoring source code from other operating systems.
- All project-specific implementation is developed for RUST-OS.
- Changes are committed directly to `main`.

## What "100% Rust" means

RUST-OS aims to implement its boot path, kernel, memory management, interrupt handling, drivers, storage, filesystem, process model, shell, and user interface in Rust. The CPU, platform firmware (BIOS/UEFI), and hardware remain external dependencies. Build and image-generation tools may invoke standard host utilities where unavoidable; those tools are not part of the installed operating system.

## Architecture roadmap

1. **Boot foundation** — establish a reproducible x86_64 boot path and a minimal Rust kernel.
2. **Kernel foundation** — serial/debug output, panic handling, CPU setup, and memory map inspection.
3. **Hardware foundations** — physical and virtual memory management, interrupts, timers, and basic device drivers.
4. **Core services** — allocator, storage abstractions, an original filesystem, and a scheduler.
5. **User environment** — system calls, processes, terminal, shell, and eventually a graphical interface.
6. **Distribution** — reproducible bootable ISO images and virtual-machine testing.

## Current status

This repository is at project initialization. No bootable image or functioning kernel is claimed yet. Each milestone will be implemented and tested before being marked complete.

## Development principles

- Prefer small, reviewable milestones over pretending a large feature already works.
- Keep unsafe Rust isolated, documented, and justified.
- Do not claim hardware support without testing it.
- Keep the source original; dependencies may be used as libraries, but code from other operating systems must not be copied.

## Initial target

The first target is x86_64 in QEMU, followed by a bootable ISO suitable for other virtual machines and compatible hardware.