//! The − menu's Randomizer tab: the pause overlay's preset map and tab
//! sound pick learn its preset, and the header build's − branch builds
//! its four tabs (the hook's `minus_tabs`).

use zootr_hook::Build;
use zootr_hook::entry::{MINUS_HEADER, PRESET_MAP, PRESET_SOUND};

/// Each instruction a `b` goes over, and the hook entry it goes to. Each
/// entry comes back through the slots of [`resumes`], or, for the −
/// header it built, returns from the header build itself.
pub(super) const fn sites(b: &Build) -> [(u32, u32); 3] {
    let r = &b.branches;
    [
        (r.preset_map, PRESET_MAP),
        (r.preset_sound, PRESET_SOUND),
        (r.minus_header, MINUS_HEADER),
    ]
}

/// Where the entries' slots go back to, in the hook's slot order: the
/// header rebuild and the map's store, the default sounds and the
/// per-preset table, and the rest of the game's − branch. The `cmp`s'
/// `b.hi`s are skipped with them.
pub(super) const fn resumes(b: &Build) -> [u32; 5] {
    let r = &b.branches;
    [
        r.preset_map_to,
        r.preset_map + 8,
        r.preset_sound_to,
        r.preset_sound + 8,
        r.minus_header + 4,
    ]
}

/// Checks each site holds the word its entry stands in for, and that the
/// `b.hi` after each `cmp` goes where the table says.
#[cfg(test)]
pub(super) fn words_hold_what_we_expect(main: &[u8], b: &Build) {
    let word = |at: u32| u32::from_le_bytes(main[at as usize..][..4].try_into().unwrap());
    let b_hi = |at: u32, to: u32| 0x5400_0008 | ((to.wrapping_sub(at) / 4) & 0x7_ffff) << 5;
    let r = &b.branches;
    assert_eq!(word(r.preset_map), 0x7100_4c3f, "cmp w1, #0x13");
    assert_eq!(word(r.preset_map - 4), 0xaa01_03f5, "mov x21, x1");
    let hi = r.preset_map + 4;
    assert_eq!(word(hi), b_hi(hi, r.preset_map_to), "b.hi preset_map_to");
    assert_eq!(word(r.preset_sound), 0x7100_4ebf, "cmp w21, #0x13");
    let hi = r.preset_sound + 4;
    assert_eq!(
        word(hi),
        b_hi(hi, r.preset_sound_to),
        "b.hi preset_sound_to"
    );
    assert_eq!(word(r.minus_header), 0x5280_0081, "mov w1, #4");
}
