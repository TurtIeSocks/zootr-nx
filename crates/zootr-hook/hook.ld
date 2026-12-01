/* The hook's four pieces, each linked at its offset in main, so every
   pc-relative address (adrp, b, bl) holds once they're written there:
   the cave's code, entry first, then the far code (a function's
   link_section ".far"), what the cave has no room for, the second
   far room (".far2"), what the first has no room for, and the third
   (".far3"), what the second has no room for. No writable data. The build
   script defines __cave, __far, __far2 and __far3. __starts, after the
   third's code, is where the patch writes Return to Start's fixed starts. */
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
  .far3 __far3 : {
    *(.far3)
    . = ALIGN(4);
    __starts = .;
  }
  /DISCARD/ : { *(.comment) *(.eh_frame*) *(.note*) }
}
