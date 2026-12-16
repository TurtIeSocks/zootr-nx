//! The tunnel between Goron City and the Lost Woods, in a randomizer: one
//! door each way.
//!
//! Each side has two doors at the same spot, one made while the rock at
//! the city's end is whole (`_before`), the other once it's broken
//! (`_after`). They differ only in the arrival point they lead to. A map
//! change starts its arrival from the door bearing the arrival point's
//! name, so a shuffled exit landing at a twin whose door the rock's state
//! left unmade hung on a black screen (live, 2026-12-01).
//!
//! A randomizer makes the `_before` doors always and the `_after` ones never,
//! and the entrance table leaves the `_after` doors out, so nothing leads
//! to their arrivals. Both of the city's arrivals are behind the rock, and
//! the Lost Woods' two share one spot, so Link lands where he would have.
//! The rock still breaks as before.

use anyhow::Result;
use ounce_formats::{ModBuilder, Romfs};

use crate::graphs::{entrance_sets_made, logic};
use crate::known::{Name, field, map};

/// Each side's group, with its `_before` and `_after` entrance sets.
const GROUPS: [(&Name, [&Name; 2]); 2] = [
    (
        map::GORON_CITY_COMMON_2AA4,
        [
            field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_3A59,
            field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_D177,
        ],
    ),
    (
        map::LOST_WOOD_COMMON_91CD,
        [
            field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_FF20,
            field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_D839,
        ],
    ),
];

/// The `_after` doors, by name.
const UNMADE: [&Name; 2] = [
    field::GORON_CITY_LOST_WOOD_SIDE_AFTER,
    field::LOST_WOOD_GORON_CITY_SIDE_AFTER,
];

/// Whether the door named `name` is one the seed never makes, which the
/// world's exits and the entrance table leave out.
pub fn unmade(name: &str) -> bool {
    UNMADE.iter().any(|n| name == **n)
}

/// Writes both sides' groups with one door each. Both ages' maps run them.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    for (group, [before, after]) in GROUPS {
        let module = logic(group);
        let one = entrance_sets_made(&romfs.read(&module)?, &[(before, true), (after, false)])?;
        builder.write(&module, &one)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, Value};

    use super::*;

    #[test]
    fn each_side_makes_its_before_door_and_never_its_after_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let class = field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_LOGIC_MODULE;
        for (group, [before, after]) in GROUPS {
            let module = logic(group);
            let new = entrance_sets_made(
                &romfs.read(&module).unwrap(),
                &[(before, true), (after, false)],
            )
            .unwrap();
            let g = Graph::parse(&new).unwrap();
            for (set, made) in [(before, true), (after, false)] {
                let at = crate::graphs::node(&g, (class, field::INSTANCE_NAME), set).unwrap();
                let reads = |input: &Name| {
                    let i = (g.nodes[at].inputs.iter())
                        .find(|i| i.name == *input)
                        .unwrap();
                    assert!(i.sources.is_empty(), "{set}'s {input} still reads a link");
                    i.value.clone()
                };
                assert_eq!(reads(field::PREFAB_ALL_CREATE), Value::Bool(made), "{set}");
                assert_eq!(reads(field::PREFAB_ALL_DELETE), Value::Bool(false), "{set}");
            }
        }
    }

    #[test]
    fn one_exit_goes_each_way_through_the_tunnel() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = crate::entrances::Table::read(&romfs).unwrap();
        let ways = ["goron-city>lost-wood", "lost-wood>goron-city"];
        let mut ids: Vec<&str> = (table.exits().iter())
            .map(|e| e.id.as_str())
            .filter(|id| ways.iter().any(|w| id.starts_with(w)))
            .collect();
        ids.sort_unstable();
        assert_eq!(ids, ways);
    }
}
