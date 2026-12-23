//! A map by its name: its age, and the files it's made of.

use anyhow::Result;
use ounce_formats::{BymlDoc, paths};
use ounce_romfs::Romfs;

use crate::banc::{BANC_SUFFIX, banc_files, load_banc};

/// The suffix of a map's child copy.
pub const CHILD: &str = "_Child";
/// The suffix of a map's adult copy.
pub const ADULT: &str = "_Adult";

/// Whether `map` is a child copy, an adult copy, or neither. The copy the
/// game swaps one for (`_Alternative`) reads as neither.
pub fn era(map: &str) -> Option<bool> {
    if map.ends_with(CHILD) {
        Some(true)
    } else {
        map.ends_with(ADULT).then_some(false)
    }
}

/// What the names of a map's two halves end in: what stays put, and the
/// rest.
const STATIC: &str = "_Static";
const DYNAMIC: &str = "_Dynamic";

/// The half of `map` whose placements stay put, in folder `area`.
pub fn static_file(area: &str, map: &str) -> String {
    half(area, map, STATIC)
}

/// The half of `map` whose placements come and go, in folder `area`.
pub fn dynamic_file(area: &str, map: &str) -> String {
    half(area, map, DYNAMIC)
}

fn half(area: &str, map: &str, half: &str) -> String {
    format!("Banc/{area}/{map}{half}{BANC_SUFFIX}")
}

/// Whether the banc file `rel` is a map's static half.
pub fn is_static(rel: &str) -> bool {
    paths::stem(rel).ends_with(STATIC)
}

/// Whether the banc file `rel` is a map's dynamic half.
pub fn is_dynamic(rel: &str) -> bool {
    paths::stem(rel).ends_with(DYNAMIC)
}

/// The other half of the map the banc file `rel` is a half of.
pub fn twin(rel: &str) -> String {
    let (from, to) = match is_static(rel) {
        true => (STATIC, DYNAMIC),
        false => (DYNAMIC, STATIC),
    };
    rel.replace(from, to)
}

/// The map the banc file `rel` is a half of: its name less the `_Static`
/// or `_Dynamic` it ends in.
pub fn map_of(rel: &str) -> &str {
    let stem = paths::stem(rel);
    (stem
        .strip_suffix(STATIC)
        .or_else(|| stem.strip_suffix(DYNAMIC)))
    .unwrap_or(stem)
}

/// The banc files `map` is made of, none for a map there isn't.
pub fn files_of(romfs: &Romfs, map: &str) -> Result<Vec<String>> {
    let mut files = banc_files(romfs)?;
    files.retain(|rel| map_of(rel) == map);
    Ok(files)
}

/// The docs of [`files_of`], each read as it's reached.
pub fn docs_of(romfs: &Romfs, map: &str) -> Result<impl Iterator<Item = Result<BymlDoc>>> {
    let files = files_of(romfs, map)?;
    Ok(files.into_iter().map(move |rel| load_banc(romfs, &rel)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_has_two_halves_each_the_others_twin() {
        let (fixed, moving) = (
            static_file("FakeWood", "FakeWood_Adult"),
            dynamic_file("FakeWood", "FakeWood_Adult"),
        );
        assert_eq!(fixed, "Banc/FakeWood/FakeWood_Adult_Static.bcett.byml.zs");
        assert_eq!(moving, "Banc/FakeWood/FakeWood_Adult_Dynamic.bcett.byml.zs");
        assert!(is_static(&fixed) && !is_dynamic(&fixed));
        assert!(is_dynamic(&moving) && !is_static(&moving));
        assert_eq!(
            (twin(&fixed), twin(&moving)),
            (moving.clone(), fixed.clone())
        );
        for rel in [fixed, moving] {
            assert_eq!(map_of(&rel), "FakeWood_Adult");
        }
    }

    #[test]
    fn a_map_named_with_no_half_keeps_its_age() {
        assert_eq!(map_of("FakeWood_Adult"), "FakeWood_Adult");
    }
}
