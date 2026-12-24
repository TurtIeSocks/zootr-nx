//! Entrance shuffle (total entrance shuffle spec): where each exit leads.
//! An exit keeps its place, its leaving scene and its rule, and takes the
//! destination of the exit it stands in for. Coupled, an exit and its way
//! back move together; decoupled, each rolls on its own. Every kind shares
//! one model: the [`Table`] of exits and the [`Entrances`] that move them.

use anyhow::{Context, Result};
use ounce_formats::{Byml, Fields};

use crate::checks::{self, DYNAMIC, actors_mut, str_field};
use crate::dungeon::Dungeon;
use crate::known::{ActorName, Name, actor, field};
use crate::settings::DungeonEntrances;
use crate::world::node_of;

pub mod blows;
pub mod boss;
pub mod bridge;
pub mod doorstep;
pub mod goron;
pub mod grotto_door;
pub mod grotto_seen;
pub mod grottos;
pub mod interiors;
pub mod intros;
pub mod landing;
pub mod leave;
pub mod let_out;
pub mod locks;
mod made;
pub mod quests;
pub mod reveal;
mod roll;
mod spawns;
pub mod starter;
mod table;
pub mod warps;

pub use roll::{Entrances, Shuffle};
pub use spawns::{LEAVE_AREAS, LEAVE_CHECKS, Pool as SpawnPool, SpawnPins, Spawns, Start, leaves};
use table::block_of;
pub use table::{Block, Exit, Kind, Table, folder, kebab, public};
pub use warps::{Landing, OWLS, Warps};

const DOOR_ACTOR: &ActorName = actor::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR;

/// The fields that say where a door leads. A moved door takes all of them
/// from the door it stands in for, and drops any that one lacks. The init
/// event is the destination's first-arrival scene, so it moves too.
pub const BLOCK: [&Name; 7] = [
    field::NEXT_BANC_PARAM_NAME_CHILD,
    field::NEXT_BANC_PARAM_NAME_ADULT,
    field::NEXT_START_POS_NAME,
    field::NEXT_EVENT_NAME,
    field::IS_ALTERNATIVE_GAME_DATA_BOOL,
    field::INIT_EVENT_NAME,
    field::INIT_EVENT_FLAG,
];

/// The dungeons whose doors `mode` shuffles.
pub fn pool(mode: DungeonEntrances) -> &'static [Dungeon] {
    match mode {
        DungeonEntrances::Off => &[],
        DungeonEntrances::On => Dungeon::ALL.split_last().map_or(&[], |(_, rest)| rest),
        DungeonEntrances::OnGanon => Dungeon::ALL,
    }
}

/// Which way a door goes: into what `T` names or out of it, a dungeon
/// unless it says a room ([`interiors`], [`grottos`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role<T = Dungeon> {
    /// The world side of a dungeon's front door.
    Into(T),
    /// A dungeon's front exit.
    OutOf(T),
}

impl<T: Copy> Role<T> {
    fn of(self) -> T {
        match self {
            Role::Into(d) | Role::OutOf(d) => d,
        }
    }

    /// The way back.
    pub fn back(self) -> Self {
        match self {
            Role::Into(d) => Role::OutOf(d),
            Role::OutOf(d) => Role::Into(d),
        }
    }
}

impl Role {
    pub fn dungeon(self) -> Dungeon {
        self.of()
    }
}

impl Role<usize> {
    /// The room, by its place in its table.
    pub fn room(self) -> usize {
        self.of()
    }
}

/// The `Dynamic` of a door actor.
fn door_of_actor(actor: &Byml) -> Option<&Byml> {
    (str_field(actor, checks::GYAML) == Some(&**DOOR_ACTOR))
        .then(|| actor.look(DYNAMIC))
        .flatten()
}

/// What a door in map `node`, into one of `to` at `start`, is to the
/// dungeon shuffle. Doors are told apart by where they land, so a dungeon's
/// other ways out (the Spirit Temple's hands, the Ice Cavern's backdoor)
/// stay put.
pub fn role<'a>(node: &str, to: impl IntoIterator<Item = &'a str>, start: &str) -> Option<Role> {
    let to: Vec<&str> = to.into_iter().collect();
    Dungeon::ALL.iter().find_map(|&d| {
        let map = d.name().get();
        if node == map {
            (start == d.outside().get()).then_some(Role::OutOf(d))
        } else {
            (to.contains(&map) && start == d.inside().get()).then_some(Role::Into(d))
        }
    })
}

/// A logic group's entry: placement `hash` as its graph's node `id` at
/// `path`.
fn referring(id: &str, path: &str, hash: u64) -> Byml {
    Byml::from_iter([
        ("Id", Byml::from(id)),
        ("Path", path.into()),
        (field::REFERENCE.get(), Byml::U64(hash)),
    ])
}

/// Each logic group's references in the Banc `root`.
fn references_mut(root: &mut Byml) -> Result<impl Iterator<Item = &mut Vec<Byml>>> {
    let groups = root.as_mut_map()?.get_mut(field::AI_GROUPS.get());
    let groups = groups.context("no logic groups")?.as_mut_array()?;
    Ok(
        (groups.iter_mut()).filter_map(|g| match g.as_mut_map().ok()?.get_mut("References") {
            Some(Byml::Array(refs)) => Some(refs),
            _ => None,
        }),
    )
}

/// Points each door in Banc `file` where `entrances` says, with `table`'s
/// blocks (the writer's copy, its arrival events renamed by the reveal).
/// Returns how many changed.
pub fn rewrite(file: &str, root: &mut Byml, entrances: &Entrances, table: &Table) -> Result<usize> {
    let (node, eras) = node_of(file);
    let mut moved = 0;
    for actor in actors_mut(root)? {
        let Some(dynamic) = door_of_actor(actor) else {
            continue;
        };
        let Some(exit) = table.find_door(&node, actor, dynamic) else {
            continue;
        };
        let target = entrances.target(&table.exit(exit).id);
        let target = table.index(target).context("a target not in the table")?;
        // A map with no era boots a marker for a target landing by age.
        let marked = (eras.len() > 1)
            .then(|| landing::marked(table, target))
            .flatten();
        let block = match &marked {
            Some(b) => b,
            None => table.exit(target).landing(table.exit(exit).copy_in(&node)),
        };
        if block_of(dynamic) == *block {
            continue;
        }
        let dynamic = (actor.as_mut_map()?)
            .get_mut(DYNAMIC)
            .context("a door with no Dynamic")?
            .as_mut_map()?;
        for (&key, value) in BLOCK.iter().zip(block) {
            let key: &str = key;
            match value {
                Some(v) => dynamic.insert(key.into(), v.clone()),
                None => dynamic.remove(key),
            };
        }
        moved += 1;
    }
    Ok(moved)
}

#[cfg(any(test, feature = "fixture"))]
pub mod fixture;

#[cfg(test)]
mod tests {
    use super::fixture::{doors_in, files};
    use super::roll::tests::{beside, overworld};
    use super::*;
    use crate::checks::{actors, load_banc};
    use crate::known::map;
    use crate::rng::Rng;

    #[test]
    fn a_door_into_gerudo_fortress_lands_child_in_the_valley() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let into = |start: &Name| {
            table
                .exits()
                .iter()
                .find(|e| e.start() == start.get())
                .unwrap()
        };
        let gate = into(field::GERUDO_FORTRESS_FROM_GERUDO_VALLEY);
        let way = (table.exits().iter())
            .find(|e| e.id.starts_with("kakariko-village>hyrule-field"))
            .unwrap();
        let led = Entrances::led(&table, &[(way.id.as_str(), gate.id.as_str())]);
        let starts = |node: &Name| -> Vec<String> {
            let doors = doors_in(&romfs, node, &led, &table);
            doors.into_iter().map(|d| d[2].clone()).collect()
        };
        let child = starts(map::KAKARIKO_VILLAGE_CHILD);
        assert!(
            child.contains(&field::GERUDO_VALLEY_ENTRANCE.to_string()),
            "{child:?}"
        );
        let adult = starts(map::KAKARIKO_VILLAGE_ADULT);
        assert!(
            adult.contains(&field::GERUDO_FORTRESS_FROM_GERUDO_VALLEY.to_string()),
            "{adult:?}"
        );
        assert!(!child.contains(&field::GERUDO_FORTRESS_FROM_GERUDO_VALLEY.to_string()));
    }

    #[test]
    fn a_swapped_door_leads_into_the_other_dungeon_and_back_out() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let doors = Entrances::swapped(&table, Dungeon::DekuTree, Dungeon::FireTemple);
        let fire = map::FIRE_TEMPLE.to_string();
        let kokiri = doors_in(&romfs, map::KOKIRI_FOREST_CHILD, &doors, &table);
        assert!(
            kokiri
                .iter()
                .any(|d| d[0] == fire && d[1] == fire && d[2] == fire),
            "{kokiri:?}"
        );
        let out = doors_in(&romfs, map::FIRE_TEMPLE, &doors, &table);
        let back = [
            map::KOKIRI_FOREST_CHILD.to_string(),
            map::KOKIRI_FOREST_ADULT.to_string(),
            field::FRONT_DEKU_TREE.to_string(),
        ];
        assert_eq!(out.len(), 1);
        assert_eq!(out[0][..3], back[..]);
        let crater = doors_in(&romfs, map::DEATH_MOUNTAIN_CRATER_ADULT, &doors, &table);
        let deku = map::INSIDE_THE_DEKU_TREE.to_string();
        assert!(
            crater
                .iter()
                .any(|d| d[1] == deku && d[2] == **field::ENTRANCE)
        );
        assert!(crater.iter().all(|d| d[1] != fire), "{crater:?}");
    }

    #[test]
    fn a_moved_door_brings_its_dungeons_first_arrival_scene() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let init = BLOCK
            .iter()
            .position(|f| **f == **field::INIT_EVENT_FLAG)
            .unwrap();
        let vanilla = doors_in(
            &romfs,
            map::DEATH_MOUNTAIN_CRATER_ADULT,
            &Entrances::default(),
            &table,
        );
        let fire = vanilla
            .iter()
            .find(|d| d[2] == map::FIRE_TEMPLE.get())
            .unwrap();
        assert_ne!(fire[init], "-");
        let kokiri = doors_in(
            &romfs,
            map::KOKIRI_FOREST_CHILD,
            &Entrances::swapped(&table, Dungeon::DekuTree, Dungeon::FireTemple),
            &table,
        );
        assert!(
            kokiri
                .iter()
                .any(|d| d[2] == map::FIRE_TEMPLE.get() && d[init] == fire[init]),
            "{kokiri:?}"
        );
    }

    #[test]
    fn a_moved_exit_drops_the_fields_its_new_door_lacks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let doors = Entrances::swapped(&table, Dungeon::DekuTree, Dungeon::BottomOfTheWell);
        let alternative = |node: &str| -> Vec<bool> {
            let mut out = Vec::new();
            for file in files(&romfs, node) {
                let mut doc = load_banc(&romfs, &file).unwrap();
                rewrite(&file, &mut doc.root, &doors, &table).unwrap();
                for d in actors(&doc.root).unwrap().iter().filter_map(door_of_actor) {
                    out.push(str_field(d, field::IS_ALTERNATIVE_GAME_DATA_BOOL).is_some());
                }
            }
            out
        };
        // The Deku Tree's exit leads to Kakariko and takes its burning copy's
        // switch. The Well's leads to Kokiri Forest and loses it.
        assert_eq!(alternative(map::INSIDE_THE_DEKU_TREE), [true]);
        assert_eq!(alternative(map::BOTTOM_OF_THE_WELL), [false]);
    }

    #[test]
    fn hands_and_backdoors_keep_their_targets() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let doors = Entrances::swapped(&table, Dungeon::SpiritTemple, Dungeon::IceCavern);
        for (node, outside) in [
            (map::SPIRIT_TEMPLE, map::DESERT_COLOSSUS_CHILD),
            (map::ICE_CAVERN, map::ZORA_FOUNTAIN_CHILD),
        ] {
            let exits = doors_in(&romfs, node, &doors, &table);
            let kept = exits.iter().filter(|d| d[0] == **outside).count();
            assert_eq!(kept, exits.len() - 1, "{node}: {exits:?}");
        }
    }

    #[test]
    fn a_coupled_overworld_roll_rewrites_both_eras_and_leads_back() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let e = Entrances::roll(&table, overworld(false), &[], &mut Rng::new(4)).unwrap();
        assert_coupled_in(&table, &e);
        let (mut moved, mut ages) = (0, std::collections::BTreeSet::new());
        for file in checks::banc_files(&romfs).unwrap() {
            let mut doc = load_banc(&romfs, &file).unwrap();
            let doors = rewrite(&file, &mut doc.root, &e, &table).unwrap();
            moved += doors;
            // A file of one age alone says which age's doors moved.
            if doors > 0
                && let [age] = node_of(&file).1[..]
            {
                ages.insert(age);
            }
        }
        assert!(moved > 40, "{moved} doors moved");
        assert_eq!(ages.len(), 2, "both ages' files: {ages:?}");
    }

    /// [`assert_coupled`] over the shuffled exits only: the data's fixed
    /// exits have no way back.
    fn assert_coupled_in(table: &Table, e: &Entrances) {
        for (i, exit) in table.exits().iter().enumerate() {
            if exit.kind == Kind::Overworld {
                let there = beside(table, e, i);
                assert_eq!(beside(table, e, there), i, "{} doesn't lead back", exit.id);
            }
        }
    }
}
