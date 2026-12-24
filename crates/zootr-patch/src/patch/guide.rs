//! The guides our pages show, each pointed at a name the game already
//! has: the guide reads the `Guide_` line of that name, which the seed
//! writes.

use super::Patch;
use zootr_hook::Build;

/// Each guide we add: a guide name table entry nothing asks for (a
/// duplicate of `Back`), pointed at a name inside another of the game's
/// strings. Return to Start's [`WARP_GUIDE`](zootr_hook::WARP_GUIDE) reads
/// `Warp` (in `CannotWarp`), the Randomizer tab's sort guides `Key` (in
/// `InputtingKey`) and `Order` (in `UseOrder`). One data word each, the
/// same in every seed.
pub(super) fn guides(b: &Build) -> [Patch; 3] {
    GUIDES.map(|(slot, name)| Patch {
        at: b.funcs.guide_base + GUIDE_NAMES + 4 * slot,
        bytes: name.to_le_bytes().to_vec(),
    })
}

/// From the guide names: their table, and each guide we add with the name
/// it reads. The same in every build
/// (`the_guide_names_lie_alike_in_every_build`).
const GUIDE_NAMES: u32 = 0x68;
const GUIDES: [(u32, u32); 3] = [
    (zootr_hook::WARP_GUIDE, 0x920),
    (zootr_hook::SORT_GUIDE, 0x398),
    (zootr_hook::ORDER_GUIDE, 0x85d),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Release;
    use crate::patch::Hook;
    use std::ffi::CStr;

    /// The names [`GUIDES`] read, and the strings they end.
    const NAMES: [(&str, &str); 3] = [
        ("Warp", "CannotWarp"),
        ("Key", "InputtingKey"),
        ("Order", "UseOrder"),
    ];

    #[test]
    fn the_guide_names_lie_alike_in_every_build() {
        for release in [Release::V111, Release::V100] {
            let Some((_, bytes)) = crate::game::dumped_main(release) else {
                return;
            };
            let base = Hook::of(release).build.funcs.guide_base as usize;
            let name = |at: usize| {
                let ended = CStr::from_bytes_until_nul(&bytes[base + at..]).unwrap();
                ended.to_str().unwrap()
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
            for ((slot, at), (word, whole)) in GUIDES.into_iter().zip(NAMES) {
                let at = at as usize;
                assert_eq!(
                    entry(slot as usize),
                    0,
                    "{release:?}: slot {slot} reads Back"
                );
                assert_eq!(name(at), word, "{release:?}");
                assert_eq!(name(at + word.len() - whole.len()), whole, "{release:?}");
            }
        }
    }
}
