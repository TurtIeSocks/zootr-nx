//! `zootr logic derive --map-pins`: each check, and each teller of a
//! dedicated hint, standing past its area
//! picture's edge, walked over the navmesh toward the picture's middle,
//! its room's badge where the walk first comes a pin's radius inside the
//! picture ([`zootr_seed::map::past`]), and its room numbered: checks whose rooms share
//! floor past the picture share one. The walk aims at the floor it reaches nearest the
//! middle, in any part: the Great Fairies' fountains and the castle's
//! courtyard join no floor of their map's main part.
//!
//! A Great Fairy's fountain inside its picture is a room too: each check
//! in it, its badge at the fountain's door ([`fountains::door`]).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};
use ounce_romfs::Romfs;

use super::{drawn, fountains, room_plans, rooms, with_plans};
use crate::nav::Level;
use crate::nav::graph::Arc;
use crate::nav::route::plan;
use zootr_game::known::MapName;
use zootr_seed::map::art::Area;
use zootr_seed::map::past::{PIN_RADII, Past, PastFile};
use zootr_seed::map::pins::{self, Pin};

/// How far a check may stand off the navmesh for its walk to start on the
/// floor nearest it, in m: the Master Sword's pedestal stands it 8 m over
/// the floor.
const ONTO_MESH: f32 = 10.0;

/// Every check and teller past its picture's edge, walked onto it.
pub fn walked(romfs: &Romfs) -> Result<Vec<Past>> {
    let heights = with_plans::floors(romfs)?;
    let mut spots = zootr_seed::generate::plando::pins(romfs, &heights)?.spots;
    spots.extend(pins::teller_spots());
    let pins = pins::posed(romfs, &heights, &spots)?;
    let (areas, _) = drawn::pictured(romfs, &with_plans::baked(romfs)?)?;
    let mut by_map: BTreeMap<MapName, Vec<&Pin>> = BTreeMap::new();
    for p in &pins {
        if past_the_edge(&areas, p) {
            by_map.entry(MapName::of(&p.map)).or_default().push(p);
        }
    }
    let named = |hash: u64| spots.iter().find(|s| s.hash == hash).map(|s| s.name());
    let (mut out, mut unwalked) = (Vec::new(), Vec::new());
    for (map, pins) in by_map {
        let frame = frame_of(&areas, &map)?;
        let r = frame[2] / PIN_RADII;
        let level = Level::of(romfs, &map)?;
        let graph = level.graph();
        let walked = out.len();
        for p in pins {
            let name = named(p.hash).unwrap_or_default();
            let Some(start) = graph.nearest_floor(p.at, ONTO_MESH, |_| true) else {
                unwalked.push(format!("{name} in {map} at {:?}: off the navmesh", p.at));
                continue;
            };
            let reached = reached(&graph.arcs, start.face);
            let Some(goal) = nearest_middle(&graph.centers, |f| reached[f], frame, r) else {
                unwalked.push(format!(
                    "{name} in {map} at {:?}: the navmesh joins it to no floor on the picture",
                    p.at
                ));
                continue;
            };
            let route = match plan(&graph, start.at, goal) {
                Ok(route) => route,
                Err(e) => {
                    unwalked.push(format!("{name} in {map} at {:?} to {goal:?}: {e}", p.at));
                    continue;
                }
            };
            let walk: Vec<[f32; 3]> = route.waypoints.iter().map(|w| w.at).collect();
            let Some(at) = entered(&walk, frame, r) else {
                unwalked.push(format!(
                    "{name} in {map}: its walk never comes onto the picture"
                ));
                continue;
            };
            out.push(Past {
                name: name.to_owned(),
                hash: p.hash,
                map,
                room: 0,
                from: p.at,
                at,
            });
        }
        // Rooms by the graph the walk takes: a crawl or a climb the room
        // plan's navmesh doesn't know can join two floors.
        let joins = rooms::joined(&graph, &rooms::locked_doors(&level.placed));
        // A face over the picture's edge is floor past it too: the Temple of
        // Time's altar joins the rest of its hall only by such faces.
        let outside = |f: usize| {
            let corners = level.mesh.ring(f);
            (corners.iter()).any(|e| !room_plans::inside(frame, level.mesh.vertices[e.a]))
        };
        numbered(&mut out[walked..], |p| {
            let start = graph.nearest_floor(p.from, ONTO_MESH, |_| true);
            room_plans::spread(&joins, start.map(|s| s.face), outside)
        });
    }
    out.extend(fountains(romfs, &areas, &pins, &out, named)?);
    anyhow::ensure!(
        unwalked.is_empty(),
        "no walk onto the picture:\n{}",
        unwalked.join("\n")
    );
    Ok(out)
}

/// What a Great Fairy's fountain's checks' names hold: the maps derive
/// reads for fountains inside their pictures.
const GREAT_FAIRY: &str = "Great Fairy";

/// Each of `pins` in a Great Fairy's fountain inside its picture, its
/// badge at the fountain's door, numbered after the rooms `past` already
/// numbers on its map. A fountain is found by its Great Fairy's check,
/// and holds every check on its floor ([`fountains::holds`]).
fn fountains<'a>(
    romfs: &Romfs,
    areas: &[Area],
    pins: &[Pin],
    past: &[Past],
    named: impl Fn(u64) -> Option<&'a str>,
) -> Result<Vec<Past>> {
    let inside_one = |p: &Pin| {
        p.room.is_none()
            && !p.left_out()
            && framing(areas, &p.map).any(|(_, f)| inside(f, 0.0, p.at))
    };
    let fairy = |p: &Pin| named(p.hash).is_some_and(|n| n.contains(GREAT_FAIRY));
    let fairies: Vec<&Pin> = pins.iter().filter(|p| inside_one(p) && fairy(p)).collect();
    let maps: BTreeSet<MapName> = fairies.iter().map(|p| MapName::of(&p.map)).collect();
    let mut out = Vec::new();
    for map in maps {
        let level = Level::of(romfs, &map)?;
        let placed = || (level.placed.iter()).map(|p| (p.name.as_str(), p.pose.at));
        let mut n = (past.iter())
            .filter(|p| p.map == map)
            .map(|p| p.room)
            .max()
            .unwrap_or(0);
        for f in fairies.iter().filter(|p| p.map == map) {
            let pieces = fountains::pieces(placed(), f.at);
            let Some(door) = fountains::door(&pieces, f.at) else {
                continue;
            };
            n += 1;
            let held = (pins.iter())
                .filter(|p| p.map == map && inside_one(p))
                .filter(|p| fountains::holds(&pieces, f.at, door, p.at));
            out.extend(held.map(|p| Past {
                name: named(p.hash).unwrap_or_default().to_owned(),
                hash: p.hash,
                map,
                room: n,
                from: p.at,
                at: door,
            }));
        }
    }
    Ok(out)
}

/// Numbers the rooms of `past`, one map's, from 1: two whose `faces`
/// share one are in one room.
fn numbered(past: &mut [Past], faces: impl Fn(&Past) -> Vec<usize>) {
    let mut rooms: Vec<BTreeSet<usize>> = Vec::new();
    for p in past {
        let these: BTreeSet<usize> = faces(p).into_iter().collect();
        let i = match rooms.iter().position(|r| !r.is_disjoint(&these)) {
            Some(i) => {
                rooms[i].extend(these);
                i
            }
            None => {
                rooms.push(these);
                rooms.len() - 1
            }
        };
        p.room = i as u32 + 1;
    }
}

/// [`walked`]'s pins as the file the map reads.
pub fn file(past: Vec<Past>) -> Result<String> {
    let head = "# Written by `zootr logic derive --map-pins`: never edited by hand.\n";
    Ok(format!(
        "{head}\n{}",
        toml::to_string(&PastFile { pin: past })?
    ))
}

/// The areas that draw `map` in a frame, as a picture rather than floors,
/// and not as a room plan.
fn framing<'a>(areas: &'a [Area], map: &str) -> impl Iterator<Item = (&'a Area, [f32; 4])> {
    (areas.iter())
        .filter(|a| !a.dungeon && a.host.is_none())
        .filter(move |a| a.maps.iter().any(|m| m.as_deref() == Some(map)))
        .filter_map(|a| Some((a, a.frame?)))
}

/// Whether `pin` stands in a map an area draws in a frame, outside every
/// such frame, and not in a grotto (which has its own room plan).
fn past_the_edge(areas: &[Area], pin: &Pin) -> bool {
    pin.room.is_none()
        && !pin.left_out()
        && framing(areas, &pin.map).next().is_some()
        && framing(areas, &pin.map).all(|(_, f)| !inside(f, 0.0, pin.at))
}

/// The one frame `map` draws in.
fn frame_of(areas: &[Area], map: &MapName) -> Result<[f32; 4]> {
    let frames: Vec<(&Area, [f32; 4])> = framing(areas, map).collect();
    match frames.as_slice() {
        [(_, f)] => Ok(*f),
        _ => bail!(
            "{map} draws in {} areas' frames: {:?}",
            frames.len(),
            frames.iter().map(|(a, _)| &a.name).collect::<Vec<_>>()
        ),
    }
}

/// Each face `arcs` lead to from face `from`.
fn reached(arcs: &[Vec<Arc>], from: usize) -> Vec<bool> {
    let mut seen = vec![false; arcs.len()];
    seen[from] = true;
    let mut todo = vec![from];
    while let Some(f) = todo.pop() {
        for a in &arcs[f] {
            if !seen[a.to] {
                seen[a.to] = true;
                todo.push(a.to);
            }
        }
    }
    seen
}

/// The middle of the face `keep` takes nearest the middle of `frame`,
/// among those `r` or more inside it: `centers` holds each face's middle.
fn nearest_middle(
    centers: &[[f32; 3]],
    keep: impl Fn(usize) -> bool,
    frame: [f32; 4],
    r: f32,
) -> Option<[f32; 3]> {
    let [left, top, w, d] = frame;
    let middle = [left + w / 2.0, top + d / 2.0];
    let far = |c: &[f32; 3]| (c[0] - middle[0]).hypot(c[2] - middle[1]);
    (centers.iter().enumerate())
        .filter(|&(f, c)| keep(f) && inside(frame, r, *c))
        .map(|(_, c)| *c)
        .min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// Whether `at` lies `r` or more inside `frame` (left, top, width, depth).
fn inside([left, top, w, d]: [f32; 4], r: f32, at: [f32; 3]) -> bool {
    (left + r..=left + w - r).contains(&at[0]) && (top + r..=top + d - r).contains(&at[2])
}

/// The first point of `walk`, a line from point to point, lying `r` or
/// more inside `frame`.
fn entered(walk: &[[f32; 3]], frame: [f32; 4], r: f32) -> Option<[f32; 3]> {
    let [left, top, w, d] = frame;
    let (lo, hi) = ([left + r, top + r], [left + w - r, top + d - r]);
    if let Some(&first) = walk.first().filter(|&&p| inside(frame, r, p)) {
        return Some(first);
    }
    walk.windows(2).find_map(|seg| {
        let (a, b) = (seg[0], seg[1]);
        // The share of the way from a to b where the segment is inside,
        // clipped on x then on z.
        let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
        for (k, axis) in [(0, 0), (2, 1)] {
            let delta = b[k] - a[k];
            if delta == 0.0 {
                if a[k] < lo[axis] || a[k] > hi[axis] {
                    return None;
                }
                continue;
            }
            let (u, v) = ((lo[axis] - a[k]) / delta, (hi[axis] - a[k]) / delta);
            t0 = t0.max(u.min(v));
            t1 = t1.min(u.max(v));
        }
        (t0 <= t1).then(|| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_seed::map::pins::LEFT_OUT;

    #[test]
    fn a_walk_pins_where_it_first_comes_a_radius_inside_the_frame() {
        let frame = [0.0, 0.0, 100.0, 100.0];
        // In from the right, past a corner it only clips the edge of.
        let walk = [[120.0, 5.0, 50.0], [104.0, 5.0, 50.0], [90.0, 1.0, 50.0]];
        assert_eq!(entered(&walk, frame, 2.0), Some([98.0, 3.2857141, 50.0]));
        let grazing = [[120.0, 0.0, -10.0], [99.0, 0.0, 1.0], [99.0, 0.0, -10.0]];
        assert_eq!(entered(&grazing, frame, 2.0), None);
        // A walk that starts inside pins where it starts.
        assert_eq!(
            entered(&[[50.0, 0.0, 50.0]], frame, 2.0),
            Some([50.0, 0.0, 50.0])
        );
    }

    #[test]
    fn checks_sharing_floor_share_a_room() {
        let past = |hash: u64| Past {
            name: "FakeTemple Gift".into(),
            hash,
            map: MapName::of("FakeTown_Child"),
            room: 0,
            from: [0.0; 3],
            at: [0.0; 3],
        };
        let mut all = [past(1), past(2), past(3), past(4)];
        // 1 and 3 stand on one floor, 4 joins it through 3's, 2 is apart.
        let floors = |p: &Past| match p.hash {
            1 => vec![10, 11],
            2 => vec![20],
            3 => vec![11, 12],
            _ => vec![12, 13],
        };
        numbered(&mut all, floors);
        let rooms: Vec<u32> = all.iter().map(|p| p.room).collect();
        assert_eq!(rooms, [1, 2, 1, 1]);
    }

    fn area(name: &str, map: &str, frame: Option<[f32; 4]>, dungeon: bool) -> Area {
        Area {
            name: name.into(),
            label: name.into(),
            maps: [Some(map.into()), Some(map.into())],
            pictures: [name.into(), name.into()],
            frame,
            world: None,
            plan: false,
            dungeon,
            host: None,
            door: None,
        }
    }

    #[test]
    fn only_a_check_outside_its_picture_walks() {
        let areas = [
            area(
                "FakeFountain",
                "FakeFountain",
                Some([0.0, 0.0, 100.0, 100.0]),
                false,
            ),
            area("FakeCave", "FakeCave", None, true),
            // A room plan's frame holds the room past the picture, which
            // still walks onto the picture.
            Area {
                host: Some("FakeFountain".into()),
                ..area(
                    "FakeFountain#past-1",
                    "FakeFountain",
                    Some([120.0, 0.0, 60.0, 100.0]),
                    false,
                )
            },
        ];
        let pin = |map: &str, at: [f32; 3], room: Option<&str>| Pin {
            hash: 1,
            also: Vec::new(),
            map: map.into(),
            at,
            floor: None,
            room: room.map(str::to_owned),
            stands_in: None,
        };
        let past = |p: Pin| past_the_edge(&areas, &p);
        assert!(past(pin("FakeFountain", [150.0, 0.0, 50.0], None)));
        assert!(!past(pin("FakeFountain", [50.0, 0.0, 50.0], None)));
        assert!(!past(pin(
            "FakeFountain",
            [150.0, 0.0, 50.0],
            Some("FakeFountain#b")
        )));
        assert!(!past(pin("FakeCave", [150.0, 0.0, 50.0], None)));
        assert!(!past(pin(LEFT_OUT[0].get(), [150.0, 0.0, 50.0], None)));
    }
}
