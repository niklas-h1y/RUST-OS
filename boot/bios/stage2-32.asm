; RUST-OS i686 BIOS stage 2.
; Reads a flat i686 kernel image from floppy-emulated El Torito media,
; enters 32-bit protected mode, copies it to 1 MiB, and transfers control.
BITS 16
ORG 0x8000

%ifndef KERNEL_SECTORS
  %error "KERNEL_SECTORS must be provided"
%endif
%if KERNEL_SECTORS < 1 || KERNEL_SECTORS > 1024
  %error "i686 kernel must fit in the 512 KiB staging area"
%endif

entry:
    cli
    jmp 0x0000:real_start

real_start:
    xor ax, ax
    mov ds, ax
    mov ss, ax
    mov sp, 0x7C00
    mov [boot_drive], dl

    ; Kernel flat binary starts at LBA 32 (CHS 0/1/15).
    mov ax, 0x1000
    mov es, ax
    xor bx, bx
    mov byte [cylinder], 0
    mov byte [head], 1
    mov byte [sector], 15
    mov si, KERNEL_SECTORS
.read:
    mov ah, 0x02
    mov al, 1
    mov ch, [cylinder]
    mov cl, [sector]
    mov dh, [head]
    mov dl, [boot_drive]
    push bx
    push si
    int 0x13
    pop si
    pop bx
    jc disk_error

    add bx, 512
    jnc .no_wrap
    mov ax, es
    add ax, 0x1000
    mov es, ax
.no_wrap:
    cmp byte [sector], 18
    jne .next_sector
    mov byte [sector], 1
    cmp byte [head], 1
    jne .next_head
    mov byte [head], 0
    inc byte [cylinder]
    jmp .advance
.next_head:
    inc byte [head]
    jmp .advance
.next_sector:
    inc byte [sector]
.advance:
    dec si
    jnz .read

    ; A20 fast gate.
    in al, 0x92
    or al, 2
    out 0x92, al
    lgdt [gdt_descriptor]
    mov eax, cr0
    or eax, 1
    mov cr0, eax
    jmp 0x08:protected_mode

disk_error:
    mov si, disk_message
.print:
    lodsb
    test al, al
    jz .halt
    mov ah, 0x0E
    mov bx, 7
    int 0x10
    jmp .print
.halt:
    cli
    hlt
    jmp .halt

BITS 32
protected_mode:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    ; _start is entered by JMP, not CALL. Supply the i686 SysV entry alignment
    ; (ESP = 12 mod 16, as if a return address had been pushed).
    mov esp, 0x9EFFC
    cld

    ; Copy the staged flat kernel from 0x10000 to its linked address 1 MiB.
    mov esi, 0x10000
    mov edi, 0x100000
    mov ecx, KERNEL_BYTES
    rep movsb
    mov eax, 0x100000
    jmp eax

BITS 16
align 8
gdt_start:
    dq 0
    dq 0x00CF9A000000FFFF
    dq 0x00CF92000000FFFF
gdt_end:
gdt_descriptor:
    dw gdt_end - gdt_start - 1
    dd gdt_start

boot_drive db 0
cylinder db 0
head db 0
sector db 0
disk_message db 13,10,"RUST-OS i686: kernel disk read failed.",13,10,0

times (30 * 512) - ($ - $$) db 0
