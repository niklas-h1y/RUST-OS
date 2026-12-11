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
- [x] Add a QEMU BIOS boot test that checks kernel startup and shell readiness.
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
- [x] Install an x86_64 kernel GDT and TSS with a dedicated double-fault IST stack.
- [x] Install an x86_64 IDT and exception entry/dispatch path.
- [x] Add x86_64 timer and legacy PIC interrupt-controller support.
- [x] Replace x86_64 polling keyboard input with an IRQ-fed queue.
- [x] Add a page-backed kernel global allocator and boot-time allocation/deallocation smoke test.
- [x] Add serial panic diagnostics and a VGA panic banner.
- [x] Add contiguous multi-page allocation and allocation-ownership/double-free checks.
- [ ] Add a reclaiming sub-page allocator and interrupt-safe allocator synchronization.
- [x] Add automated x86_64 QEMU keyboard-scancode injection tests; i686 also tests injected shell input.
- [ ] Add general kernel virtual-memory mappings and page-table ownership.
- [x] Add Rust PCI configuration-space discovery to both x86_64 and i686 kernels.

The x86_64 physical allocator manages page frames below 1 GiB, matching the
current BIOS identity map. It supports contiguous page runs and records
allocator ownership; the global allocator supports multi-page requests. Small
allocations still consume a whole page. The kernel remains single-core and
ring-0; interrupt-safe synchronization, sub-page allocation, and general
virtual memory are subsequent hardening work.

## Milestone 0.3 — Hardware and core services

- [ ] Discover PCI devices.
- [ ] Add storage and input drivers.
- [ ] Add a filesystem and persistent configuration.

## Milestone 0.4 — User environment

- [ ] Define a native executable format and system-call ABI.
- [ ] Add process and thread scheduling.
- [ ] Add user-mode isolation and an init process.
- [ ] Add a native app lifecycle and package manager.

## Milestone 0.5 — First bootable graphical desktop (x86_64 first)

This milestone is intentionally pulled forward. It does not wait for user-mode
processes, storage or a filesystem: the first real desktop is a kernel-space
graphical shell, while those systems continue in parallel.

- [ ] Pass a validated graphics framebuffer description from the BIOS boot path.
- [ ] Add Rust framebuffer primitives, clipping and pixel-format handling.
- [ ] Render an original desktop background, taskbar and system status area.
- [ ] Render a fixed desktop icon grid with **75 × 75 px default icons**.
- [ ] Add keyboard navigation and a working launcher.
- [ ] Keep a keyboard-accessible route to the diagnostic shell.
- [ ] Boot the graphical desktop in QEMU and validate it in CI.

## Milestone 0.6 — Interactive desktop and native apps

A more usable kernel-rendered desktop prototype now exists independently in
both kernel tracks: single-click launcher panels, selectable file rows,
appearance settings, a save-under software pointer, title-bar dragging, and
close/minimize/maximize controls. The terminal is rendered inside its window
and typing at the desktop opens it for keyboard-only recovery. This remains a
single-window demonstration manager, not a completed desktop environment.

- [x] Add basic mouse input, cursor rendering and movable demonstration windows.
- [ ] Add multiple simultaneous windows, focus/z-order and taskbar restoration.
- [ ] Add lightweight window composition and desktop settings.
- [ ] Add the native process/app lifecycle and connect apps to kernel services.
- [ ] Build Explorer, Terminal, Settings and Rust Installer as native Rust apps.
- [ ] Add persistent files/configuration and native package management.
- [ ] Port the validated graphical desktop to i686.

The visual target is a clean, modern desktop with an original wallpaper,
centered taskbar, 75 × 75 icons, rounded application windows and a consistent
icon system. The first milestone is a real bootable graphical screen; full
windowing and standalone applications are subsequent milestones.

## Engineering constraints

- Kernel and boot-stage implementation is Rust-first and no_std; minimal
  assembly is allowed only where firmware entry and CPU mode switches require it.
- No operating-system source code or files are copied from another repository.
- Dependencies must be reviewed and used as libraries, not as substitute OSes.
- Both architecture tracks must have independent reproducible builds.
- A feature is marked complete only after it has been built and tested.
