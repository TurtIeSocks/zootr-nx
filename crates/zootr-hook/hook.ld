/* The hook's three pieces, each linked at its offset in main, so every
   pc-relative address (adrp, b, bl) holds once they're written there:
   the cave's code, entry first, then the far code (a function's
   link_section ".far"), what the cave has no room for, and the second
   far room (".far2"), what the first has no room for. No writable data. The build
   script defines __cave, __far and __far2. */
ENTRY(entries)
SECTIONS {
  .text __cave : {
    __hook_start = .;
    KEEP(*(.text.entry))
    *(.text .text.*)
    __code_end = .;
    *(.rodata .rodata.*)
    . = ALIGN(8);
    __hook_end = .;
  }
  .far __far : {
    *(.far)
  }
  .far2 __far2 : {
    *(.far2)
  }
  /DISCARD/ : { *(.comment) *(.eh_frame*) *(.note*) }
}
