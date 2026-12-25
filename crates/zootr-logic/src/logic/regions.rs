//! Overworld regions (total entrance shuffle spec, "Overworld regions"),
//! and the names rule files give a place. A hand rule names a region of a
//! map, and the room part that stands for it takes the rule
//! ([`super::rooms::RoomPlaces::region`]).

use crate::entrances::{folder, kebab};
use crate::vocab;

/// A start position as rule files spell it, game ids kept out of them:
/// `FakeVale_FromFakeHill` as `fake-vale-from-fake-hill`, and
/// `FakeVale_FakeHillSide_before` as `fake-vale-fake-hill-side-before`.
pub fn spelled(start: &str) -> String {
    start.split('_').map(kebab).collect::<Vec<_>>().join("-")
}

/// A map's place word without its age: `gerudo-valley` of any copy.
pub(crate) fn bare_map(word: &str) -> &str {
    (["-adult-alternative", "-adult", "-child"].iter())
        .find_map(|age| word.strip_suffix(age))
        .unwrap_or(word)
}

/// The word rule files name `node`'s map by: its place word without the
/// era, `gerudo-valley` for either copy of Gerudo Valley. A made-up node
/// with no place word goes by its folder in kebab case.
pub(crate) fn map_word(node: &str) -> String {
    match vocab::Place::from_name(node).map(vocab::Place::word) {
        Some(word) => bare_map(word).to_owned(),
        None => kebab(folder(node)),
    }
}

/// The map node a place stands in: a room or a region of it, or itself.
pub fn map_of(place: &str) -> &str {
    place.split_once('#').map_or(place, |(map, _)| map)
}

/// The overworld area a place stands in, as `logic sample` names it: its
/// map's Banc folder in kebab case, `kokiri-forest` for either Kokiri
/// Forest map and every region in them.
pub fn area(place: &str) -> String {
    kebab(folder(map_of(place)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Book;

    const VALE: &str = r#"
[[region]]
name = "fake-vale-far-side"
map = "fake-vale"
arrivals = ["fake-vale-from-fake-hill"]

[[region.link]]
to = "fake-vale"
needs = "adult"

[[region]]
name = "fake-vale"
map = "fake-vale"

[[region.link]]
to = "fake-vale-far-side"
needs = "child"
"#;

    #[test]
    fn a_place_is_in_its_maps_area_in_either_era() {
        for place in [
            "FakeVale_Child",
            "FakeVale_Adult#fake-ledge",
            "FakeVale_Adult_Alternative",
        ] {
            assert_eq!(area(place), "fake-vale", "{place}");
        }
    }

    #[test]
    fn a_node_is_spelled_in_kebab_case() {
        assert_eq!(
            spelled("FakeVale_FakeHillSide_before"),
            "fake-vale-fake-hill-side-before"
        );
    }

    #[test]
    fn every_region_is_in_a_map_the_rooms_have() {
        needs_names!();
        let book = Book::built_in().unwrap();
        for region in &book.regions {
            assert!(
                book.rooms.iter().any(|r| map_word(&r.node) == region.map),
                "{}: no map {}",
                region.origin,
                region.map
            );
        }
    }

    #[test]
    fn regions_link_within_their_map() {
        let load =
            |regions: &str| Book::from_files(&[("player/abilities.toml", ""), ("a.toml", regions)]);
        assert!(load(VALE).is_ok());
        let astray = VALE.replace("to = \"fake-vale\"", "to = \"fake-field\"");
        assert!(load(&astray).is_err());
        let claims = VALE.replace(
            "name = \"fake-vale\"\nmap = \"fake-vale\"",
            "name = \"fake-vale\"\nmap = \"fake-vale\"\narrivals = [\"fake-vale-from-fake-field\"]",
        );
        assert!(
            load(&claims).is_err(),
            "the map's own region claims no arrival"
        );
        assert!(load(&format!("{VALE}{VALE}")).is_err());
    }
}
