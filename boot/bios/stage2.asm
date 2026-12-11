; RUST-OS BIOS stage 2: read the kernel ELF, enter x86_64 long mode,
; map the first GiB, collect E820 memory information and jump to Rust.
BITS 16
ORG 0x8000
%ifndef KERNEL_SECTORS
  %error "KERNEL_SECTORS must be provided by the build"
%endif
%if KERNEL_SECTORS < 1 || KERNEL_SECTORS > 1024
  %error "Kernel must fit in the reserved 512 KiB staging buffer"
%endif
stage2_entry:
    cli
    jmp 0x0000:real_mode_start
real_mode_start:
    xor ax, ax
    mov ds, ax
    mov ss, ax
    mov sp, 0x7C00
    mov [boot_drive], dl

    ; Enter the standard BIOS 320x200x256 graphics mode before protected mode.
    ; The framebuffer at physical 0xA0000 is covered by the bootstrap identity map.
    sti
    mov ax, 0x0013
    int 0x10
    cli
    xor ax, ax
    mov ds, ax
    mov ss, ax
    mov sp, 0x7C00

    mov ax, 0x1000
    mov es, ax
    xor bx, bx
    mov byte [chs_cylinder], 0
    mov byte [chs_head], 1
    mov byte [chs_sector], 15
    mov si, KERNEL_SECTORS
.read_kernel:
    mov ah, 0x02
    mov al, 1
    mov ch, [chs_cylinder]
    mov cl, [chs_sector]
    mov dh, [chs_head]
    mov dl, [boot_drive]
    push bx
    push si
    int 0x13
    pop si
    pop bx
    jc disk_error
    add bx, 512
    jnc .no_segment_wrap
    mov ax, es
    add ax, 0x1000
    mov es, ax
.no_segment_wrap:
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
    dec si
    jnz .read_kernel

    ; BIOS E820 collection is the only new real-mode assembly responsibility.
    xor ax, ax
    mov es, ax
    mov word [e820_count], 0
    xor ebx, ebx
.e820_next:
    mov ax, [e820_count]
    cmp ax, 64
    jae .e820_done
    mov di, ax
    shl di, 4
    mov ax, [e820_count]
    shl ax, 3
    add di, ax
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
    in al, 0x92
    or al, 2
    out 0x92, al
    lgdt [gdt_descriptor]
    mov eax, cr0
    or eax, 1
    mov cr0, eax
    jmp 0x08:protected_mode

disk_error:
    mov si, disk_error_message
.print:
    lodsb
    test al, al
    jz .halt
    mov ah, 0x0E
    mov bx, 0x0007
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
    mov fs, ax
    mov gs, ax
    mov ss, ax
    mov esp, 0x9F000
    ; Fixed 40-byte BootInfo ABI; the map itself was filled by BIOS.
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

    mov edi, 0x90000
    xor eax, eax
    mov ecx, 3072
    rep stosd
    mov dword [0x90000], 0x91003
    mov dword [0x91000], 0x92003
    mov edi, 0x92000
    mov eax, 0x83
    mov ecx, 512
.map_page:
    mov [edi], eax
    mov dword [edi + 4], 0
    add eax, 0x200000
    add edi, 8
    loop .map_page

    ; Enable the architectural state required by compiler-generated SSE/SSE2.
    ; CR0.EM must be clear and CR0.MP set; CR4.OSFXSR and OSXMMEXCPT
    ; advertise OS support for FXSAVE/FXRSTOR and SIMD exceptions.
    mov eax, cr0
    and eax, ~(1 << 2)
    or eax, (1 << 1)
    mov cr0, eax
    mov eax, cr4
    or eax, (1 << 5) | (1 << 9) | (1 << 10)
    mov cr4, eax

    mov ecx, 0xC0000080
    rdmsr
    or eax, 1 << 8
    wrmsr
    mov eax, 0x90000
    mov cr3, eax
    mov eax, cr0
    or eax, 0x80000000
    mov cr0, eax
    jmp 0x18:long_mode_start

BITS 64
long_mode_start:
    mov ax, 0x20
    mov ds, ax
    mov es, ax
    mov ss, ax
    xor ax, ax
    mov fs, ax
    mov gs, ax
    mov rsp, 0x9F000
    cld
    mov rbx, 0x10000
    cmp dword [rbx], 0x464C457F
    jne elf_error
    cmp byte [rbx + 4], 2
    jne elf_error
    cmp byte [rbx + 5], 1
    jne elf_error
    cmp word [rbx + 18], 62
    jne elf_error
    mov r12, [rbx + 24]
    mov rdx, [rbx + 32]
    movzx r11, word [rbx + 56]
    movzx r8, word [rbx + 54]
    add rdx, rbx
.load_segment:
    test r11, r11
    jz .transfer
    cmp dword [rdx], 1
    jne .next_header
    mov rsi, [rdx + 8]
    add rsi, rbx
    mov rdi, [rdx + 24]
    mov r9, [rdx + 32]
    mov r10, [rdx + 40]
    cmp r10, r9
    jb elf_error
    cmp rdi, 0x100000
    jb elf_error
    mov rcx, r9
    rep movsb
    sub r10, r9
    xor eax, eax
    mov rcx, r10
    rep stosb
.next_header:
    add rdx, r8
    dec r11
    jmp .load_segment
.transfer:
    mov rsp, 0x9EFF8            ; SysV ABI entry alignment for Rust _start
    xor rbp, rbp
    mov edi, 0x5000
    jmp r12

elf_error:
    mov rdi, 0xB8000
    mov rsi, elf_error_text
    mov ah, 0x4F
.error_char:
    lodsb
    test al, al
    jz .error_halt
    mov [rdi], ax
    add rdi, 2
    jmp .error_char
.error_halt:
    cli
    hlt
    jmp .error_halt

BITS 16
align 8
gdt_start:
    dq 0x0000000000000000
    dq 0x00CF9A000000FFFF
    dq 0x00CF92000000FFFF
    dq 0x00AF9A000000FFFF
    dq 0x00CF92000000FFFF
gdt_end:
gdt_descriptor:
    dw gdt_end - gdt_start - 1
    dd gdt_start
boot_drive db 0
chs_cylinder db 0
chs_head db 0
chs_sector db 0
e820_count dw 0
disk_error_message db 13,10,"RUST-OS: kernel disk read failed.",13,10,0
elf_error_text db "RUST-OS: invalid kernel ELF / load error",0
times (30 * 512) - ($ - $$) db 0
