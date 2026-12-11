# RUST-OS development plan

**Current status: Phase 1 complete; Phase 2 in progress.** The BIOS ISO remains
the regression baseline. Phase 2 changes are validated by separate x86_64 and
i686 GitHub Actions builds and QEMU boot/input tests.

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
- [ ] Add a reclaiming sub-page allocator (slab/free-list).
- [x] Add contiguous multi-page physical allocations and heap requests larger than one page.
- [ ] Add interrupt-safe synchronization for allocator use from interrupt context.
- [x] Track allocator-owned pages and reject invalid/repeated frees.
- [ ] Add general kernel virtual-memory mappings and page-table ownership.
- [x] Validate automated QEMU keyboard-scancode injection for both x86_64 and i686.
- [x] Add Caps Lock translation and safely discard unsupported E0 extended-key sequences.
- [ ] Add selectable keyboard layouts and broader extended-key support.
- [ ] Add full exception register dumps, structured log levels and a richer panic screen.
- [x] Enumerate PCI buses and multifunction devices in both kernels; expose i686 inventory in the shell.
- [ ] Add storage controller and block-device drivers.
- [ ] Add a filesystem and persistent configuration.

Phase 2 implementation underway: the x86_64 physical allocator now has
contiguous multi-page allocation and allocation-ownership tracking; the global
allocator accepts requests larger than one page. Both kernels now contain
Rust PCI configuration-space enumeration, and the i686 shell exposes a `pci`
diagnostic. The x86_64 keyboard path now handles Caps Lock and filters E0
extended sequences; the i686 path already had Caps Lock and extended-sequence
filtering. The i686 QEMU test now injects shell commands and checks PCI inventory;
the x86_64 QEMU test now injects `help` and verifies that the shell executes it. The 32-bit kernel remains an independent build and
boot track; its memory-management architecture is not yet shared with x86_64.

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
The x86_64 physical allocator manages page frames below 1 GiB, matching the BIOS
identity map. It can allocate contiguous page runs and records which pages are
allocator-owned, rejecting repeated frees. The global allocator supports
contiguous multi-page requests; small allocations still consume a whole page.
The kernel is single-core and ring 0; its spin locks are not yet safe for
allocator use from interrupt context. User-mode transitions and general virtual
memory remain future work.
