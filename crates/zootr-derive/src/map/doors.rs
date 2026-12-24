//! The doors the game places between two of a dungeon's rooms (draw the
//! logic spec, 6): where each stands, what stands on its two sides, and
//! the lock on it. Its rule is the links' between its sides.

use std::collections::{BTreeSet, HashMap};

use ounce_formats::vec3::dist;
use serde::Serialize;

use crate::nav::kinds;
use zootr_game::known::actor;
use zootr_game::placed::Placement;
use zootr_game::warp::{Side, landing_at};
use zootr_logic::keys;
use zootr_logic::logic::boss_door_joins;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::{LOCK, MAIN, Room, room_part};
use zootr_logic::shape::encloses;
use zootr_logic::tools::{self, Lock};
use zootr_seed::map::pins::Floors;

/// How near a door's leaf, lattices and locks stand to its doorway, in m:
/// they stand within 1 m, and the nearest two doorways 7.9 m apart.
const DOORWAY: f32 = 3.0;

/// How far before and behind a doorway its two rooms are looked for, in
/// m, nearest first: a deep one's sill is painted as neither.
const STEPS: [f32; 3] = [1.0, 2.0, 3.0];

/// One door between two rooms.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RoomDoor {
    /// Its placement's hash, as text.
    pub id: String,
    pub at: [f32; 3],
    /// The floor it's drawn on, by its label.
    pub floor: String,
    /// What stands on each side of it, in front of it first: none for one
    /// that leads off the map.
    pub sides: Option<[DoorEnd; 2]>,
    /// The small-key door its chain lock makes it, by the id a rule's
    /// `lock:` word names.
    pub lock: Option<String>,
    /// A boss's chain lock holds it.
    pub boss: bool,
    /// Each part a small-key door's links lead into, both sides where it
    /// opens from either.
    pub into: Vec<DoorSide>,
}

/// A part a small-key door leads into, and the small keys it asks.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DoorSide {
    /// As the keys file names it (`12b`).
    pub part: String,
    /// The small keys its keys rule asks, by the key calculator's worst
    /// spend order (`keys.derived.toml`, yours over it), fewest first.
    /// Several where items or an age change the count, none where no rule
    /// names it (no key asked).
    pub keys: Vec<u32>,
}

/// What a door's side stands in: the zone drawn there, or else the room.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DoorEnd {
    pub room: u32,
    pub part: String,
}

/// A doorway as the game places it: what stands in it, what names it
/// first, and the locks on it.
struct Doorway<'p> {
    parts: Vec<&'p Placement>,
    lock: Option<u64>,
    boss: bool,
}

/// Each doorway among `placed`: the wall the game puts in each to hold
/// Link back while it opens, then what stands with none, a boss's door and
/// some shutters.
fn doorways(placed: &[Placement]) -> Vec<Doorway<'_>> {
    let rank = |p: &Placement| match kinds::word(&p.name) {
        _ if *p.name == **actor::PUSH_AIR_WALL_DOOR_FRONT => Some(0),
        Some("door" | "shutter") => Some(1),
        Some("lock") => Some(2),
        _ => None,
    };
    let mut parts: Vec<(u8, &Placement)> = (placed.iter())
        .filter(|p| p.hash.is_some())
        .filter_map(|p| Some((rank(p)?, p)))
        .collect();
    parts.sort_by_key(|(rank, p)| (*rank, p.hash));
    let small = keys::doors::doors(placed);
    let mut out: Vec<Doorway> = vec![];
    for (_, p) in parts {
        let near = |d: &Doorway| dist(d.parts[0].pose.at, p.pose.at) < DOORWAY;
        let i = out.iter().position(near).unwrap_or_else(|| {
            out.push(Doorway {
                parts: vec![],
                lock: None,
                boss: false,
            });
            out.len() - 1
        });
        let own = small.get(&p.hash.unwrap_or_default()).copied();
        out[i].parts.push(p);
        out[i].lock = out[i].lock.or(own);
        out[i].boss |= tools::lock(&p.name) == Some(Lock::Boss);
    }
    out
}

/// A room and the point on a door's side that found it.
type Found = (u32, [f32; 3]);

/// The rooms on a doorway's two sides, in front of it first: the first of
/// its parts and steps to find two, since its wall doesn't always turn
/// with it. Where all find one room, the other is the one a part of it
/// says it's in (`own`), a corridor the game's map paints as the hall it
/// leaves. None where a side finds none.
fn between(
    door: &Doorway,
    room_at: impl Fn([f32; 3]) -> Option<u32>,
    own: &HashMap<u64, u32>,
) -> Option<[Found; 2]> {
    let side = |p: &Placement, side, ahead| {
        let at = landing_at(&p.pose, side, ahead);
        Some((room_at(at)?, at))
    };
    let pairs: Vec<[Found; 2]> = (door.parts.iter())
        .flat_map(|p| STEPS.map(|ahead| (*p, ahead)))
        .filter_map(|(p, ahead)| Some([side(p, Side::Front, ahead)?, side(p, Side::Back, ahead)?]))
        .collect();
    let two = pairs.iter().find(|[a, b]| a.0 != b.0).copied();
    two.or_else(|| {
        let [a, b] = *pairs.first()?;
        let named = (door.parts.iter()).filter_map(|p| own.get(&p.hash?));
        let other = named.copied().find(|r| *r != a.0).unwrap_or(b.0);
        Some([a, (other, b.1)])
    })
}

/// A boss door's sides, `joins` the rooms logic says it's between: the
/// game's map paints some boss rooms as the hall before them.
fn boss_sides(sides: Option<[Found; 2]>, joins: Option<[u32; 2]>) -> Option<[Found; 2]> {
    let Some([hall, room]) = joins else {
        return sides;
    };
    let [a, b] = sides?;
    Some(match a.0 == room || (b.0 == hall && a.0 != hall) {
        true => [(room, a.1), (hall, b.1)],
        false => [(hall, a.1), (room, b.1)],
    })
}

/// Each door among `placed` between two of `rooms`, and each small-key and
/// boss door whatever its sides. `room_at` says the room at a point, `own`
/// the room a placement names.
pub(super) fn doors(
    placed: &[Placement],
    book: &Book,
    rooms: &[&Room],
    floors: &Floors,
    room_at: impl Fn([f32; 3]) -> Option<u32>,
    own: &HashMap<u64, u32>,
) -> Vec<RoomDoor> {
    let boss_joins = (rooms.first()).and_then(|r| boss_door_joins(&r.node));
    (doorways(placed).into_iter())
        .filter_map(|d| {
            let mut sides = between(&d, &room_at, own);
            if d.boss {
                sides = boss_sides(sides, boss_joins);
            }
            let two = sides.is_some_and(|[a, b]| a.0 != b.0);
            if !two && d.lock.is_none() && !d.boss {
                return None;
            }
            let at = d.parts[0].pose.at;
            let lock = d.lock.map(|l| l.to_string());
            Some(RoomDoor {
                id: d.parts[0].hash?.to_string(),
                at,
                floor: floors.at(at[1]),
                sides: sides.map(|s| s.map(|(room, at)| end(floors, rooms, room, at))),
                into: (lock.as_ref()).map_or(vec![], |id| behind(book, rooms, id)),
                lock,
                boss: d.boss,
            })
        })
        .collect()
}

/// What stands at `at` in `room`: the zone drawn round it on its floor, or
/// else the room itself.
fn end(floors: &Floors, rooms: &[&Room], room: u32, at: [f32; 3]) -> DoorEnd {
    let floor = floors.at(at[1]);
    let zone = (rooms.iter())
        .filter(|r| r.file.room == room)
        .flat_map(|r| &r.file.part)
        .find(|p| p.floor.as_ref() == Some(&floor) && encloses(&p.outline, [at[0], at[2]]));
    DoorEnd {
        room,
        part: zone.map_or(MAIN, |p| p.key).to_string(),
    }
}

/// The words of a need, its brackets aside.
fn words(needs: &str) -> impl Iterator<Item = &str> {
    needs
        .split(|c: char| c.is_whitespace() || c == '(' || c == ')')
        .filter(|w| !w.is_empty())
}

/// The parts the links through door `id` among `rooms` lead into, each
/// with the small keys its place's keys rules ask of it.
fn behind(book: &Book, rooms: &[&Room], id: &str) -> Vec<DoorSide> {
    let lock = format!("{LOCK}{id}");
    let into: BTreeSet<String> = (rooms.iter())
        .flat_map(|r| &r.file.link)
        .filter(|l| words(&l.needs).any(|w| w == lock))
        .map(|l| room_part(l.to, l.to_part))
        .collect();
    let place = (rooms.first()).and_then(|r| book.places.iter().find(|p| p.holds(&r.node)));
    let rules = place.map_or(&[][..], |p| &p.keys);
    (into.into_iter())
        .map(|part| {
            let keys: BTreeSet<u32> = (rules.iter())
                .filter(|r| r.part == part)
                .flat_map(|r| words(&r.needs))
                .filter_map(|w| w.strip_prefix("keys:")?.rsplit(':').next()?.parse().ok())
                .collect();
            DoorSide {
                part,
                keys: keys.into_iter().collect(),
            }
        })
        .collect()
}
