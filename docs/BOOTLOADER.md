# RUST-OS boot paths

RUST-OS ISO images contain both a legacy BIOS El Torito entry and a UEFI
removable-media boot image.

## Legacy BIOS (SeaBIOS)

`boot/bios/boot.asm` is a minimal 16-bit El Torito boot sector. It initializes
a known real-mode stack and prints a status screen using BIOS video services.
The build verifies its 512-byte size and packages it as a four-sector
no-emulation boot image.

**Security boundary:** this stage only prints text and halts. It does not read
arbitrary disk sectors, write storage, parse executables, or jump to an
unchecked kernel. This is intentionally a small compatibility bootstrap, not
a kernel loader.

Legacy BIOS has no Secure Boot mechanism. A BIOS boot image can be replaced
or modified by an attacker who controls the boot media or firmware. Prefer
UEFI with Secure Boot enabled for a verified boot chain. The current UEFI
application is not yet signed or configured as a complete Secure Boot
deployment, so verified kernel loading remains future work there too.

## UEFI

The Rust UEFI applications are installed at the standard removable-media
paths `EFI/BOOT/BOOTX64.EFI` and `EFI/BOOT/BOOTIA32.EFI`. They display the
RUST-OS boot screen using the firmware text console.

## Kernel handoff status

Neither boot path currently loads or starts the kernel. Kernel discovery,
ELF validation, memory-map handoff, and architecture-specific transition code
are not implemented yet. The boot screens intentionally state this rather
than claiming that the operating system has started.

## Planned secure kernel handoff

1. Read the kernel from a bounded, known filesystem path.
2. Validate ELF class, machine, endianness, header sizes, segment ranges,
   alignment, integer overflow, and non-overlapping destination regions.
3. Enforce memory-map bounds and reject writable/executable mappings where
   practical.
4. Verify a cryptographic signature against a provisioned trust key before
   execution.
5. Pass a versioned boot information structure and a known stack.
6. On UEFI, obtain a fresh memory map and call `ExitBootServices` with its
   current map key immediately before transfer.

No kernel bytes are executed by the current BIOS stage.

## Implemented validation core

The workspace now contains `boot-core`, an allocation-free `no_std` ELF64
validation library with host-side tests. It checks the ELF identity and
architecture, header and program-header bounds, load-segment file ranges,
physical-address limits, alignment, segment overlap, entry-point placement,
and rejects writable-plus-executable segments. The current policy requires
identity-mapped load addresses within the first 1 GiB and caps the image at
64 MiB.

This is a validation primitive, not yet a complete loader. It does not read
the ISO, copy segments into memory, authenticate a signature, establish page
tables, or transfer control. The next boot milestone must integrate those
steps and add signature verification before executing an image.
