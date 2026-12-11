# RUST-OS development plan

**Current execution strategy: architecture-first, dependency-driven development.**
Phase 1 is complete. Phase 2 hardening continues in parallel with the Phase 3
process/syscall foundations. We will not block the larger user-mode architecture
on every peripheral feature: storage and filesystem work can proceed alongside
process isolation, and persistent app loading will integrate once those layers
are ready. Phase 4 remains design-only until the kernel, process model, storage
and filesystem foundations are stable.

## Reordered implementation sequence

1. **Build the big system boundary first (Phase 3 foundation):** specify the
   process model, syscall ABI, privilege transitions, address-space isolation,
   scheduler and executable loader. Start with a built-in test executable so
   process work does not wait for a disk driver.
2. **Fill in supporting kernel services (remaining Phase 2):** finish safe
   keyboard handling and diagnostics, identify supported storage hardware,
   implement a block layer, then a filesystem and validated persistent config.
   Keep both architecture tracks bootable and tested.
3. **Connect the layers:** load native programs from the filesystem, add process
   lifecycle and permissions, then implement package installation/update/removal.
4. **Build the desktop (Phase 4):** only after user processes and persistent
   storage are dependable, add framebuffer/windowing and the native apps.

This is a change in work order, not a claim that unfinished Phase 2 tasks are
complete. Every feature still needs architecture-specific build and runtime
validation before it is checked off.

## Progress at a glance

| Area | x86_64 | i686 (32-bit) |
| --- | --- | --- |
| BIOS boot and interactive kernel shell | Validated in QEMU CI | Validated in QEMU CI |
| CPU exceptions and timer/keyboard IRQs | Implemented | Implemented |
| Physical memory allocator | Multi-page allocation, ownership checks and stress tests | Independent i686 allocator with multi-page allocation, ownership checks and stress tests |
| Global heap allocator | Reclaiming slab allocator, multi-page requests and local-IRQ-safe locking | Reclaiming slab allocator, contiguous page runs and local-IRQ-safe locking |
| Keyboard input tests | QEMU-injected shell command validated | QEMU-injected shell commands validated |
| PCI discovery | Implemented | Implemented |
| Storage/filesystem | Not started | Not started |
| Graphical desktop and native apps | Not started | Not started |

The two kernels remain separate architecture implementations. A feature is
only marked complete for an architecture after its own build and relevant
runtime tests pass.

## Phase 1 — Stable kernel foundation — COMPLETE

### Boot and physical memory
- [x] Define a versioned Rust boot-information ABI.
- [x] Collect BIOS E820 memory regions and pass them to the kernel.
- [x] Validate the boot-information block and memory-map bounds in Rust.
- [x] Initialize a physical page bitmap allocator for the identity-mapped first GiB.
- [x] Reserve low memory and the loaded kernel image.
- [x] Expose physical-memory statistics to the shell.

### CPU exceptions and interrupts
- [x] Install an x86_64 kernel-owned GDT and TSS.
- [x] Reserve dedicated ring-transition and double-fault IST stacks.
- [x] Build an x86_64 IDT in Rust and load it with LIDT.
- [x] Add minimal assembly interrupt entry/return stubs; keep dispatch in Rust.
- [x] Install handlers for CPU exception vectors.
- [x] Remap the legacy PIC and enable timer and keyboard IRQs.
- [x] Configure the PIT at 100 Hz and expose a tick counter.
- [x] Replace polling keyboard input with an IRQ-fed set-1 input queue.

### Heap and diagnostics
- [x] Add a page-backed Rust global allocator.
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

## Phase 2 — Memory, input and hardware hardening — IN PROGRESS

### Memory and allocator
- [x] Add reclaiming sub-page slab allocators on both architectures so small allocations can reuse slots and empty slabs return pages.
- [x] Add contiguous multi-page physical allocations and heap requests larger than one page (x86_64).
- [x] Validate equivalent multi-page allocation and free behavior on i686.
- [x] Track allocator-owned physical allocations and reject invalid/repeated/partial frees on both architectures.
- [x] Add local-IRQ-safe spin-lock synchronization for the physical-page and heap allocators on both architectures.
- [x] Add kernel virtual-memory mappings, owned-frame tracking and page-table reclamation on both architectures.
- [x] Add allocator stress tests for alignment, exhaustion, reuse and invalid frees on each architecture.

### Input and diagnostics
- [x] Validate automated QEMU keyboard-scancode injection for both x86_64 and i686.
- [x] Configure PS/2 controller IRQ1 and explicitly enable keyboard scanning on both architectures; verify injected shell input.
- [x] Add Caps Lock translation and safely discard unsupported E0 extended-key sequences.
- [ ] Add selectable keyboard layouts and broader extended-key support.
- [x] Emit saved CPU registers on fatal x86_64 exceptions; include CR2 for page faults.
- [x] Validate the i686 saved-register and CR2 exception dump with a deliberate fault-injection test in QEMU CI.
- [ ] Add structured log levels and a richer panic screen.

### Hardware and persistence
- [x] Enumerate PCI buses and multifunction devices in both kernels; expose i686 inventory in the shell.
- [ ] Identify supported PCI storage controllers and add a safe block-device driver.
- [ ] Add a filesystem with read/write support.
- [ ] Add persistent configuration storage and validation.

### Current implementation notes
The x86_64 and i686 kernels each have independent physical-page allocators,
reclaiming slab-based global allocators, contiguous multi-page allocation,
allocation-boundary ownership tracking, and local-IRQ-safe allocator locks.
Both VM implementations support page mapping, owned-frame release, and
reclamation of empty dynamic page tables. The i686 BIOS entry now establishes
the Rust ABI's required stack alignment, and its paging structures are
explicitly 4 KiB aligned. QEMU CI validates the i686 VM stress test, PIT,
keyboard input, PCI enumeration and interactive shell. The i686 exception register dump (including CR2 on page faults) is implemented
and validated by a deliberate unmapped-write test in QEMU CI. UEFI
bootloader-to-kernel handoff is not yet complete.

## Phase 3 — Native user environment — ABI FOUNDATION IMPLEMENTED; USER MODE NOT STARTED

- [x] Record the process, privilege, executable-loading and syscall architecture in [docs/PROCESS_ABI.md](docs/PROCESS_ABI.md).
- [x] Define shared syscall numbers, error values and overflow-safe user-range checks in the no_std `process-abi` crate; link it into both kernels and test it in CI.
- [ ] Add architecture-specific trap-frame decoding and syscall dispatch on both architectures.
- [ ] Add ring-3 transitions and TSS-backed trusted kernel stacks on both architectures.
- [ ] Add isolated per-process address spaces with supervisor-only kernel mappings.
- [ ] Implement process lifecycle, round-robin scheduling and safe termination.
- [ ] Implement a validated native ELF loader, initially loading a built-in test image.
- [ ] Add bounded syscalls for exit, write, yield, getpid and sleep.
- [ ] Add a native app lifecycle, permissions/resource limits and package manager.

## Phase 4 — Graphical desktop and applications — DESIGN RECORDED; IMPLEMENTATION NOT STARTED

**Visual direction:** modern, clean, uncluttered and consistent. Use clear
typography, restrained colors, thoughtful spacing, smooth but lightweight
interactions and a coherent icon system. Avoid copying another operating
system's source, assets or exact interface. The references below describe
product direction, not code or asset sources.

### Desktop shell
- [ ] Pass a framebuffer description from BIOS/UEFI boot paths.
- [ ] Add framebuffer drawing, fonts, mouse input and cursor support.
- [ ] Build a window manager and compositing desktop shell.
- [ ] Add a fixed desktop icon grid, with **75 × 75 px default icons**.
- [ ] Add a clean taskbar, application launcher and system status area.
- [ ] Allow Settings to change desktop icon size.
- [ ] Add keyboard navigation, focus handling and accessible UI scaling.

### First-party applications (native Rust)
- [ ] **Explorer** — native Rust file manager and desktop file browser. Its
  visual direction may take inspiration from Arc's clean, compact navigation
  and panel organization, but it must have its own original design and
  implementation. It is not a copy of Arc and is named Explorer.
- [ ] **Rust Web** — native Rust browser application. Browser UI, tab/session
  management and OS integration are Rust-first; evaluate any rendering,
  networking, TLS and parsing dependencies carefully. The goal is a Rust-based
  browser, not a web page that merely looks like one.
- [ ] **Settings** — real system settings backed by kernel/OS services, not
  decorative toggles. Include display, resolution/scaling, icon size, input,
  sound (when supported), network (when supported), date/time and system
  information as the relevant drivers and services become available.
- [ ] **Terminal** — native Rust terminal emulator connected to the OS shell
  and process model.
- [ ] **Rust Installer** — native Rust application for discovering, installing,
  updating and uninstalling applications and packages.

### Installer and executable compatibility
- [ ] Define a signed/validated native package format and installation
  manifest, with rollback and uninstall metadata.
- [ ] Let Rust Installer import .exe and common setup-file formats for
  inspection and installation workflows where supported.
- [ ] Design a separate PE/Windows compatibility and runtime layer before
  promising that arbitrary .exe installers or Windows applications can run.
  File acceptance/import is not the same as native execution; unsupported
  installers must be clearly reported rather than silently run.
- [ ] Support native Rust OS packages as the primary, fully integrated format.

### Application management
- [ ] Add app discovery/catalog metadata.
- [ ] Add install, update, uninstall and version/dependency checks.
- [ ] Add application launch, process status and failure reporting.

## Engineering rules

- Keep tracked implementation source between 80% and 100% Rust by non-empty source lines; CI enforces the ratio.
- Prefer Rust and no_std; use assembly only at firmware/CPU boundaries.
- Do not copy source files, code or assets from other repositories.
- Dependencies may be used as libraries after review; they must not replace
  the operating system or undermine the Rust-first design goal.
- Preserve the working BIOS ISO boot path while implementing features incrementally.
- Keep the i686 kernel as a separate architecture track.
- Do not start Phase 4 implementation until the process model, storage and filesystem foundations are stable.
- Check off a task only after the implementation is committed and validated.
