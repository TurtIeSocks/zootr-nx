//! Interiors (total entrance spec, stage 5): a house's room is part of its
//! village's map, behind a door with no loading zone. With the setting on,
//! each doorway gets two made ways ([`super::made`]): the way in outside
//! the door, so Link never opens it, and the way back inside.

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::made::{self, Doorway, Side, Way};
use super::table::folder;
use super::{BLOCK, Block, Role, Table};
use crate::known::{Name, field, map, scene};
use crate::world::{Era, node_of};

/// A room behind a door, in `map`'s maps.
pub struct Interior {
    /// As `--door` and the spoiler name it.
    pub id: &'static str,
    pub label: &'static str,
    /// Its map, as the child's names it.
    pub map: &'static Name,
    doorway: Doorway,
}

/// What a house's doorway measures. A box under about 1.5 m deep lets a
/// running Link pass it between checks (boss rooms note).
const HOUSE: Doorway = Doorway {
    at: [0.0; 3],
    way: [0.0, -1.0],
    wide: 1.2,
    zones: [[-2.4, -0.4], [0.4, 2.4]],
    lands: [-3.6, 3.6],
    room_floor: None,
};

/// Each room, its doorway's way in read off its door: a Kokiri door turns
/// its back to the room, a Kakariko one faces in. A door turned (pi, Y, pi)
/// faces yaw pi - Y.
pub const INTERIORS: [Interior; 4] = [
    Interior {
        id: "links-house",
        label: "Link's House",
        map: map::KOKIRI_FOREST_CHILD,
        doorway: Doorway {
            at: [-41.298, 118.379, 13.088],
            way: [-0.9132, 0.4075],
            ..HOUSE
        },
    },
    Interior {
        id: "midos-house",
        label: "Mido's House",
        map: map::KOKIRI_FOREST_CHILD,
        doorway: Doorway {
            at: [-50.868, 112.173, -33.706],
            ..HOUSE
        },
    },
    Interior {
        id: "kokiri-shop",
        label: "Kokiri Shop",
        map: map::KOKIRI_FOREST_CHILD,
        doorway: Doorway {
            at: [-0.936, 110.108, -18.315],
            way: [-0.0611, -0.9981],
            ..HOUSE
        },
    },
    Interior {
        id: "impas-house",
        label: "Impa's House",
        map: map::KAKARIKO_VILLAGE_CHILD,
        doorway: Doorway {
            at: [-39.375, 105.330, 100.489],
            way: [-0.8581, 0.5135],
            ..HOUSE
        },
    },
];

/// The doors' names by doorway: outside, then in the room.
const NAMES: [[&str; 2]; INTERIORS.len()] = [
    ["Rando_Room_0_Out", "Rando_Room_0_In"],
    ["Rando_Room_1_Out", "Rando_Room_1_In"],
    ["Rando_Room_2_Out", "Rando_Room_2_In"],
    ["Rando_Room_3_Out", "Rando_Room_3_In"],
];

/// Each way through a doorway: into room `i`, and out.
pub fn ways() -> impl Iterator<Item = Role> {
    (0..INTERIORS.len()).flat_map(|i| [Role::Into(i), Role::OutOf(i)])
}

/// The folder of `way`'s maps.
pub fn folder_of(way: Role) -> &'static str {
    folder(INTERIORS[way.dungeon()].map.get())
}

/// The name of `way`'s door, which is the arrival point's beside it.
pub fn name(way: Role) -> &'static str {
    NAMES[way.dungeon()][side(way).index()]
}

/// The way back from `way`.
pub(super) fn back(way: Role) -> Role {
    match way {
        Role::Into(i) => Role::OutOf(i),
        Role::OutOf(i) => Role::Into(i),
    }
}

/// Where `way` leads until a roll moves it: `like`, a door into its maps,
/// aimed at the arrival beside its own way back.
pub(super) fn block(way: Role, like: &Block) -> Block {
    let mut block = like.clone();
    for (key, value) in BLOCK.iter().zip(&mut block) {
        if *key == field::NEXT_START_POS_NAME {
            *value = Some(Byml::String(name(back(way)).into()));
        } else if *key == field::NEXT_EVENT_NAME {
            *value = Some(Byml::String(scene::SY_BANC_CHANGE_ARRIVE.get().into()));
        } else if *key == field::INIT_EVENT_NAME || *key == field::INIT_EVENT_FLAG {
            *value = None;
        }
    }
    block
}

fn side(way: Role) -> Side {
    match way {
        Role::Into(_) => Side::Near,
        Role::OutOf(_) => Side::Far,
    }
}

/// `way` as a made way, with `block` and its hashes a run of its own.
fn made(way: Role, block: Block) -> Result<Way<'static>> {
    const BASE: u64 = 0x5a6f_6f74_7262_1000;
    let side = side(way);
    let class = field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_LOGIC_MODULE.get();
    let module = class
        .strip_suffix(".logic.module")
        .context("not a logic module")?;
    Ok(Way {
        doorway: &INTERIORS[way.dungeon()].doorway,
        side,
        name: name(way),
        block,
        hash: BASE + way.dungeon() as u64 * 16 + side.index() as u64 * 8,
        module: made::module(module)?,
        inside: false,
        // A room's door has no shutter to end a section for.
        event: scene::SY_BANC_CHANGE_GO.get(),
    })
}

/// Puts both ways of each doorway in Banc `rel`'s maps in `root`, each
/// leading through its own doorway as `table` has it: the door rewrite
/// moves them. Whether `rel` has one.
pub fn place(rel: &str, root: &mut Byml, table: &Table) -> Result<bool> {
    let (node, _) = node_of(rel);
    if !rel.contains("_Static") {
        return Ok(false);
    }
    let ways: Vec<Way> = (ways().filter(|&w| folder_of(w) == folder(&node)))
        .map(|w| {
            let exit = table
                .interior(w)
                .context("a room's door not in the table")?;
            made(w, table.exit(exit).block(Era::Child).clone())
        })
        .collect::<Result<_>>()?;
    made::place(rel, root, &ways)?;
    Ok(!ways.is_empty())
}

/// Adds each doorway's two arrival points to `root`, the arrival points by
/// map, in each of its folder's maps.
pub fn arrivals(root: &mut Byml) -> Result<()> {
    let maps: Vec<String> = root.as_map()?.keys().map(|k| k.to_string()).collect();
    for way in ways() {
        let made = made(way, Default::default())?;
        for map in maps.iter().filter(|m| folder(m) == folder_of(way)) {
            made::arrival(root, map, &made)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{actors, load_banc, str_field};
    use crate::entrances::{Entrances, Shuffle, door_of_actor, rewrite};
    use crate::rng::Rng;

    /// Where each made door in Banc `file` leads once `entrances` moves
    /// them: its name, then the map child Link loads and the arrival.
    fn made_doors(table: &Table, entrances: &Entrances, file: &str) -> Vec<[String; 3]> {
        let romfs = crate::game::dev_dump().unwrap();
        let mut doc = load_banc(&romfs, file).unwrap();
        assert!(place(file, &mut doc.root, table).unwrap(), "{file}");
        rewrite(file, &mut doc.root, entrances, table).unwrap();
        let field = |d, key: &Name| str_field(d, key).unwrap_or("-").to_owned();
        (actors(&doc.root).unwrap().iter())
            .filter_map(|a| {
                let name = str_field(a, "Name")?;
                let d = door_of_actor(a).filter(|_| name.starts_with("Rando_Room"))?;
                let to = [
                    field::NEXT_BANC_PARAM_NAME_CHILD,
                    field::NEXT_START_POS_NAME,
                ];
                Some([name.to_owned(), field(d, to[0]), field(d, to[1])])
            })
            .collect()
    }

    #[test]
    fn a_pinned_rooms_door_leads_into_the_other_room_and_back_out() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let shuffle = Shuffle {
            interiors: true,
            ..Default::default()
        };
        let pins = [
            "kokiri-forest>links-house=kokiri-forest>midos-house",
            "kokiri-forest>kokiri-shop=kakariko-village>impas-house",
        ]
        .map(String::from);
        let e = Entrances::roll(&table, shuffle, &pins, &mut Rng::new(0)).unwrap();
        let [kokiri, kakariko] = [map::KOKIRI_FOREST_CHILD, map::KAKARIKO_VILLAGE_CHILD];
        let door = |name: &str, map: &Name, to: &str| [name, map.get(), to].map(String::from);
        let forest = made_doors(
            &table,
            &e,
            &format!("Banc/KokiriForest/{kokiri}_Static.bcett.byml.zs"),
        );
        assert_eq!(
            forest,
            [
                door("Rando_Room_0_Out", kokiri, "Rando_Room_1_In"),
                door("Rando_Room_0_In", kokiri, "Rando_Room_1_Out"),
                door("Rando_Room_1_Out", kokiri, "Rando_Room_0_In"),
                door("Rando_Room_1_In", kokiri, "Rando_Room_0_Out"),
                door("Rando_Room_2_Out", kakariko, "Rando_Room_3_In"),
                door("Rando_Room_2_In", kakariko, "Rando_Room_3_Out"),
            ]
        );
        let alt = map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE;
        let village = made_doors(
            &table,
            &e,
            &format!("Banc/KakarikoVillage/{alt}_Static.bcett.byml.zs"),
        );
        // The plain entrance set's module, as the game's own doors name it.
        let module = made(Role::Into(0), Default::default()).unwrap().module;
        assert!(module.ends_with("_bad1.logic.module.ain"), "{module}");
        assert_eq!(
            village,
            [
                door("Rando_Room_3_Out", kokiri, "Rando_Room_2_In"),
                door("Rando_Room_3_In", kokiri, "Rando_Room_2_Out"),
            ]
        );
    }
}
