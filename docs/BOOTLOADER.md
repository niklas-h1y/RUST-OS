# RUST-OS boot paths

The x86_64 ISO contains a legacy BIOS El Torito boot image and a UEFI
removable-media boot image. The BIOS path now loads and starts the x86_64
kernel; the UEFI application remains a firmware-console demonstration.

## Legacy BIOS (SeaBIOS) — x86_64

The BIOS image is a 1.44 MiB floppy-emulation image embedded in the ISO.
boot/bios/boot.asm is the 512-byte real-mode first stage. It reads a fixed
30-sector second stage into low memory. boot/bios/stage2.asm reads the kernel
ELF from the image's fixed kernel area, enables A20, enters protected mode and
then x86_64 long mode, establishes identity mappings for the first GiB, copies
ELF load segments, clears their BSS tails, and jumps to the kernel entry point
with a known stack.

The image layout is fixed by the CI build:
- LBA 0: BIOS boot sector
- LBA 1–30: second-stage loader
- LBA 31: reserved
- LBA 32 onward: kernel ELF (limited to a 512 KiB staging buffer)

The kernel is linked at 1 MiB with identity-mapped physical and virtual
addresses. The early kernel console uses legacy VGA text memory and the
keyboard driver polls the standard PS/2 controller. These assumptions match
the SeaBIOS/QEMU legacy PC path.

The CI workflow boots the resulting ISO in QEMU and checks the kernel's serial
entry message before publishing the ISO artifact. A successful CI boot test
confirms the BIOS-to-kernel handoff in the emulated PC environment.

Current limitations: this is an early single-core bootstrap, not a production
boot chain. It assumes the standard 1.44 MiB floppy geometry, loads a bounded
kernel image from a fixed sector location, maps the first GiB with 2 MiB pages,
and does not yet provide a versioned boot-information structure, memory-map
allocator, interrupt setup, or signature verification. Legacy BIOS has no
Secure Boot mechanism. The boot image can be modified by anyone who controls
the boot media or firmware.

## UEFI

The Rust UEFI applications are installed at EFI/BOOT/BOOTX64.EFI and
EFI/BOOT/BOOTIA32.EFI. They currently display the RUST-OS boot screen using
the firmware text console and do not yet load or transfer control to a kernel.
UEFI kernel loading, GOP framebuffer handoff, memory-map handling, and
ExitBootServices integration remain future work.

## ELF validation core

The workspace contains boot-core, an allocation-free no_std ELF64 validation
library with host-side tests. It checks ELF identity and architecture, header
and program-header bounds, load-segment file ranges, physical-address limits,
alignment, segment overlap, entry-point placement, and rejects
writable-plus-executable segments. Its policy requires identity-mapped load
addresses within the first GiB and caps the image at 64 MiB.

The current BIOS loader uses a small build-produced ELF from the repository's
own CI pipeline and performs minimal format checks before copying segments.
The stronger boot-core validator is not yet linked into the freestanding BIOS
stage. Signature verification and authenticated boot are deliberately
deferred; the first milestone is reliable kernel execution.
