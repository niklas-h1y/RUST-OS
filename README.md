# RUST-OS

An original operating-system project written in Rust. The project is being built
from the hardware boundary upward; it does not copy source code from another
operating system.

## Architecture tracks

- **64-bit:** x86_64 freestanding Rust kernel plus a custom Rust UEFI application.
- **32-bit:** independent i686 freestanding Rust kernel plus an IA32 Rust UEFI
  application. Its CI workflow is separate from the 64-bit build.

Firmware, CPU microcode, and host-side build tools are external platform
infrastructure. OS and boot-stage source in this repository is Rust. YAML is
used only to automate builds and artifact packaging.

## Build pipelines

- 64-bit: `.github/workflows/build.yml`
- 32-bit: `.github/workflows/build-32bit.yml`

Both workflows are manually runnable from GitHub Actions. After a successful
run, open the run's **Artifacts** section and download the complete build bundle:

- `rust-os-x86_64-build` — 64-bit ISO, kernel ELF, UEFI loader, build notes,
  and SHA-256 checksums.
- `rust-os-i686-build` — 32-bit ISO, kernel ELF, IA32 UEFI loader, build notes,
  and SHA-256 checksums.

Individual ISO, kernel, and UEFI-loader artifacts are also published separately.
Artifacts are retained for 30 days (complete bundles) or 14 days (individual
files). Failed or still-running builds do not have downloadable artifacts.

## Current implementation status

- Rust workspace with separate x86_64 and i686 kernel crates.
- x86_64 and IA32 UEFI loader builds with an original RUST-OS-branded boot
  screen.
- Separate build pipelines that package UEFI-bootable ISO images.
- Minimal serial diagnostics and safe halt loops in both kernel foundations.

**Important:** the current UEFI loaders display the boot screen but do not yet
load or transfer control to the kernels. The ISOs are useful for validating
the Rust UEFI boot applications, not yet for running the OS kernel. The next
major milestone is kernel image loading, memory-map handoff, and a real boot
test under QEMU.

See [the roadmap](docs/ROADMAP.md) and [bootloader design](docs/BOOTLOADER.md).
