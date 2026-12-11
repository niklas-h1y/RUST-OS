# RUST-OS

An original operating-system project written in Rust. The project is being built
from the hardware boundary upward; it does not copy source code from another
operating system.

## Architecture tracks

- **64-bit:** x86_64 freestanding Rust kernel, custom BIOS bootstrap, and a
  custom Rust UEFI application.
- **32-bit:** independent i686 freestanding Rust kernel plus an IA32 Rust UEFI
  application. Its CI workflow is separate from the 64-bit build.

Firmware, CPU microcode, and host-side build tools are external platform
infrastructure. Kernel and boot-stage source is Rust-first; a small amount of
NASM assembly is used for the real-mode BIOS entry and CPU mode transition,
which Rust cannot perform directly from firmware's 16-bit environment.

## Build pipelines

- 64-bit: .github/workflows/build.yml
- 32-bit: .github/workflows/build-32bit.yml

Both workflows are manually runnable from GitHub Actions. After a successful
run, open the run's **Artifacts** section and download the complete build bundle:

- rust-os-x86_64-build — 64-bit BIOS/UEFI ISO, kernel ELF, UEFI loader,
  build notes, and SHA-256 checksums.
- rust-os-i686-build — 32-bit ISO, kernel ELF, IA32 UEFI loader, build notes,
  and SHA-256 checksums.

Individual ISO, kernel, and UEFI-loader artifacts are also published separately.
Artifacts are retained for 30 days (complete bundles) or 14 days (individual
files). Failed or still-running builds do not have downloadable artifacts.

## Current implementation status

The kernel foundation and an early graphical desktop prototype are in
place. Both independent x86_64 and i686 kernels render a 320x200 logical
desktop with a taskbar, launcher icons, rounded movable demonstration windows,
title-bar controls, PS/2 pointer hit-testing and a keyboard-accessible
terminal. Single-click launches windows; title bars can be dragged, and
windows can be closed, minimized or maximized. Terminal text is drawn inside
its window and hidden when it is closed. Only one window can be open at a time.
Files and Settings remain limited demonstration panels; these are not
independent user-mode processes. Multi-window focus/z-order, taskbar restore,
a compositor and native application execution remain future work. Process/syscall work and storage hardening
continue alongside the desktop. The shared no_std process ABI crate and
validation tests exist; user-mode execution is still future work. See PLAN.md,
docs/MOUSE_INPUT.md and docs/PROCESS_ABI.md. Each push rebuilds the relevant
kernel and ISO in GitHub Actions; downloadable artifacts are tied to the exact
commit SHA.

- Freestanding x86_64 and i686 Rust kernel crates.
- x86_64 kernel with VGA text console, IRQ-fed PS/2 keyboard queue, and an
  interactive shell (help, about, version, clear, info, memory, ticks).
- Versioned BIOS boot-information ABI with E820 memory-map handoff.
- Rust x86_64 physical page bitmap allocator for the first identity-mapped
  GiB; low firmware memory and the kernel image are reserved.
- Kernel-owned x86_64 GDT/TSS, IDT exception path, legacy PIC, and 100 Hz PIT.
- x86_64 and i686 Rust global allocators with reclaiming sub-page slabs,
  contiguous multi-page allocation and allocation-ownership tracking.
- Rust PCI configuration-space enumeration on both x86_64 and i686, including
  mass-storage-controller class identification; the i686 shell includes a
  `pci` inventory command.
- Both PS/2 keyboard drivers support Shift, Caps Lock and selectable US/German
  layouts; unsupported E0 extended-key sequences are safely filtered.
- Serial panic diagnostics and a VGA panic banner.
- Custom legacy BIOS two-stage loader for x86_64: disk reads, protected-mode
  and long-mode transition, identity page tables, ELF segment loading, and
  kernel entry handoff.
- CI rebuilds the BIOS/UEFI ISO from the current commit and boots it under QEMU.
  The 64-bit and 32-bit workflows exercise their own kernel startup, interrupt,
  keyboard and PCI diagnostics. Complete build bundles include SHA-256 sums.
- Rust UEFI applications for x86_64 and IA32. They currently show a boot screen;
  UEFI kernel handoff is not yet implemented.

**For SeaBIOS:** use the latest rust-os-x86_64-iso artifact (or the ISO
inside rust-os-x86_64-build). It is built automatically by GitHub Actions;
you do not need to assemble it yourself. The BIOS boot image currently assumes
a standard PC floppy-emulation El Torito path and a kernel ELF no larger than
512 KiB. See docs/BOOTLOADER.md for details.

See PLAN.md for the active checklist and docs/ROADMAP.md for the milestone map.
