# RUST-OS bootloader

The 64-bit boot path starts as a native Rust UEFI application. UEFI firmware
loads EFI/BOOT/BOOTX64.EFI; the application draws the RUST-OS boot screen
using the firmware text console.

## Current stage

- Original Rust UEFI executable and branded boot screen.
- Runs in the UEFI 64-bit environment.
- Kernel discovery, ELF segment loading, memory-map handoff, and
  ExitBootServices are not implemented yet. The current boot screen therefore
  intentionally remains in place instead of pretending that the kernel started.

## Planned handoff

1. Locate the kernel image on the EFI system partition.
2. Validate its ELF64 headers and loadable segments.
3. Collect the UEFI memory map and framebuffer information.
4. Exit UEFI boot services with a fresh memory-map key.
5. Transfer control to the kernel using a documented RUST-OS boot information
   structure and a known stack.

The firmware is platform infrastructure, not copied operating-system code.
