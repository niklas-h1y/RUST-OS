# RUST-OS boot paths

The x86_64 ISO contains a legacy BIOS El Torito boot image and a UEFI
removable-media boot image. The BIOS path loads and starts the x86_64
kernel; the UEFI application remains a firmware-console demonstration.

## Legacy BIOS (SeaBIOS) — x86_64

The BIOS image is a 1.44 MiB floppy-emulation image embedded in the ISO.
boot/bios/boot.asm is the 512-byte real-mode first stage. It reads a fixed
30-sector second stage into low memory. boot/bios/stage2.asm reads the kernel
ELF from the image's fixed kernel area, collects the BIOS E820 memory map,
enables A20, enters protected mode and then x86_64 long mode, establishes
identity mappings for the first GiB, copies ELF load segments, clears their
BSS tails, and jumps to the kernel entry point with a known stack.

The image layout is fixed by the CI build:
- LBA 0: BIOS boot sector
- LBA 1–30: second-stage loader
- LBA 31: reserved
- LBA 32 onward: kernel ELF (limited to a 512 KiB staging buffer)

### Version 1 boot-information ABI

The BIOS loader passes a pointer to a 40-byte, little-endian BootInfo structure
at physical address 0x5000 in RDI (the first x86_64 System V argument register).
The E820 records begin at physical address 0x5100. Each record is 24 bytes:
base (u64), length (u64), region type (u32), and attributes (u32).

BootInfo fields, in order:
- magic: u64, byte sequence "RUSTOSBI"
- version: u32 (currently 1)
- size: u32 (currently 40)
- memory_map_address: u64
- memory_map_entries: u32 (maximum 64)
- memory_map_entry_size: u32 (24)
- boot_drive: u8
- reserved: 7 bytes

The E820 map is firmware-owned data copied into a reserved low-memory buffer
before leaving real mode. The Rust kernel validates the header and consumes
only enabled type-1 regions. It currently manages page frames below 1 GiB,
because that is the range mapped by this early BIOS page-table setup. All
physical memory below 1 MiB and the complete kernel image are reserved.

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

The BIOS loader still performs minimal ELF checks before copying segments; the
shared Rust ELF validator is not yet executed in real mode. Signature
verification and authenticated boot are deliberately deferred.
