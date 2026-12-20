//! The boss doors (boss entrances spec). A boss's room is part of its
//! dungeon's map, so the game has no loading zone at its doorway. With
//! the setting on each doorway gets two: the way in, by the door, then the
//! way back, nearer the room, so the one Link meets first says which way
//! he's going. He lands past both.
//!
//! A door he opens walks him in, and a zone he's walked through stays
//! silent: only the one he stands in as the walk ends takes him. So the
//! way in stands where that walk ends.
//!
//! A map change starts its arrival from the door bearing the arrival
//! point's name, so each zone is a whole entrance set named for the
//! arrival on its own side: its area, its door, its two anchors, its
//! arrival point and the logic group tying them together.

use anyhow::Result;
use ounce_formats::Byml;

use super::made::{self, Doorway, Side, Way};
use super::{BLOCK, Block, DUNGEONS, Role, blows, intros, leave};
use crate::known::{field, scene};
use crate::world::{Era, Exit, node_of};

/// How far outside an area Link's body still touches it.
#[cfg(test)]
const REACH: f32 = 0.4;

/// What most doorways measure. The door's own walk leaves him 2.4 in.
const USUAL: Doorway = Doorway {
    at: [0.0; 3],
    way: [0.0, -1.0],
    wide: 2.0,
    zones: [[2.0, 2.8], [4.2, 6.4]],
    lands: [-4.0, 7.6],
    room_floor: None,
};

/// Each boss doorway, in [`DUNGEONS`]' order. Ganondorf's isn't one: the
/// endgame stays put.
const DOORWAYS: [Doorway; 8] = [
    // Gohma's, which has no door to open. Her shutter falls once Link has
    // met her, from whichever hallway, and it has to: she wakes when she
    // sees him. So the way in starts short of it, and he may run in. She
    // fights close by, so the way out keeps near the shutter: up to 5.6 m
    // in, a Link dodging her walked onto it.
    Doorway {
        at: [-1.0, 47.0, 67.6],
        way: [1.0, 0.0],
        zones: [[-3.4, 1.2], [2.7, 4.3]],
        lands: [-5.4, 6.8],
        ..USUAL
    },
    // King Dodongo's, into the room with the cracked floor over him.
    Doorway {
        at: [10.3, 92.4, -77.9],
        way: [1.0, 0.0],
        ..USUAL
    },
    // Barinade's.
    Doorway {
        at: [41.9, 102.0, -92.7],
        ..USUAL
    },
    // Phantom Ganon's.
    Doorway {
        at: [0.0, 59.5, -40.9],
        ..USUAL
    },
    // Volvagia's, a slope down to her bridge.
    Doorway {
        at: [-39.0, 105.0, 0.0],
        way: [-1.0, 0.0],
        room_floor: Some(103.0),
        ..USUAL
    },
    // Morpha's.
    Doorway {
        at: [-4.5, 131.4, -71.2],
        ..USUAL
    },
    // Bongo Bongo's, at the top of a few steps on both sides. His hole's
    // rim is 7.7 in. The hallway's floor ends 4.7 out, and Link walks on
    // almost a metre as he lands: from 4 out he went over the edge.
    Doorway {
        at: [-138.5, 42.0, 19.1],
        way: [0.0, 1.0],
        zones: [USUAL.zones[0], [4.2, 5.4]],
        lands: [-3.0, 6.2],
        room_floor: Some(40.1),
        ..USUAL
    },
    // The Iron Knuckle's, with Twinrova's past it. He follows Link all over
    // the room, so the way out keeps as near the door as the way in lets it.
    Doorway {
        at: [0.0, 135.0, -76.7],
        zones: [USUAL.zones[0], [3.8, 5.4]],
        ..USUAL
    },
];

/// Each way through a boss doorway: into dungeon `d`'s boss room, and out.
pub fn ways() -> impl Iterator<Item = Role> {
    (0..DOORWAYS.len()).flat_map(|d| [Role::Into(d), Role::OutOf(d)])
}

/// The doors' names by doorway: in the hallway, then in the room.
const NAMES: [[&str; 2]; 8] = [
    ["Rando_BossHall_0", "Rando_BossRoom_0"],
    ["Rando_BossHall_1", "Rando_BossRoom_1"],
    ["Rando_BossHall_2", "Rando_BossRoom_2"],
    ["Rando_BossHall_3", "Rando_BossRoom_3"],
    ["Rando_BossHall_4", "Rando_BossRoom_4"],
    ["Rando_BossHall_5", "Rando_BossRoom_5"],
    ["Rando_BossHall_6", "Rando_BossRoom_6"],
    ["Rando_BossHall_7", "Rando_BossRoom_7"],
];

/// Each boss's room by name, in [`DUNGEONS`]' order.
const ROOMS: [&str; 8] = [
    "Queen Gohma's Room",
    "King Dodongo's Room",
    "Barinade's Room",
    "Phantom Ganon's Room",
    "Volvagia's Room",
    "Morpha's Room",
    "Bongo Bongo's Room",
    "Twinrova's Room",
];

/// Where `way`'s door stands, and where it leads in vanilla, by name.
pub fn sides(way: Role) -> (&'static str, String) {
    let d = way.dungeon();
    let (hall, room) = (DUNGEONS[d].label, ROOMS[d]);
    match way {
        Role::Into(_) => (hall, room.to_owned()),
        Role::OutOf(_) => (room, format!("{hall}'s boss door")),
    }
}

/// The name of `way`'s door, which is the arrival point's beside it: the
/// way in stands on the hallway's side.
pub fn name(way: Role) -> &'static str {
    NAMES[way.dungeon()][side(way).index()]
}

/// Each boss door as the exits the game's data would have for it, leading
/// through its own doorway, at each age.
pub fn exits() -> impl Iterator<Item = Exit> {
    ways().flat_map(|way| {
        let map = DUNGEONS[way.dungeon()].node.get();
        Era::BOTH.map(|era| Exit {
            from: map.to_owned(),
            era,
            to: map.to_owned(),
            to_start: name(back(way)).to_owned(),
            name: Some(name(way).to_owned()),
            presence: None,
        })
    })
}

/// The way back from `way`.
pub(super) fn back(way: Role) -> Role {
    match way {
        Role::Into(d) => Role::OutOf(d),
        Role::OutOf(d) => Role::Into(d),
    }
}

/// Where `way` leads until a roll moves it: the same map, through its own
/// doorway, with the intro of a fight its door would have started.
pub(super) fn block(way: Role) -> Block {
    let map = DUNGEONS[way.dungeon()].node.get();
    BLOCK.map(|key| {
        let value = match key {
            k if k == field::NEXT_BANC_PARAM_NAME_CHILD
                || k == field::NEXT_BANC_PARAM_NAME_ADULT =>
            {
                map.to_owned()
            }
            k if k == field::NEXT_START_POS_NAME => name(back(way)).to_owned(),
            k if k == field::NEXT_EVENT_NAME => scene::SY_BANC_CHANGE_ARRIVE.get().to_owned(),
            k => intros::field_of(way, k)?,
        };
        Some(Byml::String(value.into()))
    })
}

/// Where Link lands beside `way`'s door.
pub(super) fn lands(way: Role) -> [f32; 3] {
    DOORWAYS[way.dungeon()].lands(side(way))
}

/// `way`'s side of the doorway: the way in stands in the hallway.
fn side(way: Role) -> Side {
    match way {
        Role::Into(_) => Side::Near,
        Role::OutOf(_) => Side::Far,
    }
}

/// `way` as a made way, its hashes a run of its own.
fn made(way: Role) -> Result<Way<'static>> {
    const BASE: u64 = 0x5a6f_6f74_7262_0000;
    let side = side(way);
    Ok(Way {
        doorway: &DOORWAYS[way.dungeon()],
        side,
        name: name(way),
        block: block(way),
        hash: BASE + way.dungeon() as u64 * 32 + side.index() as u64 * 8,
        module: made::module(blows::module(way))?,
        inside: true,
        event: leave::EVENT,
    })
}

/// Puts both zones of the boss doorway in Banc `rel`'s map in `root`,
/// each leading through its own doorway: the door rewrite moves them.
/// Whether `rel` has one.
pub fn place(rel: &str, root: &mut Byml) -> Result<bool> {
    let (node, _) = node_of(rel);
    let here = |way: &Role| DUNGEONS[way.dungeon()].node.get() == node;
    if !rel.contains("_Static") {
        return Ok(false);
    }
    let ways: Vec<Way> = ways().filter(here).map(made).collect::<Result<_>>()?;
    if !ways.is_empty() {
        intros::open_plainly(root)?;
    }
    made::place(rel, root, &ways)?;
    Ok(!ways.is_empty())
}

/// Adds each boss doorway's two arrival points to `root`, the arrival
/// points by map, like another of its map's.
pub fn arrivals(root: &mut Byml) -> Result<()> {
    for way in ways() {
        made::arrival(root, DUNGEONS[way.dungeon()].node.get(), &made(way)?)?;
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use ounce_formats::{BymlDoc, Romfs};

    use super::*;
    use crate::checks::{DYNAMIC, GYAML, actors, load_banc, str_field, vec3};
    use crate::entrances::DOOR_ACTOR;
    use crate::entrances::roll::tests::beside;
    use crate::entrances::{Entrances, Kind, Shuffle, Table, rewrite};
    use crate::known::actor;
    use crate::rng::Rng;
    use crate::start_pos;

    const BOSSES: Shuffle = Shuffle {
        dungeons: crate::settings::DungeonEntrances::Off,
        overworld: false,
        bosses: true,
        interiors: false,
        mixed: false,
        decoupled: false,
        spawns: false,
        songs: false,
        owls: false,
    };

    fn roll(table: &Table, shuffle: Shuffle, seed: u64) -> Entrances {
        Entrances::roll(table, shuffle, &[], &mut Rng::new(seed)).unwrap()
    }

    /// Every boss door's way back leads back.
    fn assert_coupled(table: &Table, e: &Entrances) {
        for way in ways() {
            let i = table.boss(way).unwrap();
            assert_eq!(beside(table, e, beside(table, e, i)), i, "{way:?}");
        }
    }

    /// What kind of exit `way` leads to.
    fn leads(table: &Table, e: &Entrances, way: Role) -> Kind {
        let id = &table.exit(table.boss(way).unwrap()).id;
        table.exit(table.index(e.target(id)).unwrap()).kind
    }

    #[test]
    fn each_boss_door_leads_to_one_boss_room_and_back() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let mut moved = false;
        for seed in 0..20 {
            let e = roll(&table, BOSSES, seed);
            assert_coupled(&table, &e);
            let mut rooms: Vec<usize> = (0..8)
                .map(|d| match leads(&table, &e, Role::Into(d)) {
                    Kind::Boss(Role::Into(room)) => room,
                    other => panic!("seed {seed}: door {d} leads to {other:?}"),
                })
                .collect();
            moved |= rooms != (0..8).collect::<Vec<_>>();
            rooms.sort_unstable();
            assert_eq!(rooms, (0..8).collect::<Vec<_>>());
        }
        assert!(moved);
    }

    #[test]
    fn decoupled_ways_keep_their_side_and_mixed_ones_dont() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let apart = Shuffle {
            decoupled: true,
            ..BOSSES
        };
        let mixed = Shuffle {
            dungeons: crate::settings::DungeonEntrances::On,
            mixed: true,
            ..BOSSES
        };
        let (mut one_way, mut crossed) = (false, false);
        for seed in 0..20 {
            let e = roll(&table, apart, seed);
            for way in ways() {
                let Kind::Boss(to) = leads(&table, &e, way) else {
                    panic!("seed {seed}: {way:?} left the boss doors");
                };
                let returns = leads(&table, &e, back(to)) == Kind::Boss(back(way));
                one_way |= !returns;
            }
            let e = roll(&table, mixed, seed);
            assert_coupled(&table, &e);
            crossed |= ways().any(|w| matches!(leads(&table, &e, w), Kind::Dungeon(_)));
        }
        assert!(one_way && crossed);
    }

    /// The static map of dungeon `d`.
    pub(in crate::entrances) fn banc(romfs: &Romfs, d: usize) -> (String, BymlDoc) {
        let node = DUNGEONS[d].node.get();
        let rel = (crate::checks::banc_files(romfs).unwrap().into_iter())
            .find(|f| f.contains("_Static") && node_of(f).0 == node)
            .unwrap_or_else(|| panic!("{node} has no static map"));
        let doc = load_banc(romfs, &rel).unwrap();
        (rel, doc)
    }

    #[test]
    fn each_doorway_gets_both_zones_once_and_the_rewrite_points_them() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let e = roll(&table, BOSSES, 3);
        let mut hashes = std::collections::HashSet::new();
        for d in 0..8 {
            let (rel, mut doc) = banc(&romfs, d);
            let before = actors(&doc.root).unwrap().len();
            assert!(place(&rel, &mut doc.root).unwrap());
            let all = actors(&doc.root).unwrap();
            assert_eq!(all.len(), before + 12);
            for a in all {
                assert!(hashes.insert(crate::checks::hash_of(a)), "{rel}: {a:?}");
            }
            rewrite(&rel, &mut doc.root, &e, &table).unwrap();
            for way in [Role::Into(d), Role::OutOf(d)] {
                let named = |gyaml: &str| {
                    let mut found = actors(&doc.root).unwrap().iter().filter(|a| {
                        str_field(a, GYAML) == Some(gyaml)
                            && str_field(a, "Name") == Some(name(way))
                    });
                    let one = found.next().unwrap();
                    assert!(found.next().is_none(), "{way:?} has two");
                    one
                };
                let door = named(DOOR_ACTOR.get());
                named(actor::START_POS.get());
                let Kind::Boss(to) = leads(&table, &e, way) else {
                    unreachable!()
                };
                let dynamic = door.as_map().unwrap().get(DYNAMIC).unwrap();
                let lands = str_field(dynamic, field::NEXT_START_POS_NAME);
                assert_eq!(lands, Some(name(back(to))), "{way:?}");
                let map = str_field(dynamic, field::NEXT_BANC_PARAM_NAME_CHILD);
                assert_eq!(map, Some(DUNGEONS[to.dungeon()].node.get()));
            }
        }
    }

    #[test]
    fn link_lands_past_both_zones_facing_away() {
        for (d, door) in DOORWAYS.iter().enumerate() {
            let [into, out] = door.zones;
            let [hall, room] = door.lands;
            // He walks on a little as he lands.
            assert!(hall + REACH < into[0], "{d}");
            assert!(out[1] + REACH < room, "{d}");
            // Only Gohma's has no door he'd stand before, short of it.
            assert_eq!(0.5 < into[0], d != 0, "{d}");
            // Walked between the two, he touches neither.
            let between = door.between();
            assert!(into[1] + REACH < between, "{d}: {between}");
            assert!(between + REACH < out[0], "{d}: {between}");
            // He faces on from the door he came through.
            assert!((door.yaw(Side::Near) - door.yaw(Side::Far)).abs() > 3.0);
        }
    }

    #[test]
    fn every_arrival_list_gets_both_spots_of_each_doorway() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(start_pos::FILES[0]).unwrap()).unwrap();
        arrivals(&mut doc.root).unwrap();
        let maps = doc.root.as_map().unwrap();
        for way in ways() {
            let spots = maps[DUNGEONS[way.dungeon()].node.get()].as_map().unwrap();
            let at = vec3(&spots[name(way)], start_pos::TRANS).unwrap();
            let doorway = &DOORWAYS[way.dungeon()].at;
            assert!((at[1] - doorway[1]).abs() < 2.1, "{way:?}: {at:?}");
        }
    }
}
