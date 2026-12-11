# RUST-OS development plan

**Current status: Phase 1 complete.** The working BIOS ISO is the regression
baseline. Every completed item below has been committed and the 64-bit release
build plus QEMU BIOS boot test has passed.

## Phase 1 — Stable x86_64 kernel foundation — COMPLETE

### Boot and physical memory
- [x] Define a versioned Rust boot-information ABI.
- [x] Collect BIOS E820 memory regions and pass them to the kernel.
- [x] Validate the boot-information block and memory-map bounds in Rust.
- [x] Initialize a physical page bitmap allocator for the identity-mapped first GiB.
- [x] Reserve low memory and the loaded kernel image.
- [x] Expose physical-memory statistics to the shell.

### CPU exceptions and interrupts
- [x] Install a kernel-owned x86_64 GDT and TSS.
- [x] Reserve dedicated ring-transition and double-fault IST stacks.
- [x] Build an x86_64 IDT in Rust and load it with LIDT.
- [x] Add minimal assembly interrupt entry/return stubs; keep dispatch in Rust.
- [x] Install handlers for CPU exception vectors.
- [x] Remap the legacy PIC and enable timer and keyboard IRQs.
- [x] Configure the PIT at 100 Hz and expose a tick counter.
- [x] Replace polling keyboard input with an IRQ-fed set-1 input queue.

### Heap and diagnostics
- [x] Add a page-backed Rust global allocator for allocations up to one page.
- [x] Pass a boot-time allocation/deallocation smoke test.
- [x] Add serial hexadecimal diagnostics and panic message/source reporting.
- [x] Add a VGA panic banner.
- [x] Add a shell command for timer ticks and use HLT while idle.

### Phase 1 acceptance
- [x] Build the x86_64 kernel in release mode.
- [x] Assemble the BIOS/UEFI ISO.
- [x] Boot the BIOS ISO into the kernel under QEMU.
- [x] Verify the E820 memory map and physical allocator initialization in the serial log.
- [x] Verify the heap allocation/deallocation smoke test in the serial log.
- [x] Verify GDT/TSS, IDT, PIC, PIT and IRQ1 initialization in the serial log.
- [x] Verify a PIT tick occurs and the interactive shell becomes ready.
- [x] Preserve the independent i686 source and CI track.

## Phase 2 — Memory, input and hardware hardening
- [ ] Add multi-page allocations and a reclaiming sub-page allocator (slab/free-list).
- [ ] Add interrupt-safe synchronization and allocator ownership/double-free checks.
- [ ] Add general kernel virtual-memory mappings and page-table ownership.
- [ ] Add an automated QEMU keyboard-scancode injection test for the x86_64 IRQ1 path.
- [ ] Improve keyboard translation (caps lock, extended keys and layout handling).
- [ ] Add full exception register dumps, structured log levels and a richer panic screen.
- [ ] Discover PCI devices.
- [ ] Add storage controller and block-device drivers.
- [ ] Add a filesystem and persistent configuration.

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

## Phase 1 implementation notes
The physical allocator manages page frames below 1 GiB, matching the BIOS
identity map. The initial global allocator dedicates one physical page to each
allocation and accepts requests up to 4 KiB. The kernel is still single-core
and ring 0; SMP-safe locking, user-mode transitions and general virtual memory
are intentionally deferred to later phases. The x86_64 IRQ1 queue is wired to
the shell; automated QEMU scancode injection is a Phase 2 test.
