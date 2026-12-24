/* Room for the stubs patch_cemu_ops.py writes over this after linking: three
 * instructions for each `crnand` in the program (CEMU-01). */
    .section .text.c2_cemu_stubs, "ax", @progbits
    .balign 4
    .globl c2_cemu_stubs
    .type c2_cemu_stubs, @function
c2_cemu_stubs:
    .space 4096
    .size c2_cemu_stubs, . - c2_cemu_stubs
