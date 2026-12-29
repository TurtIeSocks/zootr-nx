//! The logic's rooms drawn on a map, for the map's Rooms layer (map rooms
//! layer spec): each part's floor outlined, where its label goes, each
//! door ([`super::doors`]) and switch ([`super::switches`]), and the map's
//! landmarks (landmark derive spec). A dungeon's rooms keep to the floors
//! the game's own room tags give them.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use ounce_formats::NavMesh;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::doors::{RoomDoor, doors};
use super::landmarks::{Landmark, landmarks};
use super::plan::nearest;
use super::room_links::WIDEN;
use super::rooms::{locked_doors, split};
use super::switches::{EntrySpot, places};
use crate::nav::Level;
use crate::nav::bounds::{labels, rooms_on};
use crate::nav::graph::Graph;
use zootr_game::known::MapName;
use zootr_game::placed::Map;
use zootr_game::world::placed_exits;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::{MAIN, spot};
use zootr_seed::map::pins::Floors;
use zootr_seed::map::rooms::Lookup;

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
    /// Outlined by hand: a zone, and not a piece derive cut.
    pub drawn: bool,
}

/// What the Rooms layer draws of a map.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RoomOutlines {
    pub shapes: Vec<RoomShape>,
    pub doors: Vec<RoomDoor>,
    pub switches: Vec<EntrySpot>,
    /// The way out of the map each exit leaves by: a wide one several times,
    /// once a trigger.
    pub exits: Vec<EntrySpot>,
    pub landmarks: Vec<Landmark>,
}

/// A part's floor: its room, its key, and its floor's label.
type Group = (u32, String, Option<String>);

/// `map`'s parts as `book`'s room files cut them, each floor's outlined
/// apart where `floors` names a dungeon's floors by height.
pub fn outlines(
    romfs: &Romfs,
    map: &MapName,
    book: &Book,
    floors: Option<&Floors>,
) -> Result<RoomOutlines> {
    let opened = Map::open(romfs, map)?;
    let level = Level::read(romfs, &opened)?;
    let graph = level.graph();
    let rooms = rooms_on(book, map);
    let floor = |y: f32| floors.map(|f| f.at(y));
    let parts = labels(romfs, &level, &graph, &rooms)?;
    // In a dungeon a face's room is the game's, and the logic's part of it
    // where the logic's spread agrees, its main part where it doesn't: the
    // spread misses rooms whose seeds stand off this navmesh.
    let named = opened.rooms();
    let tags = floors.map(|_| game_rooms(&named, &level, &graph));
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
    let mut shapes: Vec<RoomShape> = (faces.into_iter())
        .map(|((room, part, floor), fs)| RoomShape {
            rings: rings(&level.mesh, &groups, &fs),
            label: central(&graph.centers, &fs),
            room,
            part,
            floor,
            drawn: false,
        })
        .collect();
    // A zone outlined by hand draws its outline in place of its flood.
    for room in &rooms {
        for p in room.file.part.iter().filter(|p| !p.outline.is_empty()) {
            let (n, key) = (room.file.room, p.key.to_string());
            shapes.retain(|s| (s.room, &s.part) != (n, &key));
            shapes.push(RoomShape {
                room: n,
                part: key,
                floor: floors.and(p.floor.clone()),
                rings: p.outline.clone(),
                label: p.at.0,
                drawn: true,
            });
        }
    }
    let doors = match floors {
        Some(floors) => {
            let drawn = Lookup::of(romfs, map)?;
            let tagged = |p| tags.as_ref()?[graph.locate(p)?.face];
            let room = |p| {
                (drawn.as_ref())
                    .and_then(|d| d.near(p, WIDEN))
                    .or_else(|| tagged(p))
            };
            doors(&level.placed, book, &rooms, floors, room, &named)
        }
        None => vec![],
    };
    let stands = |(hash, at): (u32, [f32; 3])| EntrySpot {
        hash,
        at,
        floor: floor(at[1]),
    };
    let mut switches: Vec<EntrySpot> = (places(romfs, &opened, &rooms)?.into_iter())
        .map(stands)
        .collect();
    switches.sort_by_key(|s| s.hash);
    let exits = (placed_exits(romfs)?.into_iter())
        .filter(|(e, _)| e.from == *map)
        .map(|(e, at)| stands((spot(&e.to, &e.to_start), at)))
        .collect();
    let mut landmarks = landmarks(romfs, map, book)?;
    for l in &mut landmarks {
        l.floor = floor(l.at[1]);
    }
    Ok(RoomOutlines {
        shapes,
        doors,
        switches,
        exits,
        landmarks,
    })
}

/// Each face's dungeon room as the game tags it, as the ledger's plan
/// does: the room of the nearest placement naming one (`named`), among
/// those on the face's side of every locked door. None where no placement
/// names one.
pub(super) fn game_rooms(
    named: &HashMap<u64, u32>,
    level: &Level,
    graph: &Graph,
) -> Vec<Option<u32>> {
    let roots = split(graph, &locked_doors(&level.placed));
    let marks: Vec<(usize, [f32; 3], u32)> = (level.placed.iter())
        .filter_map(|p| {
            let face = graph.locate(p.pose.at)?.face;
            Some((roots[face], p.pose.at, *named.get(&p.hash?)?))
        })
        .collect();
    (0..graph.centers.len())
        .map(|f| nearest(&marks, roots[f], graph.centers[f]))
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
pub(crate) fn central(centers: &[[f32; 3]], faces: &[usize]) -> [f32; 3] {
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
pub(crate) fn rings<G: PartialEq>(
    mesh: &NavMesh,
    groups: &[Option<G>],
    faces: &[usize],
) -> Vec<Vec<[f32; 2]>> {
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
    use std::collections::BTreeSet;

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
        let g = Some("a");
        let rings = rings(&mesh, &[g, g], &[0, 1]);
        assert_eq!(rings.len(), 1);
        let mut ring = rings[0].clone();
        ring.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(ring, [[0.0, 0.0], [0.0, 1.0], [2.0, 0.0], [2.0, 1.0]]);
    }

    #[test]
    fn two_parts_each_ring_their_own_face_and_share_the_edge_between() {
        let mesh = two_squares();
        let groups = [Some("a"), Some("b")];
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
    fn hyrule_castle_outlines_its_drawn_zones_and_forest_temple_its_doors() {
        use zootr_game::known::map::{FOREST_TEMPLE, HYRULE_CASTLE};
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let started = std::time::Instant::now();
        let castle = outlines(&romfs, HYRULE_CASTLE, &book, None).unwrap();
        eprintln!(
            "castle: {} shapes in {:?}",
            castle.shapes.len(),
            started.elapsed()
        );
        // Each zone of the castle's drawing, off any floor: the open ground
        // and every part its file names, so a zone added there is asked
        // for here too.
        let parts: BTreeSet<String> = castle.shapes.iter().map(|s| s.part.clone()).collect();
        let drawn: BTreeSet<String> = (rooms_on(&book, HYRULE_CASTLE).iter())
            .flat_map(|r| r.file.part.iter().map(|p| p.key))
            .chain([MAIN])
            .map(|key| key.to_string())
            .collect();
        assert!(drawn.len() > 1, "the castle has zones of its own");
        assert_eq!(parts, drawn);
        let outlined = |s: &RoomShape| !s.rings.is_empty() && s.floor.is_none();
        assert!(castle.shapes.iter().all(outlined));
        assert!(castle.doors.is_empty());
        let named: Vec<u32> = (rooms_on(&book, HYRULE_CASTLE).iter())
            .flat_map(|r| r.file.exit.iter().map(|e| e.hash))
            .collect();
        assert!(!named.is_empty());
        for hash in named {
            let stands = castle.exits.iter().any(|e| e.hash == hash);
            assert!(stands, "exit {hash:#x} has no trigger");
        }
        let floors = zootr_seed::map::pins::dungeon_floors(&romfs).unwrap();
        let temple = outlines(
            &romfs,
            FOREST_TEMPLE,
            &book,
            floors.get(FOREST_TEMPLE.get()),
        )
        .unwrap();
        let locked: Vec<_> = temple.doors.iter().filter(|d| d.lock.is_some()).collect();
        assert_eq!(locked.len(), 5, "its small-key doors");
        for d in locked {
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

    /// Dodongo's Cavern's west door as the map draws it: the hall on one
    /// side and the staircase room on the other, or the zone drawn at the
    /// door. The switch that opens it stands on its ledge.
    #[test]
    fn a_door_has_a_room_or_its_zone_on_each_side() {
        use zootr_game::known::map::DODONGO_CAVERN;
        use zootr_logic::rules::rooms::Key;
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut book = Book::load().unwrap();
        let floors = zootr_seed::map::pins::dungeon_floors(&romfs).unwrap();
        let floors = floors.get(DODONGO_CAVERN.get());
        let drawn = |book: &Book| outlines(&romfs, DODONGO_CAVERN, book, floors).unwrap();
        let ends = |doors: &[RoomDoor]| -> BTreeSet<String> {
            let west = |d: &&RoomDoor| (d.at[0] + 24.6).abs() < 1.0 && (d.at[2] + 23.0).abs() < 1.0;
            let door = doors.iter().find(west).expect("the west door");
            assert!(door.lock.is_none() && !door.boss);
            let sides = door.sides.clone().expect("two sides");
            sides.map(|s| format!("{}{}", s.room, s.part)).into()
        };

        let before = drawn(&book);
        assert_eq!(ends(&before.doors), ["10a", "1a"].map(String::from).into());
        let step = before.switches.iter().find(|s| s.hash == 0xcf5e43e4);
        assert!(step.unwrap().at[0] > 20.0, "across the hall");

        // A zone round the hall's side of the door takes that side.
        let hall = (book.rooms.iter_mut())
            .find(|r| r.node == DODONGO_CAVERN.get() && r.file.room == 1)
            .unwrap();
        let zone = Key(25);
        let mut part = hall.file.part[0].clone();
        part.key = zone;
        part.floor = before
            .doors
            .iter()
            .find(|d| d.at[0] < -24.0 && d.at[0] > -25.0)
            .map(|d| d.floor.clone());
        part.outline = vec![vec![
            [-27.0, -26.0],
            [-20.0, -26.0],
            [-20.0, -20.0],
            [-27.0, -20.0],
        ]];
        hall.file.part.push(part);
        let after = drawn(&book);
        assert_eq!(
            ends(&after.doors),
            [format!("1{zone}"), "10a".into()].into()
        );
    }
}
