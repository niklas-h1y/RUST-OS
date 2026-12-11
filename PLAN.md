# RUST-OS development plan

**Current focus: Phase 2 — memory, input and hardware hardening.**
Phase 1 is complete. Phase 2 is in progress on both architecture tracks.
Phase 3 and Phase 4 are planned, not implemented. Work will proceed through
Phase 2 before moving to later milestones; Phase 4 details below record the
intended product design only.

## Progress at a glance

| Area | x86_64 | i686 (32-bit) |
| --- | --- | --- |
| BIOS boot and interactive kernel shell | Validated in QEMU CI | Validated in QEMU CI |
| CPU exceptions and timer/keyboard IRQs | Implemented | Implemented |
| Physical memory allocator | Page allocator; multi-page allocation and ownership checks | Separate 32-bit memory path; hardening remains |
| Global heap allocator | Multi-page requests; sub-page reuse and IRQ safety remain | Further allocator work remains |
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
- [ ] Add a reclaiming sub-page allocator (slab/free-list) so small allocations do not consume whole 4 KiB pages.
- [x] Add contiguous multi-page physical allocations and heap requests larger than one page (x86_64).
- [ ] Validate equivalent multi-page allocation and free behavior on i686.
- [x] Track allocator-owned pages and reject invalid/repeated frees (x86_64).
- [x] Add x86_64 local-IRQ-safe spin-lock synchronization for the physical-page and heap allocators; i686 currently has no global heap allocator.
- [ ] Add general kernel virtual-memory mappings and page-table ownership.
- [ ] Add allocator stress tests for alignment, exhaustion, reuse and invalid frees on each architecture.

### Input and diagnostics
- [x] Validate automated QEMU keyboard-scancode injection for both x86_64 and i686.
- [x] Configure PS/2 controller IRQ1 and explicitly enable keyboard scanning on both architectures; verify injected shell input.
- [x] Add Caps Lock translation and safely discard unsupported E0 extended-key sequences.
- [ ] Add selectable keyboard layouts and broader extended-key support.
- [x] Emit saved CPU registers on fatal x86_64 exceptions; include CR2 for page faults.
- [ ] Validate the equivalent saved-register dump on i686.
- [ ] Add structured log levels and a richer panic screen.

### Hardware and persistence
- [x] Enumerate PCI buses and multifunction devices in both kernels; expose i686 inventory in the shell.
- [ ] Identify supported PCI storage controllers and add a safe block-device driver.
- [ ] Add a filesystem with read/write support.
- [ ] Add persistent configuration storage and validation.

### Current implementation notes
The x86_64 physical allocator manages page frames below 1 GiB, matching the BIOS
identity map. It supports contiguous page runs and records allocator ownership;
the global allocator accepts requests larger than one page. Small allocations
still consume a whole page. The x86_64 allocator spin locks now disable local
interrupts while held and restore the caller's prior interrupt state; multi-core
stress testing and sub-page reuse remain future work. The i686 kernel has its own independent PCI and keyboard implementation; it
now explicitly configures PS/2 controller IRQ1 and enables keyboard scanning.
Its memory-management work must be tracked and tested separately. The i686
exception register dump is implemented and builds, but still needs a deliberate
fault-injection test. UEFI bootloader-to-kernel handoff is not yet complete.

## Phase 3 — Native user environment — NOT STARTED

- [ ] Define a native executable format and stable system-call ABI.
- [ ] Add process isolation, user mode, scheduling and safe process termination.
- [ ] Add a native app lifecycle and package manager.
- [ ] Define application permissions and resource limits.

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

- Prefer Rust and no_std; use assembly only at firmware/CPU boundaries.
- Do not copy source files, code or assets from other repositories.
- Dependencies may be used as libraries after review; they must not replace
  the operating system or undermine the Rust-first design goal.
- Preserve the working BIOS ISO boot path while implementing features incrementally.
- Keep the i686 kernel as a separate architecture track.
- Do not start Phase 4 implementation while the current work is Phase 2.
- Check off a task only after the implementation is committed and validated.
