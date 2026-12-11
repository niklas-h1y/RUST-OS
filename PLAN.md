# RUST-OS development plan

**Current execution strategy: get a real graphical screen running early, then grow it into the full desktop.**
The first visible desktop is now an early x86_64 milestone, not something held
back until every kernel subsystem is finished. We will build a framebuffer-based
kernel desktop prototype with a wallpaper/background, taskbar, 75 × 75 icons,
and keyboard-driven launcher while process, storage and filesystem work
continues in parallel. This first milestone is a real bootable graphical shell,
not a mockup; windows and full native apps follow as the underlying services
become available. The i686 port follows after the x86_64 path is validated.

## Reordered implementation sequence

1. **Visible desktop slice (start now, x86_64 first):** establish a graphics
   mode and framebuffer handoff, draw a polished desktop background, taskbar,
   status area and 75 × 75 desktop icons, then add keyboard navigation and a
   simple launcher. This runs in the kernel initially, so it does not wait for
   ring-3 processes or a filesystem.
2. **Make the desktop interactive:** add pointer input, focus, basic windows and
   a small native in-kernel demo/settings panel. Keep the existing text shell
   available for diagnostics and recovery.
3. **Build the big system boundary in parallel:** finish the syscall ABI,
   privilege transitions, address-space isolation, scheduler and executable
   loader, starting with a built-in test program.
4. **Fill in supporting services:** continue keyboard/diagnostic hardening,
   storage, block I/O, filesystem and persistent configuration; then connect
   native apps and package management to those services.
5. **Expand and port:** add Explorer, Terminal, Settings and other native apps;
   port the validated graphical path to i686 after x86_64 is stable.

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
| Graphical desktop and native apps | Minimal rounded launcher, theme settings and double-click demo panels; native process launching pending | Minimal rounded launcher and double-click demo panels; native process launching and theme parity pending |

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

## Phase 4 — Graphical desktop and applications — EARLY DESKTOP NOW PRIORITIZED

**Visual direction:** modern, clean, uncluttered and consistent. Use clear
typography, restrained colors, thoughtful spacing, smooth but lightweight
interactions and a coherent icon system. Avoid copying another operating
system's source, assets or exact interface. The references below describe
product direction, not code or asset sources.

### First visible desktop milestone — x86_64 first
- [x] Add an x86_64 BIOS VBE 1024x768x24 framebuffer handoff with validated dimensions and pitch.
- [x] Add scaled Rust framebuffer drawing primitives using the built-in BIOS bitmap font.
- [ ] Render a complete desktop screen with original wallpaper/background, taskbar, system status and **75 × 75 px default icons**.
- [ ] Add keyboard navigation and a working launcher; keep a keyboard route back to diagnostics.
- [ ] Boot the graphical screen automatically in QEMU and verify framebuffer output in CI.

### Interactive desktop follow-up
- [ ] Complete and validate PS/2 mouse input, cursor movement and button-driven launcher selection.
- [ ] Add focus handling, movable basic windows and lightweight composition.
- [ ] Add Settings-backed icon sizing and display options.
- [x] Port the framebuffer desktop path to i686 BIOS using VBE 1024x768x24, a version-2 BootInfo handoff and a mapped device-memory window; retain VGA fallback.

### Mouse input implementation status
Both kernels now have PS/2 auxiliary-port packet decoding, IRQ12 routing, bounded VGA cursors and left-click launcher selection. Button edges are queued by the IRQ handler and hit-tested in the normal shell loop. This is input groundwork only: native application launching, focus, window management, wheel input and architecture-specific runtime validation remain outstanding.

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
- The early graphical desktop milestone may run in kernel space before user processes and storage exist; full app execution and persistence must use the later process/filesystem foundations.
- Check off a task only after the implementation is committed and validated.


### Desktop refresh — x86_64 first (in progress)
The x86_64 1024x768 VBE framebuffer desktop now has scaled rounded launcher and panel rendering, a dark
default palette, and selectable Light, Dark, Red, Neon, Cyber, Blue and
Moonlight palettes. Settings currently exposes theme selection, cursor size
and taskbar visibility. A double-click on Files, Terminal or Settings opens a
kernel-resident demonstration panel; this is not native process execution.
The graphical startup banner was moved to serial output so boot diagnostics do
not remain painted over the desktop. The i686 BIOS desktop now uses VBE 1024x768x24 when firmware supports it, with a 3x scaled logical surface and a VGA mode-13h fallback. Theme persistence, broader hardware/display settings, real app launching, persistence, native high-DPI layout, and i686 UEFI graphics remain future work.
