//! What a holder with no fixed drop brings to the pool, from its drop table.

use crate::known::{MapName, Name, actor, field as fields, map};
use crate::placed;

/// What a holder with no set drop brings to the pool, as Ship does.
pub(super) const FILLER: &Name = actor::OBJ_HEART;

/// What a holder placed without a fixed drop brings to the pool: what its
/// drop table always gives, Deku seeds in a child's file or arrows in an
/// adult's for a range weapon table. `None` for the rest (a table picking
/// what Link is lowest on, or no table): those bring a [`FILLER`].
pub(super) fn own_drop(table: Option<&str>, file: &str) -> Option<&'static Name> {
    const ALWAYS: [(&Name, &Name); 6] = [
        (fields::DROP_TABLE_OBJ_HEART, actor::OBJ_HEART),
        (
            fields::DROP_TABLE_OBJ_MAGIC_JAR_SMALL,
            actor::OBJ_MAGIC_JAR_SMALL,
        ),
        (fields::DROP_TABLE_OBJ_BOMB, actor::OBJ_BOMB),
        (fields::DROP_TABLE_OBJ_DEKU_STICK, actor::OBJ_DEKU_STICK),
        (fields::DROP_TABLE_OBJ_FAIRY, actor::OBJ_FAIRY),
        (fields::DROP_RUPEE_RED2, actor::OBJ_RUPEE_RED),
    ];
    const RANGE: [&Name; 2] = [
        fields::DROP_TABLE_RANGE_WEAPON_01,
        fields::DROP_TABLE_RANGE_WEAPON_02,
    ];
    let table = table?;
    if let Some((_, item)) = ALWAYS.iter().find(|(t, _)| **t == *table) {
        return Some(item);
    }
    RANGE
        .iter()
        .any(|t| **t == *table)
        .then(|| match child_file(file) {
            true => actor::OBJ_DEKU_SEED,
            false => actor::OBJ_ARROW_BUNDLE_SMALL,
        })
}

/// The dungeons only a child plays, whose files name no age.
const CHILD_DUNGEONS: [&MapName; 4] = [
    map::INSIDE_THE_DEKU_TREE,
    map::DODONGO_CAVERN,
    map::INSIDE_JABU_JABU_BELLY,
    map::BOTTOM_OF_THE_WELL,
];

/// Whether Link is a child in Banc file `file`.
fn child_file(file: &str) -> bool {
    let map = placed::map_of(file);
    placed::era(map).unwrap_or_else(|| CHILD_DUNGEONS.iter().any(|d| **d == *map))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::field;

    #[test]
    fn a_holder_without_a_fixed_drop_brings_what_its_table_gives() {
        needs_names!();
        let file = |map: &MapName| format!("Banc/X/{}_Dynamic.bcett.byml.zs", map.get());
        let (child, adult) = (file(map::GORON_CITY_CHILD), file(map::FOREST_TEMPLE));
        let stick = Some(field::DROP_TABLE_OBJ_DEKU_STICK.get());
        assert_eq!(own_drop(stick, &adult), Some(actor::OBJ_DEKU_STICK));
        let range = Some(field::DROP_TABLE_RANGE_WEAPON_02.get());
        assert_eq!(own_drop(range, &child), Some(actor::OBJ_DEKU_SEED));
        assert_eq!(own_drop(range, &adult), Some(actor::OBJ_ARROW_BUNDLE_SMALL));
        // A child's dungeon names no age.
        assert_eq!(
            own_drop(range, &file(map::DODONGO_CAVERN)),
            Some(actor::OBJ_DEKU_SEED)
        );
        assert_eq!(own_drop(Some("Drop_FakeSupply"), &child), None);
        assert_eq!(own_drop(None, &child), None);
    }
}
