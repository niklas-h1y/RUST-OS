; Minimal legacy-BIOS El Torito boot sector for RUST-OS.
; This stage is intentionally limited to text output. It does not read disk
; sectors, modify storage, or transfer control to an unvalidated image.
; The boot signature is required by legacy BIOS firmware.

BITS 16
ORG 0x7C00

start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    cld
    sti

    mov si, banner
.print:
    lodsb
    test al, al
    jz .halt
    mov ah, 0x0E
    mov bh, 0x00
    mov bl, 0x0F
    int 0x10
    jmp .print

.halt:
    cli
.wait:
    hlt
    jmp .wait

banner:
    db 13, 10
    db "  RUST-OS / LEGACY BIOS BOOT", 13, 10
    db "  --------------------------", 13, 10
    db "  BIOS boot stage started.", 13, 10
    db "  Kernel loading is not implemented yet.", 13, 10
    db "  No disk sectors were read or changed.", 13, 10
    db 13, 10
    db "  Reset the virtual machine to restart.", 13, 10, 0

times 510 - ($ - $$) db 0
dw 0xAA55
