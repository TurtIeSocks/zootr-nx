//! Overworld areas on map files: each of an area's maps is one room,
//! `<tier>/<area>/map-<map>.toml`, its places the room's parts (overworld
//! reach spec, decisions 1, 2 and 12).

use super::folder;
use crate::rules::vocab::PLACES;

/// The areas whose map files drive logic, by folder (`kokiri-forest`).
/// An area joins once the scorer settles it, and its hand rules stay for
/// the audit until its file is deleted. Each live area's map files are
/// checked against a fresh derive.
pub const LIVE: &[&str] = &[
    "kokiri-forest",
    "lost-wood",
    "sacred-forest-meadow",
    "goron-city",
    "death-mountain-trail",
    "market",
];

/// The folder of the area map `node` stands in: `kokiri-forest` for
/// either Kokiri Forest map.
pub fn area(node: &str) -> String {
    folder(crate::entrances::folder(node))
}

/// The file map `node`'s room is written to.
pub fn file(node: &str) -> String {
    format!("map-{}.toml", folder(node))
}

/// The map node a file named `name` in area folder `area` is for.
pub fn node(area: &str, name: &str) -> Option<String> {
    let stem = name.strip_prefix("map-")?.strip_suffix(".toml")?;
    (PLACES.iter())
        .map(|(_, n)| n.get())
        .find(|n| folder(n) == stem && self::area(n) == area)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::map;

    #[test]
    fn a_map_file_names_its_map_in_its_area() {
        needs_names!();
        let child = map::KOKIRI_FOREST_CHILD.get();
        let forest = area(child);
        assert_eq!(forest, area(map::KOKIRI_FOREST_ADULT.get()));
        assert_eq!(node(&forest, &file(child)).as_deref(), Some(child));
        assert_eq!(node("fake-vale", &file(child)), None);
        assert_eq!(node(&forest, "room-01.toml"), None);
    }

    #[test]
    fn both_valley_maps_name_their_map() {
        needs_names!();
        for map in [map::GERUDO_VALLEY_CHILD, map::GERUDO_VALLEY_ADULT] {
            let valley = area(map.get());
            assert_eq!(node(&valley, &file(map.get())).as_deref(), Some(map.get()));
        }
    }
}
