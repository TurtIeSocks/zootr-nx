//! The logic's rooms drawn on a map, for the map's Rooms layer (map rooms
//! layer spec): each part's floor outlined, where its label goes, each
//! small-key door, and the map's landmarks (landmark derive spec). A
//! dungeon's rooms keep to the floors the game's own room tags give them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::Result;
use ounce_formats::{NavMesh, Romfs};
use serde::Serialize;

use super::landmarks::{Landmark, landmarks};
use super::pins::Floors;
use super::plan::nearest;
use super::rooms::{locked_doors, split};
use crate::keys::doors;
use crate::nav::Level;
use crate::nav::bounds::{labels, rooms_on};
use crate::nav::graph::Graph;
use crate::rules::Book;
use crate::rules::rooms::{LOCK, MAIN, Room, room_part};

/// One part's floor on one floor of its map.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RoomShape {
    pub room: u32,
    /// The part's key, as a room file writes it (`a`, `t`).
    pub part: String,
    /// The floor it stands on, as pins name it (`1F`, `B1`). None off a
    /// dungeon.
    pub floor: Option<String>,
    /// Its outline: rings of `[x, z]` points, a closed ring's last point
    /// its first's neighbour.
    pub rings: Vec<Vec<[f32; 2]>>,
    /// Where its label goes: its most central face's middle.
    pub label: [f32; 3],
}

/// A small-key door, where its chain locks stand.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct KeyDoor {
    /// The door's id, as a link's `lock:` word names it.
    pub id: String,
    pub at: [f32; 3],
    pub floor: Option<String>,
    /// Each part a link through it leads into, both sides where it opens
    /// from either.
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

/// What the Rooms layer draws of a map.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RoomOutlines {
    pub shapes: Vec<RoomShape>,
    pub doors: Vec<KeyDoor>,
    pub landmarks: Vec<Landmark>,
}

/// A part's floor: its room, its key, and its floor's label.
type Group = (u32, String, Option<String>);

/// `map`'s parts as `book`'s room files cut them, each floor's outlined
/// apart where `floors` names a dungeon's floors by height.
pub fn outlines(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    book: &Book,
    floors: Option<&Floors>,
) -> Result<RoomOutlines> {
    let level = Level::of(romfs, game, map)?;
    let mut graph = level.graph();
    let rooms = rooms_on(book, map);
    let floor = |y: f32| floors.map(|f| f.at(y));
    // A place its landmarks cut keeps the ground its pause map draws, as
    // derive does.
    let place = (rooms.first()).and_then(|r| book.places.iter().find(|p| p.holds(&r.node)));
    let pictured = match place.is_some_and(|p| p.landmarks) {
        true => super::art::pictured(romfs, game, map)?,
        false => None,
    };
    let checks: std::collections::BTreeSet<u64> = (rooms.iter())
        .flat_map(|r| r.file.check.iter().map(|c| c.hash))
        .collect();
    let kept = pictured.map(|pic| graph.clip_to(&pic, &level.placed, |h| checks.contains(&h)));
    let mut parts = labels(romfs, &level, &graph, &rooms)?;
    for (part, kept) in parts.iter_mut().zip(kept.iter().flatten()) {
        if !kept {
            *part = None;
        }
    }
    // In a dungeon a face's room is the game's, and the logic's part of it
    // where the logic's spread agrees, its main part where it doesn't: the
    // spread misses rooms whose seeds stand off this navmesh.
    let tags = match floors {
        Some(_) => Some(game_rooms(romfs, map, &level, &graph)?),
        None => None,
    };
    // A room's floor as the game's map shows it: its height's, kept within
    // the floors the room's map lists, so a stair or a pit's lip stays with
    // its room rather than drawing on the floor above or below.
    let groups: Vec<Option<Group>> = (parts.iter().enumerate())
        .map(|(f, part)| {
            let (room, key) = match tags.as_ref().and_then(|t| t[f]) {
                Some(room) => match *part {
                    Some((r, key)) if r == room => (room, key),
                    _ => (room, MAIN),
                },
                None => (*part)?,
            };
            let y = graph.centers[f][1];
            let floor = floors.map(|fl| fl.shown(room as i32, y));
            Some((room, key.to_string(), floor))
        })
        .collect();
    let mut faces: BTreeMap<Group, Vec<usize>> = BTreeMap::new();
    for (f, group) in groups.iter().enumerate() {
        if let Some(g) = group {
            faces.entry(g.clone()).or_default().push(f);
        }
    }
    let shapes = (faces.into_iter())
        .map(|((room, part, floor), fs)| RoomShape {
            rings: rings(&level.mesh, &groups, &fs),
            label: central(&graph.centers, &fs),
            room,
            part,
            floor,
        })
        .collect();
    let mut locks: BTreeMap<u64, Vec<[f32; 3]>> = BTreeMap::new();
    let at: HashMap<u64, [f32; 3]> = (level.placed.iter())
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect();
    for (lock, door) in doors::doors(&level.placed) {
        locks.entry(door).or_default().extend(at.get(&lock));
    }
    let doors = (locks.into_iter())
        .map(|(id, ats)| {
            let at = mean(&ats);
            let id = id.to_string();
            KeyDoor {
                into: behind(book, &rooms, &id),
                floor: floor(at[1]),
                at,
                id,
            }
        })
        .collect();
    let mut landmarks = landmarks(romfs, game, map, book)?;
    for l in &mut landmarks {
        l.floor = floor(l.at[1]);
    }
    Ok(RoomOutlines {
        shapes,
        doors,
        landmarks,
    })
}

/// Each face's dungeon room as the game tags it, as the ledger's plan
/// does: the room of the nearest placement naming one, among those on the
/// face's side of every locked door. None where no placement names one.
fn game_rooms(romfs: &Romfs, map: &str, level: &Level, graph: &Graph) -> Result<Vec<Option<u32>>> {
    let named = crate::warp::rooms_in(romfs, map)?;
    let roots = split(graph, &locked_doors(&level.placed));
    let marks: Vec<(usize, [f32; 3], u32)> = (level.placed.iter())
        .filter_map(|p| {
            let face = graph.locate(p.pose.at)?.face;
            Some((roots[face], p.pose.at, *named.get(&p.hash?)?))
        })
        .collect();
    Ok((0..graph.centers.len())
        .map(|f| nearest(&marks, roots[f], graph.centers[f]))
        .collect())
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

/// The middle of `points`.
fn mean(points: &[[f32; 3]]) -> [f32; 3] {
    let n = points.len().max(1) as f32;
    let sum = |k: usize| points.iter().map(|p| p[k]).sum::<f32>() / n;
    [sum(0), sum(1), sum(2)]
}

/// The middle of the face of `faces` nearest their mean middle, so the
/// point stands on the part's floor even where the floor bends round.
fn central(centers: &[[f32; 3]], faces: &[usize]) -> [f32; 3] {
    let all: Vec<[f32; 3]> = faces.iter().map(|&f| centers[f]).collect();
    let m = mean(&all);
    let flat = |p: &[f32; 3]| (p[0] - m[0]).powi(2) + (p[2] - m[2]).powi(2);
    (all.into_iter())
        .min_by(|a, b| flat(a).total_cmp(&flat(b)))
        .unwrap_or(m)
}

/// The border of `faces` (all in one group of `groups`) as rings of flat
/// points: each edge with no face across, or one in another group,
/// chained from end to start. A chain that doesn't close comes out open.
fn rings(mesh: &NavMesh, groups: &[Option<Group>], faces: &[usize]) -> Vec<Vec<[f32; 2]>> {
    let mine = &groups[faces[0]];
    let mut from: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut ends = vec![];
    for &f in faces {
        for e in mesh.ring(f) {
            let inside = e.across.is_some_and(|g| groups.get(g) == Some(mine));
            if !inside {
                from.entry(e.a).or_default().push(ends.len());
                ends.push((e.a, e.b));
            }
        }
    }
    let mut used = vec![false; ends.len()];
    let flat = |v: usize| {
        let p = mesh.vertices[v];
        [round(p[0]), round(p[2])]
    };
    let mut out = vec![];
    for start in 0..ends.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (first, mut at) = ends[start];
        let mut ring = vec![flat(first)];
        while at != first {
            ring.push(flat(at));
            let next = (from.get(&at).into_iter().flatten()).find(|&&i| !used[i]);
            let Some(&i) = next else { break };
            used[i] = true;
            at = ends[i].1;
        }
        let ring = straight(ring);
        if ring.len() >= 2 {
            out.push(ring);
        }
    }
    out
}

/// `x` to 0.1 m, which is all a map picture shows.
fn round(x: f32) -> f32 {
    (x * 10.0).round() / 10.0
}

/// `ring` without its repeats and the points a straight line runs
/// through.
fn straight(mut ring: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    ring.dedup();
    if ring.len() < 3 {
        return ring;
    }
    let n = ring.len();
    let keep = |i: usize| {
        let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        cross.abs() > 1e-3
    };
    (0..n).filter(|&i| keep(i)).map(|i| ring[i]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::{Edge, Face};

    /// Two unit squares side by side, faces 0 (x 0..1) and 1 (x 1..2).
    fn two_squares() -> NavMesh {
        let vertices = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [2.0, 0.0, 1.0],
        ];
        let e = |a, b, across| Edge { a, b, across };
        let edges = vec![
            e(0, 1, None),
            e(1, 4, Some(1)),
            e(4, 3, None),
            e(3, 0, None),
            e(1, 2, None),
            e(2, 5, None),
            e(5, 4, None),
            e(4, 1, Some(0)),
        ];
        let faces = vec![
            Face {
                start_edge: 0,
                edges: 4,
            },
            Face {
                start_edge: 4,
                edges: 4,
            },
        ];
        NavMesh {
            vertices,
            faces,
            edges,
            ..Default::default()
        }
    }

    #[test]
    fn one_part_over_two_faces_is_one_ring_round_both() {
        let mesh = two_squares();
        let g = Some((1, "a".to_owned(), None));
        let rings = rings(&mesh, &[g.clone(), g], &[0, 1]);
        assert_eq!(rings.len(), 1);
        let mut ring = rings[0].clone();
        ring.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(ring, [[0.0, 0.0], [0.0, 1.0], [2.0, 0.0], [2.0, 1.0]]);
    }

    #[test]
    fn two_parts_each_ring_their_own_face_and_share_the_edge_between() {
        let mesh = two_squares();
        let groups = [
            Some((1, "a".to_owned(), None)),
            Some((1, "b".to_owned(), None)),
        ];
        let a = rings(&mesh, &groups, &[0]);
        let b = rings(&mesh, &groups, &[1]);
        assert_eq!(a, [vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]]);
        assert_eq!(b, [vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0]]]);
    }

    #[test]
    fn a_label_stands_on_the_face_nearest_the_middle() {
        let centers = [[0.0, 0.0, 0.0], [1.0, 2.0, 0.0], [5.0, 0.0, 0.0]];
        assert_eq!(central(&centers, &[0, 1, 2]), [1.0, 2.0, 0.0]);
    }

    #[test]
    fn straight_drops_points_on_a_line_and_repeats() {
        let ring = vec![
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
            [0.0, 1.0],
        ];
        assert_eq!(
            straight(ring),
            [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 1.0]]
        );
    }

    #[test]
    fn hyrule_castle_outlines_talons_ledge_and_forest_temple_its_doors() {
        use crate::known::map::{FOREST_TEMPLE, HYRULE_CASTLE};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let book = Book::load().unwrap();
        let started = std::time::Instant::now();
        let castle = outlines(&romfs, game, HYRULE_CASTLE, &book, None).unwrap();
        eprintln!(
            "castle: {} shapes in {:?}",
            castle.shapes.len(),
            started.elapsed()
        );
        // What's drawn round Talon's ledge, by where it lies: derive letters
        // its parts anew.
        let holds = |ring: &Vec<[f32; 2]>, [x, z]: [f32; 2]| {
            let edges = ring.iter().zip(ring.iter().cycle().skip(1));
            (edges.filter(|(a, b)| (a[1] > z) != (b[1] > z)))
                .filter(|(a, b)| x < a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                .count()
                % 2
                == 1
        };
        let t = (castle.shapes.iter())
            .find(|s| s.rings.iter().any(|r| holds(r, [24.0, -140.0])))
            .expect("Talon's ledge drawn");
        assert!(!t.rings.is_empty() && t.floor.is_none());
        assert!(castle.doors.is_empty());
        let floors = super::super::pins::dungeon_floors(&romfs, game).unwrap();
        let temple = outlines(
            &romfs,
            game,
            FOREST_TEMPLE,
            &book,
            floors.get(&**FOREST_TEMPLE),
        )
        .unwrap();
        assert_eq!(temple.doors.len(), 5, "its small-key doors");
        for d in &temple.doors {
            let asks = d.into.iter().any(|s| !s.keys.is_empty());
            assert!(asks, "door {} leads into no part that asks a key", d.id);
        }
        assert!(temple.shapes.iter().all(|s| s.floor.is_some()));
        assert!(temple.shapes.iter().any(|s| s.room > 1));
        // Room 15 stands on B1. By height alone its high ground drew it on
        // 1F too.
        let fifteen: Vec<_> = (temple.shapes.iter())
            .filter(|s| s.room == 15)
            .map(|s| s.floor.as_deref())
            .collect();
        assert_eq!(fifteen, [Some("B1")], "kept to its own floors");
    }
}
