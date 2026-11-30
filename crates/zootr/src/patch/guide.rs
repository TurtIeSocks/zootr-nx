//! Warp (N64)'s guide line: one data word pointing an unused guide name
//! at the game's own `Warp`.

use zootr_hook::Build;

use super::Patch;

/// The guide Return to Start shows: the guide name table's entry
/// [`WARP_GUIDE`], which nothing asks for, pointed at the `Warp` in the
/// game's `CannotWarp`, so the guide reads its `Warp` line. One data word,
/// the same in every seed.
pub(super) fn warp_guide(b: &Build) -> Patch {
    let at = b.funcs.guide_base + GUIDE_NAMES + 4 * zootr_hook::WARP_GUIDE;
    Patch {
        at,
        bytes: WARP_NAME.to_le_bytes().to_vec(),
    }
}

/// From the guide names: their table, and the `Warp` in `CannotWarp`. The
/// same in every build (`the_guide_names_lie_alike_in_every_build`).
const GUIDE_NAMES: u32 = 0x68;
const WARP_NAME: u32 = 0x920;

#[cfg(test)]
mod tests {
    use super::super::Hook;
    use super::*;
    use crate::game::Release;

    #[test]
    fn the_guide_names_lie_alike_in_every_build() {
        for release in [Release::V111, Release::V100] {
            let Some((_, bytes)) = crate::game::dumped_main(release) else {
                return;
            };
            let base = Hook::of(release).build.funcs.guide_base as usize;
            let name = |at: usize| {
                let s = &bytes[base + at..];
                std::str::from_utf8(&s[..s.iter().position(|&b| b == 0).unwrap()]).unwrap()
            };
            let entry = |i: usize| {
                let at = base + GUIDE_NAMES as usize + 4 * i;
                u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
            };
            assert_eq!(
                [entry(0), entry(1)].map(name),
                ["Back", "Select"],
                "{release:?}"
            );
            assert_eq!(
                name(WARP_NAME as usize - "Cannot".len()),
                "CannotWarp",
                "{release:?}"
            );
        }
    }
}
