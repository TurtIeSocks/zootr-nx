/* The hook's six pieces, each linked at its offset in main, so every
   pc-relative address (adrp, b, bl) holds once they're written there:
   the cave's code, entry first, then the far code (a function's
   link_section ".far"), what the cave has no room for, the second
   far room (".far2"), what the first has no room for, the third
   (".far3"), what the second has no room for, the fourth (".far4"),
   the fifth (".far5") and the sixth (".far6").
   No writable data. The build script defines __cave and __far to
   __far6. __starts, after the third's code, is where the patch writes
   Return to Start's fixed starts. */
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
  /* Below .far5, .far4 and .far3 in main, so before them here:
     sections go in address order. */
  .far6 __far6 : {
    *(.far6)
  }
  /* Below .far4 and .far3 in main, so before them here. */
  .far5 __far5 : {
    *(.far5)
  }
  /* Below .far3 in main, so before it here. */
  .far4 __far4 : {
    *(.far4)
  }
  .far3 __far3 : {
    *(.far3)
    . = ALIGN(4);
    __starts = .;
  }
  /DISCARD/ : { *(.comment) *(.eh_frame*) *(.note*) }
}
