# PS/2 mouse input

## Current implementation

RUST-OS currently uses the legacy 8042 PS/2 auxiliary port and the 8259 PIC
on both kernel tracks. The x86_64 driver lives in `kernel/src/mouse.rs`;
the independent i686 implementation lives in `kernel32/src/main.rs`.

- The controller's auxiliary port is enabled and the mouse is placed in
  streaming mode with the PS/2 `F4` command.
- IRQ12 is routed through PIC vector 44. The handler reads the data byte,
  advances a bounded three-byte packet decoder, and acknowledges the slave
  and master PICs.
- Packet synchronization uses bit 3 of the first byte. X/Y deltas are
  sign-extended from 8-bit values; packets reporting X/Y overflow are ignored.
- Pointer coordinates are clamped to the current 320x200 mode-13h display.
- Button state follows the PS/2 convention: bit 0 left, bit 1 right and
  bit 2 middle. Press edges are recorded for the normal shell/desktop loop;
  launcher hit-testing and drawing do not run inside IRQ context.
- The Files, Terminal and Settings launchers can be selected with a left
  click on both architecture tracks. Selection is diagnostic feedback only;
  application process launching is not implemented.

## Interrupt and event flow

`PS/2 auxiliary device -> IRQ12 -> PIC vector 44 -> byte decoder -> atomic
pointer/button state -> desktop polling -> launcher hit-test`

Keep IRQ work bounded. Do not allocate, block, draw graphics, write serial
messages or invoke application code from the interrupt handler. If future
input consumers need more than a coalesced latest-click state, replace the
pending-button bits with a bounded single-producer/single-consumer event queue.

## Current limitations

- The implementation targets the legacy PS/2 mouse; USB HID and absolute
  pointing devices are not supported.
- Only the standard three-byte packet format is decoded. Wheel and extra
  buttons are not implemented.
- The desktop is still a 320x200 VGA mode-13h prototype.
- Launcher selection does not launch an application.
- Runtime behavior must be validated independently on x86_64 and i686 QEMU
  and, ultimately, on physical PS/2-compatible hardware. A successful build
  alone does not establish hardware support.
