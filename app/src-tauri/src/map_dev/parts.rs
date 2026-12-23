//! Dev mode's warps to a map's parts (logic layout spec, "To a map's
//! part"): each area's maps, the share of a map an area holds (the lake
//! and the ranch in the field's), and each dungeon room. A warp lands at
//! the part's arrival nearest its middle. A part with none of its own
//! lands at the map's arrival nearest one of its doors, then beside it,
//! and a room with no door beside its own placement nearest its middle.

use std::collections::{BTreeSet, HashMap};

use anyhow::Context;
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;
use serde::Serialize;
use specta::Type;
use tauri::Manager;
use zootr::area_volumes::Regions;
use zootr::config::Config;
use zootr::map::art::Area;
use zootr::placed::{self, Placement};
use zootr::rules::rooms::{Room, spot};
use zootr::warp::{self, Side};
use zootr_live::dev::stand::Spot;
use zootr_live::dev::{self, Place};

use super::DevLogics;
use crate::map::{Maps, nearest_first};
use crate::{Res, blocking, romfs};

/// How near two door leaves of different rooms stand to be one door's,
/// in m, as the room derive pairs them.
const LEAVES: f32 = 1.2;
/// How far past a leaf its side is judged, in m.
const PAST: f32 = 1.0;
/// How many of a doorless room's placements its menu offers.
const THINGS: usize = 8;

/// Where a warp to a part lands.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct Landing {
    /// The arrival, `MAP/SPOT`.
    place: String,
    /// What Link then stands beside, by placement hash as text, for a
    /// part with no arrival of its own: a door, else a placement of its.
    beside: Option<String>,
    /// Which side of it: a door's own part's.
    spot: Spot,
    /// What the menu calls it: the arrival's spot, or the door.
    label: String,
}

/// A part of the map dev mode warps to.
#[derive(Debug, PartialEq, Serialize, Type)]
pub(crate) struct MapPart {
    /// The pause map's area it's in, by name.
    area: String,
    map: String,
    /// A dungeon room's number. None for a whole map.
    room: Option<u32>,
    /// What the menu calls it: its age, or its room.
    label: String,
    /// Where a warp lands, the nearest its middle first. Never empty.
    landings: Vec<Landing>,
}

/// A placement a part's warp can stand beside: a door, else any of the
/// part's own.
#[derive(Clone, Debug, PartialEq)]
struct Beside {
    hash: u64,
    at: [f32; 3],
    spot: Spot,
    what: What,
}

/// What a warp stands beside: a door, by the room on its other side when
/// it has one, else a placement by its name.
#[derive(Clone, Debug, PartialEq)]
enum What {
    Door(Option<u32>),
    Placed(String),
}

/// Whether a placement named `name` is a door's leaf: a door or a
/// shutter, not an enemy passing for one or a cutscene's copy.
fn door_like(name: &str) -> bool {
    !name.starts_with("Enemy_")
        && !name.starts_with("Dm_")
        && (name.split('_')).any(|p| p.ends_with("Door") || p.ends_with("Shutter"))
}

/// The middle of `points`, `None` for none.
fn middle(points: impl IntoIterator<Item = [f32; 3]>) -> Option<[f32; 3]> {
    let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
    for p in points {
        (0..3).for_each(|i| sum[i] += p[i]);
        n += 1.0;
    }
    (n > 0.0).then(|| sum.map(|s| s / n))
}

/// Room `room`'s door leaves among `placed`, by the room each names
/// (`rooms_of`). A door carries a leaf for each room it joins, so a leaf's
/// own side is the one away from the other room's leaf beside it.
fn room_doors(placed: &[Placement], rooms_of: &HashMap<u64, u32>, room: u32) -> Vec<Beside> {
    let leaves: Vec<(&Placement, u64, u32)> = (placed.iter())
        .filter(|p| door_like(&p.name))
        .filter_map(|p| {
            let hash = p.hash?;
            Some((p, hash, *rooms_of.get(&hash)?))
        })
        .collect();
    (leaves.iter())
        .filter(|(_, _, r)| *r == room)
        .map(|&(leaf, hash, _)| {
            let other = (leaves.iter())
                .map(|(o, _, r)| (flat(o.pose.at, leaf.pose.at), o.pose.at, *r))
                .filter(|&(d, _, r)| r != room && d <= LEAVES)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let (spot, to) = match other {
                Some((_, at, r)) => (own_side(leaf, at), Some(r)),
                None => (Spot::Auto, None),
            };
            Beside {
                hash,
                at: leaf.pose.at,
                spot,
                what: What::Door(to),
            }
        })
        .collect()
}

/// The side of `leaf`, front or back, away from the other room's leaf
/// standing at `other`. A door faces as placed ([`warp::facing`] turns
/// only chests and the signboard).
fn own_side(leaf: &Placement, other: [f32; 3]) -> Spot {
    let front = flat(warp::landing_at(&leaf.pose, Side::Front, PAST), other);
    let back = flat(warp::landing_at(&leaf.pose, Side::Back, PAST), other);
    Spot::Side(if front >= back {
        Side::Front
    } else {
        Side::Back
    })
}

/// The door leaves among `placed` standing where `kept` says: an area's
/// share of a map, which names no rooms.
fn doors_where(placed: &[Placement], kept: impl Fn([f32; 3]) -> bool) -> Vec<Beside> {
    (placed.iter())
        .filter(|p| door_like(&p.name) && kept(p.pose.at))
        .filter_map(|p| {
            Some(Beside {
                hash: p.hash?,
                at: p.pose.at,
                spot: Spot::Auto,
                what: What::Door(None),
            })
        })
        .collect()
}

/// Room `room`'s own placements among `placed`, by the room each names
/// (`rooms_of`), for a room with no door: beside one as a check's warp
/// stands.
fn room_things(placed: &[Placement], rooms_of: &HashMap<u64, u32>, room: u32) -> Vec<Beside> {
    (placed.iter())
        .filter_map(|p| {
            let hash = p.hash?;
            (rooms_of.get(&hash) == Some(&room)).then(|| Beside {
                hash,
                at: p.pose.at,
                spot: Spot::Auto,
                what: What::Placed(p.name.clone()),
            })
        })
        .collect()
}

/// Where a warp to a part lands, the nearest its `middle` first: its
/// `own` arrivals, else each of its `doors`, else the first [`THINGS`] of
/// its `things`, each from the arrival of the map (`map`) nearest it, by
/// where `spots` puts each.
fn landings(
    own: Vec<&Place>,
    map: &[&Place],
    spots: &HashMap<String, [f32; 3]>,
    doors: &[Beside],
    things: &[Beside],
    middle: Option<[f32; 3]>,
) -> Vec<Landing> {
    if !own.is_empty() {
        let sorted = match middle {
            Some(at) => nearest_first(own, spots, at),
            None => own,
        };
        return (sorted.into_iter())
            .map(|p| Landing {
                place: p.to_string(),
                beside: None,
                spot: Spot::Auto,
                label: p.spot.clone(),
            })
            .collect();
    }
    let (mut by, most) = match doors.is_empty() {
        true => (things.to_vec(), THINGS),
        false => (doors.to_vec(), usize::MAX),
    };
    if let Some(at) = middle {
        let away = |d: &Beside| (0..3).map(|i| (d.at[i] - at[i]).powi(2)).sum::<f32>();
        by.sort_by(|a, b| away(a).total_cmp(&away(b)));
    }
    (by.iter())
        .filter_map(|d| {
            let from = *nearest_first(map.iter().copied(), spots, d.at).first()?;
            Some(Landing {
                place: from.to_string(),
                beside: Some(d.hash.to_string()),
                spot: d.spot,
                label: match &d.what {
                    What::Door(Some(r)) => format!("door to room {r}"),
                    What::Door(None) => format!("door, from {}", from.spot),
                    What::Placed(name) => format!("beside {name}"),
                },
            })
        })
        .take(most)
        .collect()
}

/// What the menu calls an area's map: its age, and whether it's the
/// alternative one.
fn map_label(map: &str) -> String {
    let age = match placed::era(zootr::world::plain_map(map)) {
        Some(true) => "Child",
        Some(false) => "Adult",
        None => "Map",
    };
    match zootr::world::plain_map(map) != map {
        true => format!("{age}, alternative"),
        false => age.into(),
    }
}

/// What the menu calls a dungeon's room `n`, named `name`.
fn room_label(n: u32, name: &str) -> String {
    match name == format!("Room {n:02}") {
        true => name.into(),
        false => format!("{n:02} {name}"),
    }
}

/// Every part of `areas` a warp lands in: each area's maps, cut to its
/// share where `regions` splits one, and each dungeon's rooms as `rooms`
/// has them. A part no warp lands in is left out.
fn parts(
    romfs: &Romfs,
    areas: &[Area],
    regions: &HashMap<String, Regions>,
    rooms: &[Room],
    places: &BTreeSet<Place>,
) -> anyhow::Result<Vec<MapPart>> {
    let mut maps: BTreeSet<String> = (areas.iter())
        .flat_map(|a| a.maps.iter().flatten().cloned())
        .collect();
    let alternatives: Vec<String> = (maps.iter())
        .map(|m| zootr::world::alternative_map(m))
        .filter(|m| places.iter().any(|p| &p.map == m))
        .collect();
    maps.extend(alternatives);
    let placed = placed::placed_by_map(romfs, |rel| maps.contains(placed::map_of(rel)))?;
    let mut spots: HashMap<&str, HashMap<String, [f32; 3]>> = HashMap::new();
    for m in &maps {
        spots.insert(m, dev::spots(romfs, m)?);
    }
    let on = |map: &str| -> Vec<&Place> { places.iter().filter(|p| p.map == map).collect() };
    let mut out = vec![];
    let mut push = |area: &Area, map: &str, room: Option<u32>, label: String, l: Vec<Landing>| {
        if !l.is_empty() {
            out.push(MapPart {
                area: area.name.clone(),
                map: map.to_owned(),
                room,
                label,
                landings: l,
            });
        }
    };
    for area in areas {
        let dungeon = area.pictures[0] == area.pictures[1];
        let mut own: Vec<String> = area.maps.iter().flatten().cloned().collect();
        own.dedup();
        let alternatives: Vec<String> = (own.iter())
            .map(|m| zootr::world::alternative_map(m))
            .filter(|m| maps.contains(m))
            .collect();
        own.extend(alternatives);
        for map in &own {
            let here = placed.get(map).map(Vec::as_slice).unwrap_or_default();
            let spots = &spots[map.as_str()];
            let all = on(map);
            let split = regions.get(zootr::world::plain_map(map));
            let kept = |at: [f32; 3]| match split.map(|r| (r.at(at), r.main())) {
                None => true,
                Some((Some(name), _)) => name == area.name,
                Some((None, main)) => main == Some(area.name.as_str()),
            };
            let mine: Vec<&Place> = (all.iter().copied())
                .filter(|p| spots.get(&p.spot).is_some_and(|&at| kept(at)))
                .collect();
            let doors = doors_where(here, kept);
            let mid = middle(here.iter().map(|p| p.pose.at).filter(|&at| kept(at)));
            let label = match dungeon {
                true => "Whole dungeon".into(),
                false => map_label(map),
            };
            push(
                area,
                map,
                None,
                label,
                landings(mine, &all, spots, &doors, &[], mid),
            );
            if !dungeon {
                continue;
            }
            let rooms_of = placed::rooms_in(romfs, map)?;
            let mut held: Vec<&Room> = rooms.iter().filter(|r| &r.node == map).collect();
            held.sort_by_key(|r| r.file.room);
            for room in held {
                let n = room.file.room;
                let arrive: BTreeSet<u32> = room.file.arrival.iter().map(|s| s.hash).collect();
                let mine: Vec<&Place> = (all.iter().copied())
                    .filter(|p| arrive.contains(&spot(&p.map, &p.spot)))
                    .collect();
                let doors = room_doors(here, &rooms_of, n);
                let things = room_things(here, &rooms_of, n);
                let mid = middle(
                    (here.iter())
                        .filter(|p| p.hash.and_then(|h| rooms_of.get(&h)) == Some(&n))
                        .map(|p| p.pose.at),
                );
                let label = room_label(n, &room.file.name);
                push(
                    area,
                    map,
                    Some(n),
                    label,
                    landings(mine, &all, spots, &doors, &things, mid),
                );
            }
        }
    }
    Ok(out)
}

/// Every part of the map a warp lands in, for the logic dev mode reads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_map_parts(app: tauri::AppHandle) -> Res<Vec<MapPart>> {
    blocking(move || {
        let config = Config::load()?;
        let romfs = romfs(&config)?;
        let (areas, regions) = app.state::<Maps>().areas(&app)?;
        let (logic, _) = app.state::<DevLogics>().logic()?;
        let places = app.state::<crate::dev_panel::Places>().get(&config)?;
        parts(&romfs, &areas, &regions, &logic.book.rooms, &places)
    })
    .await
}

/// Teleport Link to `place`, then beside the placement `beside` on its
/// `spot` when one is given: a warp to a map's part. Says what the game did.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_warp_part(
    place: String,
    beside: Option<String>,
    spot: Spot,
) -> Res<String> {
    blocking(move || {
        let config = Config::load()?;
        let romfs = romfs(&config)?;
        let game_dir = config.game.as_ref().context("Set the game dump first")?;
        let game = crate::dev_panel::dev_game()?;
        let went = game.teleport(&romfs, game_dir, &place, beside.as_deref(), spot, None)?;
        Ok(went.to_string())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr::placed::Pose;

    fn leaf(name: &str, hash: u64, at: [f32; 3]) -> Placement {
        Placement {
            name: name.into(),
            hash: Some(hash),
            label: None,
            pose: Pose {
                at,
                rotate: [0.0; 3],
                scale: [1.0; 3],
            },
            presence: None,
        }
    }

    fn place(map: &str, spot: &str) -> Place {
        Place {
            map: map.into(),
            spot: spot.into(),
        }
    }

    #[test]
    fn a_door_is_a_door_or_a_shutter_and_never_an_enemy() {
        assert!(door_like("Obj_FakeTemple_Door_A_01"));
        assert!(door_like("Obj_FakeSwitchShutter_A_02"));
        assert!(door_like("Obj_Door_FakeHinge"));
        assert!(!door_like("Enemy_FakeDoor"));
        assert!(!door_like("Dm_Obj_FakeDoor"));
        assert!(!door_like("Obj_FakeDoorChainLock"));
        assert!(!door_like("Obj_FakeTBox_A_01"));
    }

    /// A shutter between rooms 1 and 2: each leaf faces `+Z`, room 1's
    /// standing on the `-Z` side.
    #[test]
    fn a_rooms_door_is_its_own_leaf_on_its_own_side() {
        let placed = [
            leaf("Obj_FakeShutter_A_01", 10, [0.0, 0.0, -0.3]),
            leaf("Obj_FakeShutter_A_01", 20, [0.0, 0.0, 0.3]),
            leaf("Obj_FakeShutter_A_01", 30, [9.0, 0.0, 0.0]),
            leaf("Obj_FakeTBox_A_01", 40, [1.0, 0.0, 0.0]),
        ];
        let rooms_of = HashMap::from([(10, 1), (20, 2), (30, 1), (40, 1)]);
        let one = room_doors(&placed, &rooms_of, 1);
        assert_eq!(
            one,
            [
                Beside {
                    hash: 10,
                    at: [0.0, 0.0, -0.3],
                    spot: Spot::Side(Side::Back),
                    what: What::Door(Some(2)),
                },
                Beside {
                    hash: 30,
                    at: [9.0, 0.0, 0.0],
                    spot: Spot::Auto,
                    what: What::Door(None),
                },
            ]
        );
        let two = room_doors(&placed, &rooms_of, 2);
        assert_eq!(two[0].spot, Spot::Side(Side::Front));
        assert_eq!(two[0].what, What::Door(Some(1)));
        assert!(room_doors(&placed, &rooms_of, 3).is_empty());
    }

    #[test]
    fn a_share_of_a_map_has_the_doors_standing_in_it() {
        let placed = [
            leaf("Obj_Door_FakeHinge", 1, [0.0; 3]),
            leaf("Obj_Door_FakeHinge", 2, [50.0, 0.0, 0.0]),
        ];
        let doors = doors_where(&placed, |at| at[0] > 10.0);
        assert_eq!(doors.len(), 1);
        assert_eq!((doors[0].hash, doors[0].spot), (2, Spot::Auto));
    }

    #[test]
    fn a_part_lands_at_its_own_arrival_nearest_its_middle() {
        let gate = place("FakeField_Child", "FakeGate");
        let bridge = place("FakeField_Child", "FakeBridge");
        let spots = HashMap::from([
            ("FakeGate".to_string(), [0.0, 0.0, 0.0]),
            ("FakeBridge".to_string(), [100.0, 0.0, 0.0]),
        ]);
        let door = Beside {
            hash: 7,
            at: [50.0, 0.0, 0.0],
            spot: Spot::Auto,
            what: What::Door(None),
        };
        let l = landings(
            vec![&gate, &bridge],
            &[&gate, &bridge],
            &spots,
            std::slice::from_ref(&door),
            &[],
            Some([90.0, 0.0, 0.0]),
        );
        let to: Vec<&str> = l.iter().map(|l| l.place.as_str()).collect();
        assert_eq!(
            to,
            ["FakeField_Child/FakeBridge", "FakeField_Child/FakeGate"]
        );
        assert!(
            l.iter().all(|l| l.beside.is_none()),
            "its own arrival needs no door"
        );
        assert_eq!(l[0].label, "FakeBridge");
    }

    #[test]
    fn a_part_with_no_arrival_lands_beside_its_door_nearest_its_middle() {
        let gate = place("FakeKeep", "FakeGate");
        let back = place("FakeKeep", "FakeBack");
        let spots = HashMap::from([
            ("FakeGate".to_string(), [0.0, 0.0, 0.0]),
            ("FakeBack".to_string(), [100.0, 0.0, 0.0]),
        ]);
        let door = |hash, x, to| Beside {
            hash,
            at: [x, 0.0, 0.0],
            spot: Spot::Side(Side::Back),
            what: What::Door(to),
        };
        let doors = [door(7, 10.0, Some(3)), door(8, 80.0, None)];
        let l = landings(
            vec![],
            &[&gate, &back],
            &spots,
            &doors,
            &[],
            Some([70.0, 0.0, 0.0]),
        );
        assert_eq!(
            l[0],
            Landing {
                place: "FakeKeep/FakeBack".into(),
                beside: Some("8".into()),
                spot: Spot::Side(Side::Back),
                label: "door, from FakeBack".into(),
            }
        );
        assert_eq!(l[1].place, "FakeKeep/FakeGate");
        assert_eq!(l[1].label, "door to room 3");
        assert!(
            landings(vec![], &[], &spots, &doors, &[], None).is_empty(),
            "no arrival on the map"
        );
        assert!(
            landings(vec![], &[&gate], &spots, &[], &[], None).is_empty(),
            "no door"
        );
    }

    #[test]
    fn a_room_with_no_door_lands_beside_its_own_placement_nearest_its_middle() {
        let placed = [
            leaf("Obj_FakeTBox_A_01", 1, [0.0; 3]),
            leaf("Obj_FakeTorch_A_01", 2, [60.0, 0.0, 0.0]),
            leaf("Obj_FakeTorch_A_01", 3, [90.0, 0.0, 0.0]),
        ];
        let rooms_of = HashMap::from([(1, 4), (2, 4), (3, 5)]);
        let things = room_things(&placed, &rooms_of, 4);
        assert_eq!(things.len(), 2, "only room 4's own");
        let gate = place("FakeKeep", "FakeGate");
        let back = place("FakeKeep", "FakeBack");
        let spots = HashMap::from([
            ("FakeGate".to_string(), [0.0, 0.0, 0.0]),
            ("FakeBack".to_string(), [100.0, 0.0, 0.0]),
        ]);
        let l = landings(
            vec![],
            &[&gate, &back],
            &spots,
            &[],
            &things,
            Some([50.0, 0.0, 0.0]),
        );
        assert_eq!(
            l[0],
            Landing {
                place: "FakeKeep/FakeBack".into(),
                beside: Some("2".into()),
                spot: Spot::Auto,
                label: "beside Obj_FakeTorch_A_01".into(),
            }
        );
        assert_eq!(l[1].place, "FakeKeep/FakeGate");
        assert_eq!(l.len(), 2);
        let many: Vec<Beside> = (0..20u64)
            .map(|i| Beside {
                hash: 10 + i,
                ..things[0].clone()
            })
            .collect();
        assert_eq!(
            landings(vec![], &[&gate], &spots, &[], &many, None).len(),
            THINGS,
            "a few, not every placement"
        );
        let door = Beside {
            what: What::Door(None),
            ..things[1].clone()
        };
        let by_door = landings(vec![], &[&gate], &spots, &[door], &things, None);
        assert_eq!(by_door.len(), 1, "a door goes before its room's placements");
    }

    #[test]
    fn a_middle_is_the_mean_of_its_points() {
        assert_eq!(
            middle([[0.0, 2.0, 4.0], [2.0, 4.0, 0.0]]),
            Some([1.0, 3.0, 2.0])
        );
        assert_eq!(middle([]), None);
    }

    #[test]
    fn a_part_is_named_by_its_age_or_its_room() {
        assert_eq!(map_label("FakeField_Child"), "Child");
        assert_eq!(
            map_label("FakeField_Adult_Alternative"),
            "Adult, alternative"
        );
        assert_eq!(map_label("FakeKeep"), "Map");
        assert_eq!(room_label(3, "Fake Hall"), "03 Fake Hall");
        assert_eq!(room_label(8, "Room 08"), "Room 08");
    }
}
