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

    ; Collect the BIOS E820 map into the shared low-memory handoff area.
    xor ax, ax
    mov es, ax
    mov word [e820_count], 0
    xor ebx, ebx
.e820_next:
    cmp word [e820_count], 64
    jae .e820_done
    mov di, [e820_count]
    imul di, 24
    add di, 0x5100
    mov dword [es:di + 20], 1
    mov eax, 0xE820
    mov edx, 0x534D4150
    mov ecx, 24
    int 0x15
    jc .e820_done
    cmp eax, 0x534D4150
    jne .e820_done
    cmp ecx, 20
    jb .e820_done
    inc word [e820_count]
    test ebx, ebx
    jnz .e820_next
.e820_done:

    ; Switch to 320x200x256 VGA graphics before protected mode.\n    sti\n    mov ax, 0x0013\n    int 0x10\n    cli\n\n    ; A20 fast gate.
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
    ; Build the same fixed-width BootInfo ABI used by the x86_64 loader.
    mov dword [0x5000], 0x54535552
    mov dword [0x5004], 0x4942534F
    mov dword [0x5008], 1
    mov dword [0x500C], 40
    mov dword [0x5010], 0x5100
    mov dword [0x5014], 0
    movzx eax, word [e820_count]
    mov dword [0x5018], eax
    mov dword [0x501C], 24
    mov al, [boot_drive]
    mov byte [0x5020], al

    ; _start receives BootInfo* as its first cdecl argument.
    ; Enter the Rust i686 C ABI with the same stack alignment as a real
    ; call: the callee-entry ESP is 12 modulo 16 (including a dummy return
    ; address), so compiler-generated aligned SSE stack operations are safe.
    mov esp, 0x9EFFC
    mov dword [esp], 0
    mov dword [esp + 4], 0x5000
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
e820_count dw 0
disk_message db 13,10,"RUST-OS i686: kernel disk read failed.",13,10,0

times (30 * 512) - ($ - $$) db 0
