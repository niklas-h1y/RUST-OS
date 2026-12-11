# PS/2 mouse input and desktop interaction

## Current implementation

RUST-OS uses the legacy 8042 PS/2 auxiliary port and 8259 PIC on both kernel
tracks. The x86_64 driver lives in `kernel/src/mouse.rs`; the independent
i686 implementation lives in `kernel32/src/main.rs`.

- The controller's auxiliary port is enabled and the mouse is placed in
  streaming mode with the PS/2 `F4` command.
- IRQ12 is routed through PIC vector 44. The handler reads the data byte,
  advances a bounded three-byte packet decoder, and acknowledges the slave
  and master PICs.
- Packet synchronization uses bit 3 of the first byte. X/Y deltas are
  sign-extended from 8-bit values; packets reporting X/Y overflow are ignored.
- Pointer coordinates are clamped to the current 320x200 logical desktop.
  On the x86_64 VBE path and i686 VBE path, logical pixels are scaled into
  the high-resolution framebuffer.
- Button state follows the PS/2 convention: bit 0 left, bit 1 right and
  bit 2 middle. Press edges are recorded for the normal shell/desktop loop;
  hit-testing and drawing do not run inside IRQ context.
- Single-clicking Files, Terminal or Settings opens a built-in demonstration
  window on both architectures.
- Windows have title bars and close, minimize and maximize controls. Dragging
  the title bar moves a window; double-clicking the title bar maximizes it.
  Escape remains a keyboard close fallback.
- The Files demo has selectable rows. The x86_64 Settings demo supports
  selecting its built-in color themes; the i686 Settings demo has selectable
  appearance swatches.
- Terminal text is rendered inside the terminal window and is hidden while
  the window is closed. Typing at the desktop opens the terminal as a
  keyboard-only recovery path.
- The software pointer uses framebuffer save-under/restore rather than
  repeatedly XOR-inverting the pixels beneath it, avoiding cursor flicker and
  trails when the pointer moves or a window redraws.

## Interrupt and event flow

`PS/2 auxiliary device -> IRQ12 -> PIC vector 44 -> byte decoder -> atomic
pointer/button state -> desktop polling -> launcher/window hit-test`

Keep IRQ work bounded. Do not allocate, block, draw graphics, write serial
messages or invoke application code from the interrupt handler. If future
input consumers need more than a coalesced latest-click state, replace the
pending-button bits with a bounded single-producer/single-consumer event queue.

## Current limitations

- The implementation targets the legacy PS/2 mouse; USB HID and absolute
  pointing devices are not supported.
- Only the standard three-byte packet format is decoded. Wheel and extra
  buttons are not implemented.
- Only one demonstration window can be open at a time. Multiple
  simultaneous windows, focus/z-order, taskbar restoration and a compositor
  are not yet implemented.
- Files, Terminal and Settings are kernel-rendered demonstration panels, not
  independent processes or native applications. The Files panel does not yet
  expose the RAM filesystem as a full interactive file manager.
- The i686 Settings panel remains a visual placeholder.
- Runtime behavior must be validated independently on x86_64 and i686 QEMU
  and, ultimately, on physical PS/2-compatible hardware. A successful build
  alone does not establish hardware support.
