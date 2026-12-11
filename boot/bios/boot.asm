; RUST-OS legacy BIOS boot sector.
; BIOS floppy-emulation image layout: LBA 0 boot sector, LBA 1..30 stage 2,
; LBA 31 reserved, LBA 32 onward kernel ELF.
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
    mov [boot_drive], dl

    ; Load the fixed 30-sector second stage from the emulated floppy.
    mov ax, 0x0800
    mov es, ax
    xor bx, bx
    mov byte [chs_cylinder], 0
    mov byte [chs_head], 0
    mov byte [chs_sector], 2
    mov cx, 30
.read_stage2:
    push cx
    mov ah, 0x02
    mov al, 1
    mov ch, [chs_cylinder]
    mov cl, [chs_sector]
    mov dh, [chs_head]
    mov dl, [boot_drive]
    int 0x13
    jc disk_error
    add bx, 512
    cmp byte [chs_sector], 18
    jne .next_sector
    mov byte [chs_sector], 1
    cmp byte [chs_head], 1
    jne .next_head
    mov byte [chs_head], 0
    inc byte [chs_cylinder]
    jmp .advance
.next_head:
    inc byte [chs_head]
    jmp .advance
.next_sector:
    inc byte [chs_sector]
.advance:
    pop cx
    loop .read_stage2

    mov dl, [boot_drive]
    jmp 0x0800:0x0000

disk_error:
    mov si, error_message
.print_error:
    lodsb
    test al, al
    jz .halt
    mov ah, 0x0E
    mov bx, 0x0007
    int 0x10
    jmp .print_error
.halt:
    cli
    hlt
    jmp .halt

boot_drive db 0
chs_cylinder db 0
chs_head db 0
chs_sector db 0
error_message db 13,10,"RUST-OS: BIOS disk read failed.",13,10,0

times 510 - ($ - $$) db 0
dw 0xAA55
