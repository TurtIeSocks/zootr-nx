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

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::{BLOCK, Block, DOOR_ACTOR, DUNGEONS, Role};
use crate::checks::{DYNAMIC, GYAML, SCALE, TRANSLATE};
use crate::known::{Name, actor, field, scene};
use crate::start_pos;
use crate::world::{Era, Exit, node_of};

/// A boss doorway, between its dungeon's hallway and the boss's room.
/// Each distance is in metres past the doorway, into the room.
struct Doorway {
    /// The doorway's middle, on the floor.
    at: [f32; 3],
    /// The way into the room, along X or Z.
    way: [f32; 2],
    /// Where the way in's area starts and ends, then the way back's. Deep
    /// where Link may run through: a thin one misses him.
    zones: [[f32; 2]; 2],
    /// Where Link lands in the hallway, then in the room.
    lands: [f32; 2],
    /// The floor's height past the way back, where it isn't the doorway's.
    room_floor: Option<f32>,
}

/// How far outside an area Link's body still touches it.
#[cfg(test)]
const REACH: f32 = 0.4;

/// What most doorways measure. The door's own walk leaves him 2.4 in.
const USUAL: Doorway = Doorway {
    at: [0.0; 3],
    way: [0.0, -1.0],
    zones: [[2.0, 2.8], [4.2, 6.4]],
    lands: [-4.0, 7.6],
    room_floor: None,
};

/// Each boss doorway, in [`DUNGEONS`]' order. Ganondorf's isn't one: the
/// endgame stays put.
const DOORWAYS: [Doorway; 8] = [
    // Gohma's, which has no door to open. Her shutter falls once Link has
    // met her, from whichever hallway, and it has to: she wakes when she
    // sees him. So the way in starts short of it, and he may run in.
    Doorway {
        at: [-1.0, 47.0, 67.6],
        way: [1.0, 0.0],
        zones: [[-3.4, 1.9], [3.4, 5.6]],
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
    // rim is 7.7 in.
    Doorway {
        at: [-138.5, 42.0, 19.1],
        way: [0.0, 1.0],
        zones: [USUAL.zones[0], [4.2, 5.4]],
        lands: [-4.0, 6.2],
        room_floor: Some(40.1),
    },
    // The Iron Knuckle's, with Twinrova's past it.
    Doorway {
        at: [0.0, 135.0, -76.7],
        ..USUAL
    },
];

/// What a door's placement names its events by: open, shut until a switch,
/// and locked with a chain, with and without its shutter.
const DOOR_EVENTS: [&Name; 4] = [
    field::NOMRAL_EVENT,
    field::SHUTTER_EVENT,
    field::OPEN_CHAIN_EVENT,
    field::OPEN_CHAIN_SHUTTER_EVENT,
];

/// Each fight's intro a boss door plays as it opens, and the event its
/// dungeon's other doors play.
const INTROS: [(&Name, &Name); 2] = [
    (scene::BARINADE_APPEAR, scene::OPEN_JABU_SHUTTER),
    (scene::IRON_KNUCKLE_NABOORU_START, scene::OPEN_BOSS_LOCK),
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
    NAMES[way.dungeon()][side(way)]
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
/// doorway.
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
            _ => return None,
        };
        Some(Byml::String(value.into()))
    })
}

impl Doorway {
    /// How far in Link walks as either zone's screen fades: between the
    /// two. Walked on into the other zone, he'd set off both, and neither
    /// takes him.
    fn between(&self) -> f32 {
        let [[_, into], [out, _]] = self.zones;
        (into + out) / 2.0
    }

    /// The point `past` metres past the doorway, at height `y`.
    fn point(&self, past: f32, y: f32) -> Byml {
        let [x, _, z] = self.at;
        triple([x + self.way[0] * past, y, z + self.way[1] * past])
    }

    /// The floor's height on `way`'s side.
    fn floor(&self, way: Role) -> f32 {
        match way {
            Role::Into(_) => self.at[1],
            Role::OutOf(_) => self.room_floor.unwrap_or(self.at[1]),
        }
    }

    /// Where Link lands beside `way`'s door, and the turn he lands with:
    /// away from the door.
    fn landing(&self, way: Role) -> (Byml, Byml) {
        let past = self.lands[side(way)];
        (self.point(past, self.floor(way)), self.facing(back(way)))
    }

    /// The turn of one walking `way`.
    fn facing(&self, way: Role) -> Byml {
        triple([0.0, self.yaw(way), 0.0])
    }

    fn yaw(&self, way: Role) -> f32 {
        let s = sign(way);
        (self.way[0] * s).atan2(self.way[1] * s)
    }
}

/// `way`'s side of the doorway, as a place in a [`Doorway`]'s pairs.
fn side(way: Role) -> usize {
    match way {
        Role::Into(_) => 0,
        Role::OutOf(_) => 1,
    }
}

/// 1 into the room, -1 out of it.
fn sign(way: Role) -> f32 {
    match way {
        Role::Into(_) => 1.0,
        Role::OutOf(_) => -1.0,
    }
}

fn triple(v: [f32; 3]) -> Byml {
    Byml::Array(v.map(Byml::Float).to_vec())
}

/// How far behind each zone its horse would wait.
const HORSE: f32 = 3.0;

/// The pieces of one zone, by their place in its run of hashes.
#[derive(Clone, Copy)]
enum Piece {
    Go,
    Horse,
    Area,
    Door,
    Landing,
    Group,
}

/// The hash of `piece` of `way`'s zone, which no placement of the game's
/// has.
fn hash(way: Role, piece: Piece) -> u64 {
    const BASE: u64 = 0x5a6f_6f74_7262_0000;
    BASE + way.dungeon() as u64 * 32 + side(way) as u64 * 8 + piece as u64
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
    let ways: Vec<Role> = ways().filter(here).collect();
    if !ways.is_empty() {
        open_plainly(root)?;
    }
    for &way in &ways {
        let (actors, group) = zone(way)?;
        let map = root.as_mut_map()?;
        for (key, more) in [("Actors", actors), ("AiGroups", vec![group])] {
            let list = map
                .get_mut(key)
                .with_context(|| format!("{rel}: no {key}"))?;
            list.as_mut_array()?.extend(more);
        }
    }
    Ok(!ways.is_empty())
}

/// Two boss doors open with the intro of the fight behind them, and it
/// would take Link before the way in can: each opens like its dungeon's
/// other doors instead.
fn open_plainly(root: &mut Byml) -> Result<()> {
    for actor in crate::checks::actors_mut(root)? {
        let Some(events) = (actor.as_mut_map()?.get_mut(DYNAMIC)).and_then(|d| d.as_mut_map().ok())
        else {
            continue;
        };
        for key in DOOR_EVENTS {
            let Some(Byml::String(event)) = events.get_mut(key.get()) else {
                continue;
            };
            if let Some((_, plain)) = INTROS.iter().find(|(intro, _)| **event == ***intro) {
                *event = plain.get().into();
            }
        }
    }
    Ok(())
}

/// `way`'s zone: its placements and its logic group.
fn zone(way: Role) -> Result<(Vec<Byml>, Byml)> {
    let d = &DOORWAYS[way.dungeon()];
    let ([from, to], floor) = (d.zones[side(way)], d.floor(way));
    let past = (from + to) / 2.0;
    let behind = past - sign(way) * HORSE;
    let placed = |piece, gyaml: &str, at: Byml, turn: Byml, more: Vec<(&str, Byml)>| {
        let hash = hash(way, piece);
        let placement = Byml::from_iter([("ID", Byml::U64(hash))]);
        let own = [
            (GYAML, Byml::from(gyaml)),
            ("Hash", Byml::U64(hash)),
            ("Phive", Byml::from_iter([("Placement", placement)])),
            ("SRTHash", Byml::U32(hash as u32)),
            (TRANSLATE, at),
            ("Rotate", turn),
        ];
        Byml::from_iter(own.into_iter().chain(more))
    };
    let named = |name: &str| vec![("Name", Byml::from(name))];
    let name = name(way);
    // An area is a box of its scale each way.
    let depth = (to - from) / 2.0;
    let wide = |along: f32| if along == 0.0 { 2.0 } else { depth };
    let size = triple([wide(d.way[0]), 2.0, wide(d.way[1])]);
    let mut dynamic: Vec<(&str, Byml)> = (BLOCK.iter().map(|k| k.get()).zip(block(way)))
        .filter_map(|(k, v)| Some((k, v?)))
        .collect();
    let leave = scene::SY_BANC_CHANGE_GO.get();
    dynamic.push((field::FIRST_EVENT_NAME.get(), leave.into()));
    let link = |to| {
        let reference = field::REFERENCE.get();
        Byml::from_iter([
            ("Dst", Byml::U64(hash(way, to))),
            (GYAML, reference.into()),
            ("Name", reference.into()),
            ("Src", Byml::U64(hash(way, Piece::Door))),
        ])
    };
    let mut door = named(name);
    door.push((DYNAMIC, Byml::from_iter(dynamic)));
    door.push((
        "Links",
        Byml::Array(vec![link(Piece::Go), link(Piece::Horse)]),
    ));
    let anchor = field::DESTINATION_ANCHOR.get();
    let (lands, turn) = d.landing(way);
    let actors = vec![
        placed(
            Piece::Go,
            anchor,
            d.point(d.between(), floor),
            d.facing(way),
            named(field::FIELD_DUNGEON_ENTRANCE_GO.get()),
        ),
        placed(
            Piece::Horse,
            anchor,
            d.point(behind, floor),
            d.facing(back(way)),
            named(field::HORSE_POS.get()),
        ),
        placed(
            Piece::Area,
            actor::AREA.get(),
            d.point(past, floor - 0.5),
            triple([0.0; 3]),
            vec![(SCALE, size)],
        ),
        placed(
            Piece::Door,
            DOOR_ACTOR.get(),
            d.point(past, floor + 4.0),
            d.facing(way),
            door,
        ),
        placed(
            Piece::Landing,
            actor::START_POS.get(),
            lands,
            turn,
            named(name),
        ),
    ];
    let reference = |slot: &str, piece| {
        Byml::from_iter([
            ("Id", Byml::from(slot)),
            ("Path", slot.into()),
            ("Reference", Byml::U64(hash(way, piece))),
        ])
    };
    let group = Byml::from_iter([
        ("Hash", Byml::U64(hash(way, Piece::Group))),
        ("Logic", module()?.into()),
        (
            "References",
            Byml::Array(vec![
                reference(field::AREA_6674.get(), Piece::Area),
                reference(
                    field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR_57CF.get(),
                    Piece::Door,
                ),
            ]),
        ),
    ]);
    Ok((actors, group))
}

/// The entrance set's logic module, as a group names it.
fn module() -> Result<String> {
    let class = field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_LOGIC_MODULE.get();
    let (set, _) = class.rsplit_once('_').context("the module is in no set")?;
    Ok(format!("Logic/Module/{set}/{class}.ain"))
}

/// Adds each boss doorway's two arrival points to `root`, the arrival
/// points by map, like another of its map's.
pub fn arrivals(root: &mut Byml) -> Result<()> {
    let maps = root.as_mut_map()?;
    for way in ways() {
        let map = DUNGEONS[way.dungeon()].node.get();
        let spots = maps.get_mut(map).with_context(|| format!("no {map}"))?;
        let spots = spots.as_mut_map()?;
        let like = spots.values().next();
        let mut spot = like.with_context(|| format!("{map} has no spot"))?.clone();
        let (at, turn) = DOORWAYS[way.dungeon()].landing(way);
        let keys = spot.as_mut_map()?;
        keys.insert(start_pos::TRANS.into(), at);
        keys.insert(start_pos::ROT.into(), turn);
        spots.insert(name(way).into(), spot);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::{BymlDoc, Romfs};

    use super::*;
    use crate::checks::{actors, load_banc, str_field, vec3};
    use crate::entrances::roll::tests::beside;
    use crate::entrances::{Entrances, Kind, Shuffle, Table, rewrite};
    use crate::rng::Rng;

    const BOSSES: Shuffle = Shuffle {
        dungeons: crate::settings::DungeonEntrances::Off,
        overworld: false,
        bosses: true,
        mixed: false,
        decoupled: false,
        spawns: false,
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
    fn banc(romfs: &Romfs, d: usize) -> (String, BymlDoc) {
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
            assert_eq!(all.len(), before + 10);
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

    /// How many doors in `root` open with a fight's intro.
    fn opening_with_intros(root: &Byml) -> usize {
        let intro = |event: Option<&str>| INTROS.iter().any(|(i, _)| event == Some(i.get()));
        (actors(root).unwrap().iter())
            .filter_map(|a| a.as_map().unwrap().get(DYNAMIC))
            .filter(|d| DOOR_EVENTS.iter().any(|key| intro(str_field(d, key))))
            .count()
    }

    #[test]
    fn no_boss_door_opens_with_an_intro_once_they_shuffle() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut before = Vec::new();
        for d in 0..8 {
            let (rel, mut doc) = banc(&romfs, d);
            before.push(opening_with_intros(&doc.root));
            place(&rel, &mut doc.root).unwrap();
            assert_eq!(opening_with_intros(&doc.root), 0, "{rel}");
        }
        // Barinade's and the Iron Knuckle's.
        assert_eq!(before, [0, 0, 1, 0, 0, 0, 0, 1]);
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
            assert!((door.yaw(Role::Into(d)) - door.yaw(Role::OutOf(d))).abs() > 3.0);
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
