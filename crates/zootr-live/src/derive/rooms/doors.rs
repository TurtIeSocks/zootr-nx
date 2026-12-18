//! Small-key doors one room holds both sides of (the Bottom of the Well's
//! two, the Fire Temple's on the geyser corridor): the room spreads on
//! through the doorway, so no link crosses the door and its lock gates
//! nothing. Once rooms are numbered, derive walls each such doorway off,
//! leaving the door's own arc the one way through, and cuts the room into
//! the cells the walls close off (the Training Ground's maze is one room
//! of nine doors). Each door arc then joins two parts, and names its lock.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::confirmed::{node, split, wall_off, walls_off_way};
use super::floor::Floor;
use super::label::{GAP, Labels, parts_where};
use super::{Parts, buildings};
use crate::nav::graph::{Cross, Graph, Via};
use crate::rules::rooms::{Key, Point};
use crate::warp::Placement;

/// The doors among `placed` whose lock parts their map: an `area`'s
/// lockable buildings', or a dungeon's small-key doors.
pub(super) fn parting(area: bool, placed: &[Placement]) -> Vec<Placement> {
    match area {
        true => buildings::doors(placed),
        false => super::key_doors(placed),
    }
}

/// `graph` with a link through each of `doors`, its map's [`parting`].
pub(super) fn linked<'a>(area: bool, graph: Graph<'a>, doors: &[Placement]) -> Graph<'a> {
    match area {
        true => buildings::linked(graph, doors),
        false => graph.with_doors(doors),
    }
}

/// Walls the doorways of `doors`, [`linked`] in `graph`, and cuts the rooms
/// they part: the walls, and the parts they cut off.
pub(super) fn part(
    area: bool,
    graph: &mut Graph,
    labels: &mut Labels,
    floor: &Floor,
    doors: &[Placement],
    shut: impl Fn(&[[f32; 3]]) -> bool,
) -> (Walls, Parts) {
    match area {
        true => buildings::wall_and_cut(graph, labels, doors, shut),
        false => wall_and_cut(graph, labels, floor, doors, shut),
    }
}

/// Walls the doorway of each of `doors` (small-key doors) whose two sides
/// `labels` puts in one room, and cuts each such room into its cells: the
/// walls, and the parts they cut off.
fn wall_and_cut(
    graph: &mut Graph,
    labels: &mut Labels,
    floor: &Floor,
    doors: &[Placement],
    shut: impl Fn(&[[f32; 3]]) -> bool,
) -> (Walls, Parts) {
    let walls = Walls::of(graph, &labels.room, doors);
    let seeds: Vec<usize> = (floor.level.placed.iter())
        .filter(|p| p.hash.is_some_and(|h| floor.rooms_of.contains_key(&h)))
        .filter_map(|p| Some(graph.locate(p.pose.at)?.face))
        .collect();
    let parts = walls.cut(graph, labels, &seeds, &shut);
    walls.wall(graph);
    (walls, parts)
}

/// How far a doorway's wall runs each way from the door's middle, in m:
/// past the doorway's sides, into the wall it stands in.
pub(super) const HALF_WIDTH: f32 = 2.0;

/// How tall a doorway's wall stands over its floor, in m.
pub(super) const TALL: f32 = 3.0;

/// A walled doorway: its door (the arc's hash), the two faces the arc
/// joins, and the wall's ends.
pub(super) struct Door {
    pub hash: u64,
    pub ends: [usize; 2],
    pub wall: [[f32; 3]; 2],
}

/// A map's walled doorways.
pub(super) struct Walls(pub Vec<Door>);

/// A part of room `r` none of `taken` is yet, taken.
pub(super) fn spare(taken: &mut BTreeSet<u32>, r: u32) -> u32 {
    let key = (1..=u16::MAX)
        .map(Key)
        .find(|&k| !taken.contains(&node(r, k)))
        .unwrap_or(Key(u16::MAX));
    let part = node(r, key);
    taken.insert(part);
    part
}

impl Walls {
    /// Each of `doors` whose arc in `graph` joins two faces `room` puts in
    /// one room, walled across the arc where the door stands.
    pub fn of(graph: &Graph, room: &[Option<u32>], doors: &[Placement]) -> Self {
        let mut arcs = HashMap::new();
        for (f, out) in graph.arcs.iter().enumerate() {
            for arc in out {
                if let Cross::Link {
                    via: Via::Door(Some(h)),
                    from,
                    to,
                } = arc.cross
                {
                    arcs.entry(h).or_insert(([f, arc.to], from, to));
                }
            }
        }
        let walled = (doors.iter()).filter_map(|p| {
            let hash = p.hash?;
            let &(ends, from, to) = arcs.get(&hash)?;
            let r = room[ends[0]];
            (r.is_some() && r == room[ends[1]]).then_some(())?;
            let [x, y, z] = p.pose.at;
            let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
            let len = dx.hypot(dz).max(f32::EPSILON);
            let (sx, sz) = (-dz / len * HALF_WIDTH, dx / len * HALF_WIDTH);
            let wall = [[x - sx, y, z - sz], [x + sx, y, z + sz]];
            Some(Door { hash, ends, wall })
        });
        Walls(walled.collect())
    }

    /// Whether `way` passes through a walled doorway other than door
    /// `by`'s own: a door's arc is its way through.
    pub fn cuts(&self, way: &[[f32; 3]], by: Option<u64>) -> bool {
        (self.0.iter())
            .filter(|d| Some(d.hash) != by)
            .any(|d| walls_off_way(way, d.wall[0], d.wall[1], TALL))
    }

    /// `graph` without the walks through a walled doorway, as a confirmed
    /// wall cuts them.
    pub fn wall(&self, graph: &mut Graph) {
        if !self.0.is_empty() {
            wall_off(graph, |way| self.cuts(way, None));
        }
    }

    /// Cuts each walled door's room where its walls part the floor, in
    /// `graph` before they stand: each cell the walls close off that holds
    /// a door's side becomes a part of its own, but the one holding the
    /// most of `seeds` (the faces under the placements that number rooms),
    /// then the largest, which keeps the room. Each new part's node, with
    /// a spot on it and why. A floor the walls don't part (it runs round a
    /// door) stays whole, and so does a sliver a wall's end cuts off,
    /// holding no door's side. A room already in pieces is cut only within
    /// each: the Fire Temple's lava room takes its floor from the lock in
    /// its doorway, apart from the corridor that holds its other seeds.
    /// Nothing joins across a way `shut` says a hand wall stands on, as
    /// in the rooms' labels: the Well's inner rooms are walled by hand.
    pub fn cut(
        &self,
        graph: &Graph,
        labels: &mut Labels,
        seeds: &[usize],
        shut: &dyn Fn(&[[f32; 3]]) -> bool,
    ) -> Parts {
        let mut parts = BTreeMap::new();
        if self.0.is_empty() {
            return parts;
        }
        let room = labels.room.clone();
        let same = |x: usize, y: usize| room[x].is_some() && room[x] == room[y];
        let whole = parts_where(&self.near(graph, false, shut), same);
        let side = parts_where(&self.near(graph, true, shut), same);
        // Each walled room's floors, by the cells the walls leave.
        let walled: BTreeSet<u32> = self.0.iter().filter_map(|d| room[d.ends[0]]).collect();
        let mut floors: BTreeMap<usize, BTreeMap<usize, Vec<usize>>> = BTreeMap::new();
        for f in 0..room.len() {
            if room[f].is_some_and(|r| walled.contains(&r)) {
                (floors.entry(whole[f]).or_default())
                    .entry(side[f])
                    .or_default()
                    .push(f);
            }
        }
        let mut taken: BTreeSet<u32> = room.iter().flatten().copied().collect();
        for cells in floors.values().filter(|c| c.len() > 1) {
            let weigh = |faces: &[usize]| {
                let held = faces.iter().filter(|f| seeds.contains(f)).count();
                (held, faces.len())
            };
            let keep = (cells.iter())
                .max_by_key(|(_, faces)| weigh(faces))
                .map(|(&s, _)| s);
            for (&cell, faces) in cells.iter().filter(|(s, _)| Some(**s) != keep) {
                let ends: Vec<(u64, usize)> = (self.0.iter())
                    .flat_map(|d| d.ends.map(|e| (d.hash, e)))
                    .filter(|&(_, e)| side[e] == cell)
                    .collect();
                let Some(&(_, spot)) = ends.first() else {
                    continue;
                };
                let r = split(room[spot].expect("a walled room")).0;
                let past = spare(&mut taken, r);
                for &f in faces {
                    labels.room[f] = Some(past);
                }
                let by: Vec<String> = ends.iter().map(|(h, _)| h.to_string()).collect();
                let why = format!("derived: behind small-key door {}", by.join(", "));
                parts.insert(past, (Point(graph.centers[spot]), why, None));
            }
        }
        parts
    }

    /// Which faces of `graph` join which, by any way (a walk, a step, a
    /// hop or a door's arc) but one a hand wall stands on (`shut`), and
    /// with `walled` none through a walled doorway: its door's own arc
    /// neither.
    fn near(
        &self,
        graph: &Graph,
        walled: bool,
        shut: &dyn Fn(&[[f32; 3]]) -> bool,
    ) -> Vec<Vec<usize>> {
        let mut near: Vec<Vec<usize>> = vec![vec![]; graph.centers.len()];
        for (a, b) in self.ways(graph, walled, shut) {
            near[a].push(b);
            near[b].push(a);
        }
        near
    }

    /// Each way of `graph` [`Walls::near`] joins faces by, from one face to
    /// the other.
    pub fn ways(
        &self,
        graph: &Graph,
        walled: bool,
        shut: &dyn Fn(&[[f32; 3]]) -> bool,
    ) -> Vec<(usize, usize)> {
        let mut ways = vec![];
        let mut join = |a: usize, b: usize, way: &[[f32; 3]]| {
            if !shut(way) && !(walled && self.cuts(way, None)) {
                ways.push((a, b));
            }
        };
        for (f, out) in graph.arcs.iter().enumerate() {
            for arc in out {
                let (a, b) = match arc.cross {
                    Cross::Link { from, to, .. } => (from, to),
                    Cross::Edge(_) => (graph.centers[f], graph.centers[f]),
                };
                join(f, arc.to, &[graph.centers[f], a, b, graph.centers[arc.to]]);
            }
        }
        for hop in graph.gaps(GAP) {
            join(hop.from, hop.to, &[hop.leave, hop.land]);
        }
        ways
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use ounce_formats::NavMesh;

    use super::*;
    use crate::known::actor;
    use crate::nav::fixture::{mesh, quad, turned};
    use crate::nav::graph;

    /// A corridor 12 m long along x, its floor running on through a
    /// small-key door that faces along it, its lock just past x = 6 as a
    /// lock stands off its door: three faces on the hall's side, two on
    /// the cell's.
    fn corridor() -> (NavMesh, Placement) {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(4.0, 0.0, 6.0, 2.0, 0.0),
            quad(6.0, 0.0, 8.0, 2.0, 0.0),
            quad(8.0, 0.0, 12.0, 2.0, 0.0),
        ]);
        let turn = [0.0, -FRAC_PI_2, 0.0];
        let lock = turned(
            actor::OBJ_DOOR_CHAIN_LOCK_A_01,
            Some(7),
            [6.1, 0.0, 1.0],
            turn,
        );
        (m, lock)
    }

    /// Whether an arc of `g` joins a face short of x = 6 to one past it,
    /// through the door (`door`) or not.
    fn crossed(g: &Graph, door: bool) -> bool {
        (0..g.arcs.len()).any(|f| {
            g.arcs[f].iter().any(|a| {
                let by_door = matches!(
                    a.cross,
                    Cross::Link {
                        via: Via::Door(_),
                        ..
                    }
                );
                by_door == door && (g.centers[f][0] < 6.0) != (g.centers[a.to][0] < 6.0)
            })
        })
    }

    /// A door both sides of which one room holds is walled: only its own
    /// arc crosses, and the side with fewer of the room's placements
    /// becomes a part of its own, past the door.
    #[test]
    fn a_one_room_door_cuts_its_room_in_two() {
        needs_names!();
        let (m, lock) = corridor();
        let doors = std::slice::from_ref(&lock);
        let mut g = Graph::build(&m, &[], graph::step_up(true)).with_doors(doors);
        let mut labels = Labels {
            room: vec![Some(3); 5],
            part: (0..5).collect(),
            walk: vec![0; 5],
            near: vec![],
        };
        let walls = Walls::of(&g, &labels.room, doors);
        // Two of the room's placements stand on the hall's side, one on
        // the cell's: the cell is the part past the door.
        let parts = walls.cut(&g, &mut labels, &[0, 1, 4], &|_| false);
        assert!(crossed(&g, false) && crossed(&g, true));
        walls.wall(&mut g);
        assert!(!crossed(&g, false), "a walk through the doorway stays");
        assert!(crossed(&g, true), "the door's arc goes");
        let past = node(3, Key(1));
        let want: Vec<_> = (0..5)
            .map(|f| Some(if g.centers[f][0] > 6.0 { past } else { 3 }))
            .collect();
        assert_eq!(labels.room, want);
        assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [past]);
        assert!(parts[&past].1.contains("door 7"));
        let through = [[5.0, 0.0, 1.0], [7.0, 0.0, 1.0]];
        assert!(walls.cuts(&through, None));
        assert!(!walls.cuts(&through, Some(7)), "the door's own arc");
    }

    /// A corridor 18 m long through two small-key doors, at x = 6 and
    /// x = 12: a hall, then two cells.
    fn two_doors() -> (NavMesh, [Placement; 2]) {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(4.0, 0.0, 6.0, 2.0, 0.0),
            quad(6.0, 0.0, 8.0, 2.0, 0.0),
            quad(8.0, 0.0, 10.0, 2.0, 0.0),
            quad(10.0, 0.0, 12.0, 2.0, 0.0),
            quad(12.0, 0.0, 14.0, 2.0, 0.0),
            quad(14.0, 0.0, 18.0, 2.0, 0.0),
        ]);
        let turn = [0.0, -FRAC_PI_2, 0.0];
        let lock = |hash, x| {
            turned(
                actor::OBJ_DOOR_CHAIN_LOCK_A_01,
                Some(hash),
                [x, 0.0, 1.0],
                turn,
            )
        };
        (m, [lock(7, 6.1), lock(8, 12.1)])
    }

    /// Doors in a row cut every cell between them off, not only one: a
    /// cell left in the room would join the hall past the door before it.
    #[test]
    fn doors_in_a_row_cut_each_cell() {
        needs_names!();
        let (m, locks) = two_doors();
        let g = Graph::build(&m, &[], graph::step_up(true)).with_doors(&locks);
        let n = g.centers.len();
        let mut labels = Labels {
            room: vec![Some(3); n],
            part: (0..n).collect(),
            walk: vec![0; n],
            near: vec![],
        };
        let walls = Walls::of(&g, &labels.room, &locks);
        assert_eq!(walls.0.len(), 2);
        let parts = walls.cut(&g, &mut labels, &[0, 1], &|_| false);
        let cell = |x: f32| match x {
            x if x < 6.0 => 3,
            x if x < 12.0 => node(3, Key(1)),
            _ => node(3, Key(2)),
        };
        let want: Vec<_> = (0..n).map(|f| Some(cell(g.centers[f][0]))).collect();
        assert_eq!(labels.room, want);
        let why = |k| parts[&node(3, Key(k))].1.clone();
        assert!(why(1).contains('7') && why(1).contains('8'), "{}", why(1));
        assert!(!why(2).contains('7'), "{}", why(2));
    }

    /// A room in two pieces is cut only within the one its door parts:
    /// the piece holding the room's seeds keeps its number, and the hall
    /// keeps it too, as the heavier side of its own floor.
    #[test]
    fn a_room_in_pieces_is_cut_only_where_its_door_stands() {
        needs_names!();
        let (_, lock) = corridor();
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(4.0, 0.0, 6.0, 2.0, 0.0),
            quad(6.0, 0.0, 8.0, 2.0, 0.0),
            quad(8.0, 0.0, 12.0, 2.0, 0.0),
            quad(40.0, 0.0, 42.0, 2.0, 0.0),
            quad(42.0, 0.0, 44.0, 2.0, 0.0),
        ]);
        let doors = std::slice::from_ref(&lock);
        let g = Graph::build(&m, &[], graph::step_up(true)).with_doors(doors);
        let n = g.centers.len();
        let mut labels = Labels {
            room: vec![Some(3); n],
            part: (0..n).collect(),
            walk: vec![0; n],
            near: vec![],
        };
        let far: Vec<usize> = (0..n).filter(|&f| g.centers[f][0] > 30.0).collect();
        let walls = Walls::of(&g, &labels.room, doors);
        walls.cut(&g, &mut labels, &[0, far[0], far[1]], &|_| false);
        let cell = |x: f32| match x {
            x if (6.0..30.0).contains(&x) => node(3, Key(1)),
            _ => 3,
        };
        let want: Vec<_> = (0..n).map(|f| Some(cell(g.centers[f][0]))).collect();
        assert_eq!(labels.room, want);
    }

    /// A hand wall parts the floor for the cut as it does for the rooms:
    /// a cell whose floor runs on round its door by a hop under a hand
    /// wall is cut off behind the door all the same.
    #[test]
    fn a_hand_wall_parts_the_floor_for_the_cut() {
        needs_names!();
        let (_, lock) = corridor();
        // The corridor through the door, then a ring round it, 4 m off:
        // up the west end, along the top, down the east end.
        let row = |z: f32| {
            (0..6).map(move |i| quad(2.0 * i as f32, z, 2.0 * i as f32 + 2.0, z + 2.0, 0.0))
        };
        let mut quads: Vec<_> = row(0.0).collect();
        quads.extend([
            quad(0.0, 2.0, 2.0, 6.0, 0.0),
            quad(10.0, 2.0, 12.0, 6.0, 0.0),
        ]);
        quads.extend(row(6.0));
        let m = mesh(&quads);
        let doors = std::slice::from_ref(&lock);
        let g = Graph::build(&m, &[], graph::step_up(true)).with_doors(doors);
        let n = g.centers.len();
        let mut labels = Labels {
            room: vec![Some(3); n],
            part: (0..n).collect(),
            walk: vec![0; n],
            near: vec![],
        };
        // A hand wall across the ring's top at x = 6.
        let wall = |way: &[[f32; 3]]| {
            (way.windows(2))
                .any(|w| (w[0][0] < 6.0) != (w[1][0] < 6.0) && w[0][2] > 5.0 && w[1][2] > 5.0)
        };
        let walls = Walls::of(&g, &labels.room, doors);
        let parts = walls.cut(&g, &mut labels, &[0, 1], &wall);
        let past = node(3, Key(1));
        let want: Vec<_> = (0..n)
            .map(|f| Some(if g.centers[f][0] > 6.0 { past } else { 3 }))
            .collect();
        assert_eq!(labels.room, want);
        assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [past]);
    }

    /// A door between two rooms is no business of the walls.
    #[test]
    fn a_door_between_two_rooms_is_left_alone() {
        needs_names!();
        let (m, lock) = corridor();
        let doors = std::slice::from_ref(&lock);
        let g = Graph::build(&m, &[], graph::step_up(true)).with_doors(doors);
        let room: Vec<Option<u32>> = (0..5)
            .map(|f| Some(if g.centers[f][0] < 6.0 { 3 } else { 4 }))
            .collect();
        assert!(Walls::of(&g, &room, doors).0.is_empty());
    }
}
