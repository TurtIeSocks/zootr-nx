//! Overworld areas on map files: each of an area's maps is one room, its
//! places the room's parts (overworld reach spec, decisions 1, 2 and 12).
//! Its files sit at the map's leaf under its place (logic layout spec).

use super::folder;

/// The folder of the area map `node` stands in: `kokiri-forest` for
/// either Kokiri Forest map. Derive's scope and the audit go by it.
pub fn area(node: &str) -> String {
    folder(crate::entrances::folder(node))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::map;

    #[test]
    fn both_age_maps_stand_in_one_area() {
        needs_names!();
        for (child, adult) in [
            (map::KOKIRI_FOREST_CHILD, map::KOKIRI_FOREST_ADULT),
            (map::GERUDO_VALLEY_CHILD, map::GERUDO_VALLEY_ADULT),
        ] {
            assert_eq!(area(child.get()), area(adult.get()));
        }
    }
}
