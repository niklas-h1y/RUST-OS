ENTRY(_start)

PHDRS
{
  text PT_LOAD FLAGS(5);
  data PT_LOAD FLAGS(6);
}

SECTIONS
{
  . = 1M;
  .text ALIGN(4K) : { KEEP(*(.text._start)) *(.text .text.*) } :text
  .rodata ALIGN(4K) : { *(.rodata .rodata.*) *(.gcc_except_table .gcc_except_table.*) } :text
  .data ALIGN(4K) : { *(.data .data.*) *(.sdata .sdata.*) *(.got .got.*) *(.got.plt .got.plt.*) *(.igot.plt .igot.plt.*) } :data
  .bss ALIGN(4K) (NOLOAD) : {
    __bss_start = .;
    *(COMMON)
    *(.bss .bss.*)
    *(.sbss .sbss.*)
    __bss_end = .;
  } :data
  . = ALIGN(4K);
  __kernel_end = .;
  /DISCARD/ : { *(.eh_frame .eh_frame.*) *(.comment) *(.note .note.*) }
}
