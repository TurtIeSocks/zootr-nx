//! The boss doors (boss entrances spec). A boss's room is part of its
//! dungeon's map, so the game has no loading zone at its doorway. With
//! the setting on each doorway gets two, and he lands past both.
//!
//! A door he opens walks him through, and a zone he's walked through stays
//! silent: only the one he stands in as the walk ends takes him. So each
//! way stands where its walk ends: the way in past the door in the room, the
//! way out past it in the hallway. [`super::locks`] opens the door from the
//! room, and [`super::blows`] keeps the way out off one who comes up the
//! hallway. Gohma's doorway has no door: her way out is a warp circle past
//! the way in, so the one he meets first says which way he's going.
//!
//! A map change starts its arrival from the door bearing the arrival
//! point's name, so each zone is a whole entrance set named for the
//! arrival on its own side: its area, its door, its two anchors, its
//! arrival point and the logic group tying them together.

use anyhow::Result;
use ounce_formats::Byml;
use zootr_hook::starts::AWAY;

use super::made::{self, Doorway, Side, Way};
use super::{BLOCK, Block, Entrances, Kind, Role, Table, blows, intros, leave};
use crate::checks::{SCALE, placement, triple};
use crate::dungeon::Dungeon;
use crate::known::{actor, field, scene};
use crate::placed::is_static;
use crate::world::{Era, Exit, node_of};

/// How far outside an area Link's body still touches it.
#[cfg(test)]
const REACH: f32 = 0.4;

/// What most doorways measure. The door's own walk leaves him 2.4 past it.
const USUAL: Doorway = Doorway {
    at: [0.0; 3],
    way: [0.0, -1.0],
    wide: 2.0,
    zones: [[2.0, 2.8], [-2.8, -2.0]],
    lands: [-4.0, 7.6],
    floors: [None; 2],
};

/// A boss's doorway.
struct BossDoor {
    dungeon: Dungeon,
    /// The boss's room, by name.
    room: &'static str,
    /// Its doors' names: in the hallway, then in the room.
    names: [&'static str; 2],
    doorway: Doorway,
}

/// Each boss doorway, in [`Dungeon`]'s order. Ganondorf's isn't one: the
/// endgame stays put.
const DOORS: [BossDoor; 8] = [
    BossDoor {
        dungeon: Dungeon::DekuTree,
        room: "Queen Gohma's Room",
        names: ["Rando_BossHall_0", "Rando_BossRoom_0"],
        // Gohma's, which has no door to open. Her shutter falls once Link has
        // met her, from whichever hallway, and it has to: she wakes when she
        // sees him. So the way in starts short of it, and he may run in. She
        // fights close by, so the way out keeps near the shutter: up to 5.6 m
        // in, a Link dodging her walked onto it.
        doorway: Doorway {
            at: [-1.0, 47.0, 67.6],
            way: [1.0, 0.0],
            zones: [[-3.4, 1.2], [2.7, 4.3]],
            lands: [-5.4, 6.8],
            ..USUAL
        },
    },
    BossDoor {
        dungeon: Dungeon::DodongosCavern,
        room: "King Dodongo's Room",
        names: ["Rando_BossHall_1", "Rando_BossRoom_1"],
        // King Dodongo's, into the room with the cracked floor over him.
        doorway: Doorway {
            at: [10.3, 92.4, -77.9],
            way: [1.0, 0.0],
            ..USUAL
        },
    },
    BossDoor {
        dungeon: Dungeon::JabuJabu,
        room: "Barinade's Room",
        names: ["Rando_BossHall_2", "Rando_BossRoom_2"],
        // Barinade's.
        doorway: Doorway {
            at: [41.9, 102.0, -92.7],
            ..USUAL
        },
    },
    BossDoor {
        dungeon: Dungeon::ForestTemple,
        room: "Phantom Ganon's Room",
        names: ["Rando_BossHall_3", "Rando_BossRoom_3"],
        // Phantom Ganon's.
        doorway: Doorway {
            at: [0.0, 59.5, -40.9],
            ..USUAL
        },
    },
    BossDoor {
        dungeon: Dungeon::FireTemple,
        room: "Volvagia's Room",
        names: ["Rando_BossHall_4", "Rando_BossRoom_4"],
        // Volvagia's, a slope down to her bridge.
        doorway: Doorway {
            at: [-39.0, 105.0, 0.0],
            way: [-1.0, 0.0],
            floors: [None, Some(103.0)],
            ..USUAL
        },
    },
    BossDoor {
        dungeon: Dungeon::WaterTemple,
        room: "Morpha's Room",
        names: ["Rando_BossHall_5", "Rando_BossRoom_5"],
        // Morpha's.
        doorway: Doorway {
            at: [-4.5, 131.4, -71.2],
            ..USUAL
        },
    },
    BossDoor {
        dungeon: Dungeon::ShadowTemple,
        room: "Bongo Bongo's Room",
        names: ["Rando_BossHall_6", "Rando_BossRoom_6"],
        // Bongo Bongo's, at the top of a few steps on both sides. His hole's
        // rim is 7.7 in. The hallway's floor ends 4.7 out, and Link walks on
        // almost a metre as he lands: from 4 out he went over the edge. He lands
        // by the way out, which is off until he has been in the room.
        doorway: Doorway {
            at: [-138.5, 42.0, 19.1],
            way: [0.0, 1.0],
            lands: [-3.0, 6.2],
            floors: [None, Some(40.1)],
            ..USUAL
        },
    },
    BossDoor {
        dungeon: Dungeon::SpiritTemple,
        room: "Twinrova's Room",
        names: ["Rando_BossHall_7", "Rando_BossRoom_7"],
        // The Iron Knuckle's, with Twinrova's past it.
        doorway: Doorway {
            at: [0.0, 135.0, -76.7],
            ..USUAL
        },
    },
];

/// `d`'s boss doorway, if it has one here.
fn door(d: Dungeon) -> Option<&'static BossDoor> {
    DOORS.iter().find(|b| b.dungeon == d)
}

/// The doorway `way` goes through.
fn through(way: Role) -> &'static BossDoor {
    door(way.dungeon()).expect("a way through a boss doorway")
}

/// Each way through a boss doorway: into the boss's room, and out.
pub fn ways() -> impl Iterator<Item = Role> {
    DOORS
        .iter()
        .flat_map(|b| [Role::Into(b.dungeon), Role::OutOf(b.dungeon)])
}

/// Where `way`'s door stands, and where it leads in vanilla, by name.
pub fn sides(way: Role) -> (&'static str, String) {
    let (hall, room) = (way.dungeon().label(), through(way).room);
    match way {
        Role::Into(_) => (hall, room.to_owned()),
        Role::OutOf(_) => (room, format!("{hall}'s boss door")),
    }
}

/// The name of `way`'s door, which is the arrival point's beside it: the
/// way in stands on the hallway's side.
pub fn name(way: Role) -> &'static str {
    through(way).names[side(way).index()]
}

/// Each boss door as the exits the game's data would have for it, leading
/// through its own doorway, at each age.
pub fn exits() -> impl Iterator<Item = Exit> {
    ways().flat_map(|way| {
        let map = way.dungeon().name().get();
        Era::BOTH.map(|era| Exit {
            from: map.to_owned(),
            era,
            to: map.to_owned(),
            to_start: name(way.back()).to_owned(),
            name: Some(name(way).to_owned()),
            presence: None,
        })
    })
}

/// Where `way` leads until a roll moves it: the same map, through its own
/// doorway, with the intro of a fight its door would have started.
pub(super) fn block(way: Role) -> Block {
    let map = way.dungeon().name().get();
    BLOCK.map(|key| {
        let value = match key {
            k if k == field::NEXT_BANC_PARAM_NAME_CHILD
                || k == field::NEXT_BANC_PARAM_NAME_ADULT =>
            {
                map.to_owned()
            }
            k if k == field::NEXT_START_POS_NAME => name(way.back()).to_owned(),
            k if k == field::NEXT_EVENT_NAME => scene::SY_BANC_CHANGE_ARRIVE.get().to_owned(),
            k => intros::field_of(way, k)?,
        };
        Some(Byml::String(value.into()))
    })
}

/// The line `d`'s boss doorway stands on, as the hook reads it
/// ([`zootr_hook::starts::Doorway`]). `None` where it has no doorway here.
pub(crate) fn line(d: Dungeon) -> Option<[f32; 3]> {
    let Doorway { at, way, .. } = door(d)?.doorway;
    Some([way[0], way[1], at[0] * way[0] + at[2] * way[1]])
}

/// Where Link lands beside `way`'s door.
pub(crate) fn lands(way: Role) -> [f32; 3] {
    through(way).doorway.lands(side(way))
}

/// `way`'s side of the doorway: the way in stands in the hallway.
fn side(way: Role) -> Side {
    match way {
        Role::Into(_) => Side::Near,
        Role::OutOf(_) => Side::Far,
    }
}

/// Where the boss doorways' hashes start, and how many each may use.
const BASE: u64 = 0x5a6f_6f74_7262_0000;
const RUN: usize = 32;

/// `way` as a made way, its hashes a run of its own.
fn made(way: Role) -> Result<Way<'static>> {
    let (side, doorway) = (side(way), &through(way).doorway);
    let kind = match way {
        Role::Into(_) => blows::Kind::In,
        Role::OutOf(_) if doorway.door_out() => blows::Kind::Door,
        Role::OutOf(_) => blows::Kind::Open,
    };
    Ok(Way {
        doorway,
        side,
        name: name(way),
        block: block(way),
        hash: BASE + (way.dungeon() as usize * RUN + side.index() * 8) as u64,
        module: made::module(kind.module())?,
        areas: vec![(blows::INSIDE, doorway.inside(side))],
        circle: kind == blows::Kind::Open,
        event: leave::EVENT,
    })
}

/// An area over the room side of `d`'s doorway, its hash of the way
/// in's run.
pub(super) fn in_the_room(d: Dungeon) -> Result<Byml> {
    let way = made(Role::Into(d))?;
    Ok(way.doorway.in_the_room(way.spare()))
}

/// A speck of an area for a map with a copy of `d`'s boss room, deep
/// under its doorway, where nothing touches it.
pub(super) fn out_of_reach(d: Dungeon) -> Byml {
    let [x, y, z] = through(Role::Into(d)).doorway.at;
    let hash = BASE + (DOORS.len() * RUN + d as usize) as u64;
    let size = vec![(SCALE, triple([0.1; 3]))];
    let at = triple([x, y - 20.0, z]);
    placement(actor::AREA.get(), hash, at, triple([0.0; 3]), size)
}

/// Puts both zones of the boss doorway in Banc `rel`'s map in `root`,
/// each leading through its own doorway: the door rewrite moves them.
/// Whether `rel` has one.
pub fn place(rel: &str, root: &mut Byml) -> Result<bool> {
    let (node, _) = node_of(rel);
    let here = |way: &Role| way.dungeon().name().get() == node;
    if !is_static(rel) {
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
        made::arrival(root, way.dungeon().name().get(), &made(way)?)?;
    }
    Ok(())
}

/// What kind of exit `way`'s door lands beside, with `e`.
fn leads(table: &Table, e: &Entrances, way: Role) -> Option<Kind> {
    let id = &table.exit(table.boss(way)?).id;
    Some(table.exit(table.index(e.target(id))?).kind)
}

/// Which dungeon's boss door leads to each boss's room with `e`, in
/// [`Dungeon`]'s order: [`AWAY`] where an overworld door does.
pub fn led_from(table: &Table, e: &Entrances) -> [u8; DOORS.len()] {
    let mut from = [AWAY; DOORS.len()];
    for BossDoor { dungeon, .. } in &DOORS {
        if let Some(Kind::Boss(Role::Into(room))) = leads(table, e, Role::Into(*dungeon)) {
            from[room as usize] = *dungeon as u8;
        }
    }
    from
}

#[cfg(test)]
pub(super) mod tests {
    use ounce_formats::BymlDoc;
    use ounce_romfs::Romfs;

    use super::*;
    use crate::checks::{DYNAMIC, GYAML, actors, load_banc, str_field, vec3};
    use crate::entrances::DOOR_ACTOR;
    use crate::entrances::roll::tests::beside;
    use crate::entrances::{Shuffle, rewrite};
    use crate::rng::Rng;
    use crate::start_pos;

    const BOSSES: Shuffle = Shuffle {
        dungeons: crate::settings::DungeonEntrances::Off,
        overworld: false,
        bosses: true,
        interiors: false,
        grottos: false,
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
            let home = DOORS.map(|b| b.dungeon);
            let mut rooms = home.map(|d| match leads(&table, &e, Role::Into(d)) {
                Some(Kind::Boss(Role::Into(room))) => room,
                other => panic!("seed {seed}: door {d} leads to {other:?}"),
            });
            moved |= rooms != home;
            rooms.sort_unstable();
            assert_eq!(rooms, home);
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
                let Some(Kind::Boss(to)) = leads(&table, &e, way) else {
                    panic!("seed {seed}: {way:?} left the boss doors");
                };
                let returns = leads(&table, &e, to.back()) == Some(Kind::Boss(way.back()));
                one_way |= !returns;
            }
            let e = roll(&table, mixed, seed);
            assert_coupled(&table, &e);
            crossed |= ways().any(|w| matches!(leads(&table, &e, w), Some(Kind::Dungeon(_))));
        }
        assert!(one_way && crossed);
    }

    /// Coupled or not, each room is led to by the door that lands in it, and
    /// one behind an overworld door by none.
    #[test]
    fn each_boss_room_knows_the_door_that_leads_there() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let home = led_from(&table, &Entrances::default());
        assert_eq!(home, [0, 1, 2, 3, 4, 5, 6, 7], "not shuffled");
        let apart = Shuffle {
            decoupled: true,
            ..BOSSES
        };
        let mixed = Shuffle {
            dungeons: crate::settings::DungeonEntrances::On,
            mixed: true,
            ..BOSSES
        };
        let mut away = false;
        for seed in 0..20 {
            for (shuffle, whole) in [(BOSSES, true), (apart, true), (mixed, false)] {
                let e = roll(&table, shuffle, seed);
                let led = led_from(&table, &e);
                away |= led.contains(&AWAY);
                assert!(!whole || !led.contains(&AWAY), "seed {seed}: {led:?}");
                for (room, &door) in Dungeon::ALL.iter().zip(&led).filter(|(_, d)| **d != AWAY) {
                    let to = leads(&table, &e, Role::Into(Dungeon::ALL[usize::from(door)]));
                    assert_eq!(to, Some(Kind::Boss(Role::Into(*room))), "seed {seed}");
                }
            }
        }
        assert!(away, "no mixed roll put a boss behind another door");
    }

    /// `d`'s static map.
    pub(in crate::entrances) fn banc(romfs: &Romfs, d: Dungeon) -> (String, BymlDoc) {
        let node = d.name().get();
        let rel = (crate::checks::banc_files(romfs).unwrap().into_iter())
            .find(|f| is_static(f) && node_of(f).0 == node)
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
        for BossDoor { dungeon: d, .. } in DOORS {
            let (rel, mut doc) = banc(&romfs, d);
            let before = actors(&doc.root).unwrap().len();
            assert!(place(&rel, &mut doc.root).unwrap());
            let all = actors(&doc.root).unwrap();
            // Gohma's way out has its circle.
            assert_eq!(
                all.len(),
                before + if d == Dungeon::DekuTree { 13 } else { 12 }
            );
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
                let Some(Kind::Boss(to)) = leads(&table, &e, way) else {
                    unreachable!()
                };
                let dynamic = door.as_map().unwrap().get(DYNAMIC).unwrap();
                let lands = str_field(dynamic, field::NEXT_START_POS_NAME);
                assert_eq!(lands, Some(name(to.back())), "{way:?}");
                let map = str_field(dynamic, field::NEXT_BANC_PARAM_NAME_CHILD);
                assert_eq!(map, Some(to.dungeon().name().get()));
            }
        }
    }

    #[test]
    fn link_lands_and_stops_clear_of_the_other_way() {
        for BossDoor {
            dungeon: d,
            doorway: door,
            ..
        } in DOORS
        {
            let gohma = d == Dungeon::DekuTree;
            let [into, out] = door.zones;
            let [hall, room] = door.lands;
            // He walks on a little as he lands.
            assert!(hall + REACH < into[0], "{d}");
            assert!(into[1] + REACH < room, "{d}");
            // Only Gohma's has no door he'd stand before, short of it.
            assert_eq!(0.5 < into[0], !gohma, "{d}");
            assert_eq!(door.door_out(), !gohma, "{d}");
            // Walked on, he touches neither zone.
            let (goes, back) = (door.stops(Side::Near), door.stops(Side::Far));
            assert!(into[1] + REACH < goes, "{d}: {goes}");
            match gohma {
                true => {
                    assert_eq!(goes, back);
                    assert!(goes + REACH < out[0], "{d}: {goes}");
                    assert!(out[1] + REACH < room, "{d}");
                }
                // A door's walk ends as far past it on both sides.
                false => {
                    assert_eq!(out, [-into[1], -into[0]], "{d}");
                    assert!(back + REACH < out[0], "{d}: {back}");
                }
            }
            // He faces on from the door he came through.
            assert!((door.yaw(Side::Near) - door.yaw(Side::Far)).abs() > 3.0);
        }
    }

    #[test]
    fn every_arrival_list_gets_both_spots_of_each_doorway() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(start_pos::FILE).unwrap()).unwrap();
        arrivals(&mut doc.root).unwrap();
        let maps = doc.root.as_map().unwrap();
        for way in ways() {
            let spots = maps[way.dungeon().name().get()].as_map().unwrap();
            let at = vec3(&spots[name(way)], start_pos::TRANS).unwrap();
            let doorway = through(way).doorway.at;
            assert!((at[1] - doorway[1]).abs() < 2.1, "{way:?}: {at:?}");
        }
    }
}
