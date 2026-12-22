//! Entrance shuffle (total entrance shuffle spec): where each exit leads.
//! An exit keeps its place, its leaving scene and its rule, and takes the
//! destination of the exit it stands in for. Coupled, an exit and its way
//! back move together; decoupled, each rolls on its own. Every kind shares
//! one model: the [`Table`] of exits and the [`Entrances`] that move them.

use anyhow::{Context, Result};
use ounce_formats::Byml;

use crate::checks::{self, DYNAMIC, actors_mut, str_field};
use crate::known::{Name, field, map};
use crate::settings::DungeonEntrances;
use crate::world::node_of;

pub mod blows;
pub mod boss;
pub mod bridge;
pub mod doorstep;
pub mod grotto_door;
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
pub(crate) mod warps;

pub use roll::{Entrances, Shuffle};
pub use spawns::{LEAVE_AREAS, LEAVE_CHECKS, Pool as SpawnPool, SpawnPins, Spawns, Start, leaves};
use table::block_of;
pub use table::{Block, Exit, Kind, Table, folder, kebab, public};
pub use warps::{Landing, OWLS, Warps, captions as warp_captions, write as write_warps};

const DOOR_ACTOR: &Name = field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR;

/// The fields that say where a door leads. A moved door takes all of them
/// from the door it stands in for, and drops any that one lacks. The init
/// event is the destination's first-arrival scene, so it moves too.
const BLOCK: [&Name; 7] = [
    field::NEXT_BANC_PARAM_NAME_CHILD,
    field::NEXT_BANC_PARAM_NAME_ADULT,
    field::NEXT_START_POS_NAME,
    field::NEXT_EVENT_NAME,
    field::IS_ALTERNATIVE_GAME_DATA_BOOL,
    field::INIT_EVENT_NAME,
    field::INIT_EVENT_FLAG,
];

/// A dungeon and its front door.
pub struct Dungeon {
    /// As `--door` and the spoiler name it.
    pub id: &'static str,
    pub label: &'static str,
    /// Where its door stands.
    pub door: &'static str,
    pub node: &'static Name,
    /// Where the front door lands inside.
    pub(crate) inside: &'static Name,
    /// Where the front exit lands outside.
    outside: &'static Name,
    /// Its boss's room, which logic lets either era reach once doors move.
    pub boss: Option<&'static Name>,
}

/// Ganon's Castle last: only `on-ganon` shuffles it.
pub const DUNGEONS: [Dungeon; 12] = [
    Dungeon {
        id: "deku-tree",
        label: "Deku Tree",
        door: "Kokiri Forest",
        node: map::INSIDE_THE_DEKU_TREE,
        inside: field::ENTRANCE,
        outside: field::FRONT_DEKU_TREE,
        boss: Some(map::GOHMA_STAGE),
    },
    Dungeon {
        id: "dodongos-cavern",
        label: "Dodongo's Cavern",
        door: "Death Mountain Trail",
        node: map::DODONGO_CAVERN,
        inside: field::DODONGO_CAVERN_MOUNTAIN_TRAIL_SIDE,
        outside: field::MOUNTAIN_TRAIL_DODONGO_CAVERN_SIDE,
        boss: Some(map::DODONGO_STAGE),
    },
    Dungeon {
        id: "jabu-jabu",
        label: "Jabu-Jabu's Belly",
        door: "Zora's Fountain",
        node: map::INSIDE_JABU_JABU_BELLY,
        inside: field::INSIDE_JABU_JABU_BELLY_FROM_ZORA_FOUNTAIN,
        outside: field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY,
        boss: Some(map::BARINADE_STAGE),
    },
    Dungeon {
        id: "forest-temple",
        label: "Forest Temple",
        door: "Sacred Forest Meadow",
        node: map::FOREST_TEMPLE,
        inside: map::FOREST_TEMPLE,
        outside: field::OUTSIDE_OF_FOREST_TEMPLE,
        boss: Some(map::PHANTOM_GANON_STAGE),
    },
    Dungeon {
        id: "fire-temple",
        label: "Fire Temple",
        door: "Death Mountain Crater",
        node: map::FIRE_TEMPLE,
        inside: map::FIRE_TEMPLE,
        outside: field::OUTSIDE_OF_FIRE_TEMPLE,
        boss: Some(map::VOLVAGIA_STAGE),
    },
    Dungeon {
        id: "water-temple",
        label: "Water Temple",
        door: "Lake Hylia",
        node: map::WATER_TEMPLE,
        inside: field::WATER_TEMPLE_FROM_LAKE_HYLIA,
        outside: field::OUTSIDE_OF_WATER_TEMPLE,
        boss: Some(map::MORPHA_STAGE),
    },
    Dungeon {
        id: "shadow-temple",
        label: "Shadow Temple",
        door: "Graveyard",
        node: map::SHADOW_TEMPLE,
        inside: field::ENTRANCE,
        outside: field::GRAVE_YARD_SHADOW_TEMPLE_SIDE,
        boss: Some(map::BONGO_BONGO_STAGE),
    },
    Dungeon {
        id: "spirit-temple",
        label: "Spirit Temple",
        door: "Desert Colossus",
        node: map::SPIRIT_TEMPLE,
        inside: field::SPIRIT_TEMPLE_ENTRANCE,
        outside: field::DESERT_COLOSSUS_FROM_SPIRIT_TEMPLE_ENTRANCE,
        boss: Some(map::TWINROVA_STAGE),
    },
    Dungeon {
        id: "bottom-of-the-well",
        label: "Bottom of the Well",
        door: "Kakariko Village",
        node: map::BOTTOM_OF_THE_WELL,
        inside: field::WELL_KAKARIKO_SIDE,
        outside: field::KAKARIKO_WELL_SIDE,
        boss: None,
    },
    Dungeon {
        id: "ice-cavern",
        label: "Ice Cavern",
        door: "Zora's Fountain",
        node: map::ICE_CAVERN,
        inside: field::ICE_CAVERN_FROM_ZORA_FOUNTAIN,
        outside: field::ZORA_FOUNTAIN_FROM_ICE_CAVERN,
        boss: None,
    },
    Dungeon {
        id: "gerudo-training-ground",
        label: "Gerudo Training Ground",
        door: "Gerudo's Fortress",
        node: map::GERUDO_TRAINING_GROUND,
        inside: field::GERUDO_TRAINING_GROUND_FROM_GERUDO_FORTRESS,
        outside: field::GERUDO_FORTRESS_FROM_GERUDO_TRAINING_GROUND,
        boss: None,
    },
    Dungeon {
        id: "ganons-castle",
        label: "Ganon's Castle",
        door: "Ganon's Castle grounds",
        node: map::INSIDE_GANON_CASTLE,
        inside: field::ENTRANCE,
        outside: field::GANON_CASTLE_ENTRANCE_FROM_INSIDE,
        boss: Some(map::GANONDORF_STAGE),
    },
];

/// The dungeon `id` names, by its index in [`DUNGEONS`].
#[cfg(test)]
fn index(id: &str) -> Result<usize> {
    DUNGEONS.iter().position(|d| d.id == id).with_context(|| {
        let ids: Vec<&str> = DUNGEONS.iter().map(|d| d.id).collect();
        format!("no dungeon {id}: one of {}", ids.join(", "))
    })
}

/// The doors `mode` shuffles, by index in [`DUNGEONS`].
pub fn pool(mode: DungeonEntrances) -> std::ops::Range<usize> {
    match mode {
        DungeonEntrances::Off => 0..0,
        DungeonEntrances::On => 0..DUNGEONS.len() - 1,
        DungeonEntrances::OnGanon => 0..DUNGEONS.len(),
    }
}

/// What a door is to the dungeon shuffle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// The world side of a dungeon's front door.
    Into(usize),
    /// A dungeon's front exit.
    OutOf(usize),
}

impl Role {
    pub fn dungeon(self) -> usize {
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

/// The `Dynamic` of a door actor.
fn door_of_actor(actor: &Byml) -> Option<&Byml> {
    (str_field(actor, checks::GYAML) == Some(&**DOOR_ACTOR))
        .then(|| actor.as_map().ok()?.get(DYNAMIC))
        .flatten()
}

/// What a door in map `node`, into one of `to` at `start`, is to the
/// dungeon shuffle. Doors are told apart by where they land, so a dungeon's
/// other ways out (the Spirit Temple's hands, the Ice Cavern's backdoor)
/// stay put.
pub fn role<'a>(node: &str, to: impl IntoIterator<Item = &'a str>, start: &str) -> Option<Role> {
    let to: Vec<&str> = to.into_iter().collect();
    DUNGEONS.iter().enumerate().find_map(|(i, d)| {
        if node == &**d.node {
            (start == &**d.outside).then_some(Role::OutOf(i))
        } else {
            (to.contains(&&**d.node) && start == &**d.inside).then_some(Role::Into(i))
        }
    })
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

#[cfg(test)]
mod tests {
    use ounce_romfs::Romfs;

    use super::roll::tests::{beside, overworld};
    use super::*;
    use crate::checks::{actors, load_banc};
    use crate::rng::Rng;
    use crate::settings::Setting;

    /// Each Banc file of `node`'s maps.
    fn files(romfs: &Romfs, node: &str) -> Vec<String> {
        (checks::banc_files(romfs).unwrap().into_iter())
            .filter(|f| node_of(f).0 == node)
            .collect()
    }

    /// The doors in `node`'s maps after `entrances` rewrites them: each
    /// one's [`BLOCK`] fields, `-` for one it lacks.
    fn doors_in(
        romfs: &Romfs,
        node: &str,
        entrances: &Entrances,
        table: &Table,
    ) -> Vec<[String; BLOCK.len()]> {
        let mut out = Vec::new();
        for file in files(romfs, node) {
            let mut doc = load_banc(romfs, &file).unwrap();
            rewrite(&file, &mut doc.root, entrances, table).unwrap();
            for d in actors(&doc.root).unwrap().iter().filter_map(door_of_actor) {
                out.push(std::array::from_fn(|i| {
                    str_field(d, BLOCK[i]).unwrap_or("-").to_owned()
                }));
            }
        }
        out
    }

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

    /// The Saria skip's first arrival rides the field's bridge landing: a
    /// door led there boots it the first time, and the forest's own door
    /// keeps it when it leads home.
    #[test]
    fn a_door_into_the_fields_bridge_landing_boots_its_first_arrival() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut table = Table::read(&romfs).unwrap();
        let skips = crate::settings::Skips {
            saria: true,
            ..Default::default()
        };
        crate::cutscenes::doors(&skips, &mut table).unwrap();
        let bridge = (table.exits().iter())
            .find(|e| e.name == field::LOST_WOOD_BRIDGE_FRONT_OF_HYRULE_FIELD.get())
            .unwrap();
        let way = (table.exits().iter())
            .find(|e| e.id.starts_with("kakariko-village>hyrule-field"))
            .unwrap();
        let led = Entrances::led(&table, &[(way.id.as_str(), bridge.id.as_str())]);
        let first = |d: &[String; BLOCK.len()]| [d[5].clone(), d[6].clone()];
        let arrival = crate::known::scene::SY_BANC_CHANGE_ARRIVE_HYRULE_FIELD.to_string();
        let want = [arrival.clone(), crate::cutscenes::played_flag(&arrival)];
        for node in [map::KAKARIKO_VILLAGE_CHILD, map::KOKIRI_FOREST_CHILD] {
            let doors = doors_in(&romfs, node, &led, &table);
            assert!(doors.iter().any(|d| first(d) == want), "{node}: {doors:?}");
        }
        let plain = Table::read(&romfs).unwrap();
        let doors = doors_in(&romfs, map::KAKARIKO_VILLAGE_CHILD, &led, &plain);
        assert!(!doors.iter().any(|d| first(d) == want), "{doors:?}");
    }

    /// The Jabu-Jabu open preset's first arrival rides the door into his
    /// belly: a door led there boots it the first time, and his mouth
    /// keeps it when it leads home.
    #[test]
    fn a_door_into_jabus_belly_boots_the_open_presets_first_arrival() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut table = Table::read(&romfs).unwrap();
        let on = [Setting::JabuOpen.word().to_string()].into();
        crate::presets::doors(&on, &mut table).unwrap();
        let mouth = (table.exits().iter())
            .find(|e| e.name == field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY.get())
            .unwrap();
        let way = (table.exits().iter())
            .find(|e| e.id.starts_with("kakariko-village>hyrule-field"))
            .unwrap();
        let led = Entrances::led(&table, &[(way.id.as_str(), mouth.id.as_str())]);
        let first = |d: &[String; BLOCK.len()]| [d[5].clone(), d[6].clone()];
        let arrival = crate::known::flow::GET_STONE_OF_WATER_ARRIVE_JABU_JABU_BELLY.to_string();
        let want = [arrival.clone(), crate::cutscenes::played_flag(&arrival)];
        for node in [map::KAKARIKO_VILLAGE_CHILD, map::ZORA_FOUNTAIN_CHILD] {
            let doors = doors_in(&romfs, node, &led, &table);
            assert!(doors.iter().any(|d| first(d) == want), "{node}: {doors:?}");
        }
        // Without the preset no door boots it, nor with Ruto met already.
        let met = [Setting::JabuOpen, Setting::RutoInJabu];
        for on in [vec![], met.map(|s| s.to_string()).to_vec()] {
            let mut plain = Table::read(&romfs).unwrap();
            crate::presets::doors(&on.iter().cloned().collect(), &mut plain).unwrap();
            let doors = doors_in(&romfs, map::KAKARIKO_VILLAGE_CHILD, &led, &plain);
            assert!(!doors.iter().any(|d| first(d) == want), "{on:?}: {doors:?}");
        }
    }

    #[test]
    fn a_swapped_door_leads_into_the_other_dungeon_and_back_out() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let doors = Entrances::swapped(&table, "deku-tree", "fire-temple");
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
        let fire = vanilla.iter().find(|d| d[2] == **map::FIRE_TEMPLE).unwrap();
        assert_ne!(fire[init], "-");
        let kokiri = doors_in(
            &romfs,
            map::KOKIRI_FOREST_CHILD,
            &Entrances::swapped(&table, "deku-tree", "fire-temple"),
            &table,
        );
        assert!(
            kokiri
                .iter()
                .any(|d| d[2] == **map::FIRE_TEMPLE && d[init] == fire[init]),
            "{kokiri:?}"
        );
    }

    #[test]
    fn a_moved_exit_drops_the_fields_its_new_door_lacks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let doors = Entrances::swapped(&table, "deku-tree", "bottom-of-the-well");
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
        let doors = Entrances::swapped(&table, "spirit-temple", "ice-cavern");
        for (node, outside) in [
            (map::SPIRIT_TEMPLE, map::DESERT_COLOSSUS_CHILD),
            (map::ICE_CAVERN, map::ZORA_FOUNTAIN_CHILD),
        ] {
            let exits = doors_in(&romfs, node, &doors, &table);
            let kept = exits.iter().filter(|d| d[0] == **outside).count();
            assert_eq!(kept, exits.len() - 1, "{}: {exits:?}", &**node);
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
        let mut moved = 0;
        for file in checks::banc_files(&romfs).unwrap() {
            let mut doc = load_banc(&romfs, &file).unwrap();
            moved += rewrite(&file, &mut doc.root, &e, &table).unwrap();
        }
        assert!(moved > 40, "{moved} doors moved");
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
