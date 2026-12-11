# RUST-OS development plan

This is the project execution checklist. A box is checked only after the
implementation is committed and its build or test has passed. The BIOS ISO
boot path is the protected baseline for every milestone.

## Phase 1 — Stable x86_64 kernel foundation

### Boot and physical memory
- [x] Define a versioned Rust boot-information ABI.
- [x] Collect BIOS E820 memory regions and pass them to the kernel.
- [x] Validate the boot-information block and memory-map bounds in Rust.
- [x] Initialize a physical page bitmap allocator for the identity-mapped first GiB.
- [x] Reserve low memory and the loaded kernel image.
- [x] Expose physical-memory statistics to the shell.

### CPU exceptions and interrupts
- [x] Build an x86_64 IDT in Rust and load it with LIDT.
- [x] Add minimal assembly interrupt entry/return stubs; keep dispatch in Rust.
- [x] Install handlers for CPU exception vectors.
- [x] Remap the legacy PIC and enable timer and keyboard IRQs.
- [x] Configure the PIT at 100 Hz and expose a tick counter.
- [x] Replace polling keyboard input with an IRQ-fed set-1 input queue.
- [ ] Install a dedicated x86_64 GDT and TSS, with a guarded double-fault stack.
- [ ] Add interrupt-safe synchronization and allocator ownership/double-free checks.

### Heap and diagnostics
- [x] Add a page-backed Rust global allocator for allocations up to one page.
- [x] Add serial hexadecimal diagnostics and panic message output.
- [x] Add a shell command for timer ticks and use HLT while idle.
- [ ] Add multi-page allocations and a reclaiming sub-page allocator (slab/free-list).
- [ ] Add a dedicated VGA panic screen with full exception register diagnostics.

### Phase 1 acceptance
- [ ] 64-bit kernel builds in release mode.
- [ ] BIOS ISO boots into the kernel under QEMU.
- [ ] QEMU serial log confirms memory, IDT, PIC, PIT and keyboard initialization.
- [ ] QEMU test confirms timer progress and interactive keyboard shell.
- [ ] Heap allocation/deallocation smoke tests pass.
- [ ] No regression in the independent i686 build and test workflow.

## Phase 2 — Hardware and core services
- [ ] General virtual-memory mappings and page-table ownership.
- [ ] PCI device discovery.
- [ ] Storage controller and block-device drivers.
- [ ] Filesystem and persistent configuration.

## Phase 3 — Native user environment
- [ ] Define a native executable format and system-call ABI.
- [ ] Add process isolation, user mode and scheduling.
- [ ] Add a native app lifecycle and package manager.

## Phase 4 — Graphical desktop
- [ ] Pass a framebuffer description from BIOS/UEFI boot paths.
- [ ] Add framebuffer drawing, fonts, mouse input and cursor.
- [ ] Build a window manager and compositing desktop shell.
- [ ] Add desktop icons (75 × 75 px default), taskbar and system status.
- [ ] Build native Rust Files, Browser, Terminal, Settings and App Installer apps.
- [ ] Allow Settings to change desktop icon size.
- [ ] Add app discovery, installation, updates and uninstall.

## Engineering rules
- Prefer Rust and no_std; use assembly only at firmware/CPU boundaries.
- Do not copy source files or code from other repositories.
- Preserve the working BIOS ISO boot path while implementing features incrementally.
- Keep the i686 kernel as a separate architecture track.
- Check off a task only after the implementation is committed and validated.
