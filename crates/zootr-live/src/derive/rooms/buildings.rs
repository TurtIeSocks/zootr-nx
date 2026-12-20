//! An overworld area's buildings a key can lock (`door_keys`). A building
//! stands in its area's own map, so its inside is floor of the same room
//! as the street: derive walls its doorway off as it does a dungeon's
//! small-key door, and everything past the door becomes a part of its own.
//! The door's own link is then the one way between them, and asks the key
//! from outside.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::confirmed::split;
use super::doors::{Door, HALF_WIDTH, TALL, Walls, spare};
use super::label::Labels;
use super::reach::REACH_MAX;
use super::{HOLDER_NEAR, Parts};
use crate::door_keys::{doors as lockable, front_door};
use crate::known::actor;
use crate::nav::disjoint::DisjointSet;
use crate::nav::graph::{Cross, Graph, Via, dist};
use crate::nav::shape::{self, Solid};
use crate::rules::rooms::{self, Point};
use crate::warp::{self, Placement, Pose, Side};

/// How far along its own X a building's door has its middle from its
/// hinge, in m: every one is 1.45 m wide, its handle the negative way.
const MIDDLE: f32 = -0.72;

/// How far either side of a doorway its link's ends are looked for, in m:
/// clear of the threshold.
const OFF: f32 = 0.7;

/// How far off the wall it hangs on a gold skulltula is looked at, in m.
const OFF_WALL: f32 = 0.4;

/// Each lockable building's door among `placed`, posed as a doorway: its
/// middle, facing the way its model does. The game places these doors by
/// their hinge. Impa's front doorway stands open in the game's own map, and
/// has the door a seed hangs there.
pub(crate) fn doors(placed: &[Placement]) -> Vec<Placement> {
    (placed.iter().chain(&front_door(placed)))
        .filter(|p| p.hash.is_some_and(|h| lockable::need(h).is_some()))
        .map(|p| {
            let turn = shape::rotation(p.pose.rotate);
            let [x, y, z] = p.pose.at;
            let mut door = p.clone();
            door.pose.at = [x + turn[0][0] * MIDDLE, y, z + turn[2][0] * MIDDLE];
            // `warp` reads a turn about Y the other way round.
            door.pose.rotate = [0.0, (-turn[0][2]).atan2(turn[2][2]), 0.0];
            door
        })
        .collect()
}

/// How far round a building's door its floor is cut fine, in m: over the
/// building and the street along its walls.
const AROUND: f32 = 14.0;

/// The floor round `door`, cut fine. A collision floor's faces run on
/// under the walls stood on them, so a wide one would stand both in the
/// building and in the street.
pub(super) fn round(door: &Placement) -> Solid {
    let ([x, y, z], h) = (door.pose.at, AROUND);
    Solid {
        name: door.name.clone(),
        hash: door.hash,
        ring: vec![
            [x - h, z - h],
            [x + h, z - h],
            [x + h, z + h],
            [x - h, z + h],
        ],
        low: y - TALL,
        high: y + TALL,
    }
}

/// `graph` with a link through each of `doors`.
pub(super) fn linked<'a>(graph: Graph<'a>, doors: &[Placement]) -> Graph<'a> {
    graph.with_doorways(doors, OFF)
}

/// Walls the doorway of each of `doors` and cuts each building off from the
/// street: the walls, each with its ends outside and inside, and the parts
/// cut off.
///
/// A building is the floor Link walks to and back from one side of its door
/// through no walled doorway, where that floor isn't the other side's too.
/// Of the two, the inside is the smaller. A fall joins nothing: a building's
/// floor and the street can both drop to the ground under the map. A door
/// beside another way in parts nothing, and is walled no more.
pub(super) fn wall_and_cut(
    graph: &mut Graph,
    labels: &mut Labels,
    doors: &[Placement],
    shut: impl Fn(&[[f32; 3]]) -> bool,
) -> (Walls, Parts) {
    let (walls, floor) = parting(graph, doors, &shut);
    let parts = cut(&walls, graph, labels, &floor);
    walls.wall(graph);
    (walls, parts)
}

/// The clean slate's cut at each of `doors`, posed by [`doors`]: `graph`
/// with a link through each, each doorway walled where that parts the
/// floor, as [`wall_and_cut`] walls it, and every other way between a
/// building's inside and anything else refused ([`Insides`]). Its faces
/// from `navmesh` on are collision floor and water, and the map's ways in
/// lie at `ins`.
pub(crate) fn walled<'a>(
    graph: Graph<'a>,
    doors: &[Placement],
    navmesh: usize,
    ins: &[[f32; 3]],
) -> Graph<'a> {
    if doors.is_empty() {
        return graph;
    }
    let mut graph = linked(graph, doors);
    let insides = Insides::of(&graph, doors, navmesh, ins);
    insides.walls.wall(&mut graph);
    for f in 0..graph.arcs.len() {
        let start = graph.centers[f];
        let centers = &graph.centers;
        graph.arcs[f].retain(|arc| match arc.cross {
            // A hinge placed with a building's door is a door to the nav
            // graph too: through a walled doorway only the door's own
            // link goes.
            Cross::Link {
                via: Via::Door(h),
                from,
                to,
            } => {
                let way = [start, from, to, centers[arc.to]];
                !insides.walls.cuts(&way, h) && !insides.refuses(f, arc.to, h)
            }
            _ => !insides.refuses(f, arc.to, None),
        });
    }
    graph
}

/// The clean slate's buildings, as [`Closed::off`] keeps them: each
/// lockable building's inside is entered by its door's own link alone,
/// never by a move the engine finds. A hand link still joins it.
///
/// What is inside is read from the navmesh's own floors, its faces joined
/// by their shared edges through no walled doorway, as today's derive
/// reads it, never from the clean slate's moves. Floor the navmesh
/// doesn't cover, collision floor and water, comes in stretches the nav
/// graph joins both ways, labelled in turn:
///
/// 1. a navmesh floor holding the outer side of a walled door, or one of
///    the map's ways in, is outside; one holding a door's inner side is
///    that building's inside;
/// 2. a stretch joining navmesh floors of one label only takes it, and so
///    does every unlabelled navmesh floor it joins, until nothing changes;
/// 3. an unlabelled navmesh floor a stretch joins to a building's inside
///    is that building's: unsure is closed;
/// 4. a stretch still joining an inside and anything else is labelled
///    face by face, by the nearest navmesh face it joins, a tie inside;
/// 5. anything else is outside.
pub(crate) struct Insides {
    walls: Walls,
    /// Each face's building, by its region: none outside.
    of: Vec<Option<String>>,
}

impl Insides {
    /// The buildings of `graph` at `doors`, its faces from `navmesh` on
    /// collision floor and water, and the map's ways in at `ins`.
    pub fn of(graph: &Graph, doors: &[Placement], navmesh: usize, ins: &[[f32; 3]]) -> Self {
        let mut walls = walls(graph, doors);
        if walls.0.is_empty() {
            return Self { walls, of: vec![] };
        }
        let n = graph.centers.len();
        let on = |f: usize| f < navmesh;
        // Every join of the nav graph's own links, through no walled
        // doorway: the door's link neither.
        let mut ways: HashSet<(usize, usize)> = HashSet::new();
        for (f, out) in graph.arcs.iter().enumerate() {
            for arc in out {
                let (a, b) = match arc.cross {
                    Cross::Link { from, to, .. } => (from, to),
                    Cross::Edge(_) => (graph.centers[f], graph.centers[f]),
                };
                if !walls.cuts(&[graph.centers[f], a, b, graph.centers[arc.to]], None) {
                    ways.insert((f, arc.to));
                }
            }
        }
        let edges: HashSet<(usize, usize)> = (graph.arcs.iter().enumerate())
            .flat_map(|(f, out)| {
                (out.iter())
                    .filter(|a| matches!(a.cross, Cross::Edge(_)))
                    .map(move |a| (f, a.to))
            })
            .filter(|w| ways.contains(w))
            .collect();
        let mut sets = DisjointSet::new(n);
        for &(a, b) in &edges {
            if on(a) && on(b) && edges.contains(&(b, a)) {
                sets.union(a, b);
            }
        }
        for &(a, b) in &ways {
            if !on(a) && !on(b) && ways.contains(&(b, a)) {
                sets.union(a, b);
            }
        }
        let set = sets.roots();
        // The navmesh's floors either side of each door: the outside the
        // larger, as derive reads it.
        let mut size: HashMap<usize, usize> = HashMap::new();
        for f in (0..n).filter(|&f| on(f)) {
            *size.entry(set[f]).or_default() += 1;
        }
        walls.0.retain_mut(|door| {
            let [a, b] = door.ends.map(|f| set[f]);
            let size = |s| size.get(&s).copied().unwrap_or(0);
            if size(a) < size(b) {
                door.ends.reverse();
            }
            a != b
        });
        // 1. Outside where a door's outer side or a way in lies; inside
        // where a door's inner side does.
        let mut label: HashMap<usize, Option<String>> = HashMap::new();
        for d in &walls.0 {
            label.insert(set[d.ends[1]], lockable::inside(d.hash));
        }
        let outer = (walls.0.iter().map(|d| d.ends[0]))
            .chain(ins.iter().filter_map(|&at| Some(graph.locate(at)?.face)));
        for f in outer.filter(|&f| on(f)) {
            label.insert(set[f], None);
        }
        // Each stretch, by the navmesh faces it joins.
        let mut joins: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for &(a, b) in &ways {
            for (x, y) in [(a, b), (b, a)] {
                if !on(x) && on(y) {
                    joins.entry(set[x]).or_default().insert(y);
                }
            }
        }
        let floors_of = |s: &usize| -> BTreeSet<usize> { joins[s].iter().map(|&f| set[f]).collect() };
        let labels_of = |label: &HashMap<usize, Option<String>>, s: &usize| {
            let floors = floors_of(s);
            let labels: BTreeSet<Option<String>> =
                floors.iter().filter_map(|f| label.get(f).cloned()).collect();
            (floors, labels)
        };
        loop {
            // 2. A stretch of one label gives it to the floors it joins.
            loop {
                let mut changed = false;
                for s in joins.keys() {
                    let (floors, labels) = labels_of(&label, s);
                    let Some(take) = (labels.len() == 1).then(|| labels.first().cloned()).flatten()
                    else {
                        continue;
                    };
                    for f in floors {
                        if !label.contains_key(&f) {
                            label.insert(f, take.clone());
                            changed = true;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
            // 3. One joining a building's inside gives it to the floors
            // no one labelled: unsure is closed.
            let mut changed = false;
            for s in joins.keys() {
                let (floors, labels) = labels_of(&label, s);
                let Some(inside) = labels.into_iter().flatten().next() else {
                    continue;
                };
                for f in floors {
                    if !label.contains_key(&f) {
                        label.insert(f, Some(inside.clone()));
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let of = (0..n)
            .map(|f| match on(f) {
                true => label.get(&set[f]).cloned().flatten(),
                false => {
                    let Some(near) = joins.get(&set[f]) else {
                        return None;
                    };
                    let labels: BTreeSet<Option<String>> = (near.iter())
                        .map(|&g| label.get(&set[g]).cloned().flatten())
                        .collect();
                    if labels.len() < 2 {
                        return labels.into_iter().next().flatten();
                    }
                    // 4. Face by face, by the nearest navmesh face it
                    // joins, a tie inside.
                    let c = graph.centers[f];
                    let far = |g: usize| dist(c, graph.centers[g]);
                    let best = near.iter().map(|&g| far(g)).fold(f32::MAX, f32::min);
                    (near.iter())
                        .filter(|&&g| far(g) == best)
                        .filter_map(|&g| label.get(&set[g]).cloned().flatten())
                        .next()
                }
            })
            .collect();
        Self { walls, of }
    }

    /// The face outside each walled door, by the door: its link from there
    /// goes in.
    pub fn outside(&self) -> HashMap<u64, usize> {
        self.walls.0.iter().map(|d| (d.hash, d.ends[0])).collect()
    }

    /// Whether a way from face `a` to face `b`, through door `by` if by
    /// one, goes between a building's inside and anything else other than
    /// by a walled door of it.
    pub fn refuses(&self, a: usize, b: usize, by: Option<u64>) -> bool {
        let (Some(x), Some(y)) = (self.of.get(a), self.of.get(b)) else {
            return false;
        };
        x != y && !by.is_some_and(|h| self.opens(h))
    }

    /// Each face's building, by its region: none outside.
    pub fn of_face(&self, f: usize) -> Option<&str> {
        self.of.get(f)?.as_deref()
    }

    /// Whether `h` is a walled door's: its own link goes in.
    pub fn opens(&self, h: u64) -> bool {
        self.walls.0.iter().any(|d| d.hash == h)
    }
}

/// Where Link comes into `placed`'s map: its start markers.
pub(crate) fn ways_in(placed: &[Placement]) -> Vec<[f32; 3]> {
    (placed.iter())
        .filter(|p| p.name == actor::START_POS.get())
        .map(|p| p.pose.at)
        .collect()
}

/// Each of `doors` with a link in `graph` that parts its floor, walled
/// across its doorway, its ends outside then inside, and each face's
/// floor ([`floors`]).
fn parting(
    graph: &Graph,
    doors: &[Placement],
    shut: &dyn Fn(&[[f32; 3]]) -> bool,
) -> (Walls, Vec<usize>) {
    let mut walls = walls(graph, doors);
    let floor = floors(&walls, graph, shut);
    let mut size: HashMap<usize, usize> = HashMap::new();
    for &f in &floor {
        *size.entry(f).or_default() += 1;
    }
    walls.0.retain_mut(|door| {
        let [a, b] = door.ends.map(|f| floor[f]);
        if size[&a] < size[&b] {
            door.ends.reverse();
        }
        a != b
    });
    (walls, floor)
}

/// Which rooms the buildings' doors close off.
pub(super) struct Closed {
    /// The room outside each door, by the door.
    pub outside: HashMap<u64, u32>,
    inside: HashSet<u32>,
}

impl Closed {
    /// What [`wall_and_cut`]'s `walls` close in an `area`, its faces' rooms
    /// `room`. A dungeon's doors stand between rooms with walls of their own.
    pub fn of(area: bool, walls: &Walls, room: &[Option<u32>]) -> Self {
        let doors = || walls.0.iter().filter(|_| area);
        Closed {
            outside: doors()
                .filter_map(|d| Some((d.hash, room[d.ends[0]]?)))
                .collect(),
            inside: doors().filter_map(|d| room[d.ends[1]]).collect(),
        }
    }

    /// The building a shelf at `at`, over room `under`, is bought in: that
    /// room if it's one, or the one with the floor nearest within
    /// [`HOLDER_NEAR`].
    pub fn shop(
        &self,
        graph: &Graph,
        room: &[Option<u32>],
        under: u32,
        at: [f32; 3],
    ) -> Option<u32> {
        if self.inside.contains(&under) {
            return Some(under);
        }
        let mine = |f: usize| room[f].is_some_and(|n| self.inside.contains(&n));
        room[graph.nearest_floor(at, HOLDER_NEAR, mine)?.face]
    }

    /// The part a gold skulltula posed at `pose`, over building `under`, is
    /// hit from where it hangs on the building's outside: the nearest floor
    /// `stands` keeps that its front shows itself to, when none inside
    /// does. Floor runs on under the walls, so what's under it doesn't say.
    pub fn hung(
        &self,
        graph: &Graph,
        room: &[Option<u32>],
        stands: impl Fn(usize) -> bool,
        (under, pose): (u32, &Pose),
    ) -> Option<u32> {
        if !self.inside.contains(&under) {
            return None;
        }
        // Off the wall at its back, which its own up leads away from.
        let up = shape::rotation(pose.rotate).map(|row| row[1]);
        let front = std::array::from_fn(|i| pose.at[i] + up[i] * OFF_WALL);
        let from = |keep: &dyn Fn(u32) -> bool| {
            let shows = |f: usize| graph.sees_to(graph.centers[f], front);
            let keep = |f: usize| stands(f) && room[f].is_some_and(keep) && shows(f);
            graph.nearest_floor(pose.at, REACH_MAX, keep)
        };
        if from(&|n| n == under).is_some() {
            return None;
        }
        let street = |n| split(n).0 == split(under).0 && !self.inside.contains(&n);
        room[from(&street)?.face]
    }

    /// Whether a building's walls stand between rooms `a` and `b`.
    pub fn apart(&self, a: u32, b: u32) -> bool {
        a != b && [a, b].iter().any(|n| self.inside.contains(n))
    }

    /// Whether a way `via` from room `from` to room `to` enters a building
    /// through its walls. Link comes in from the street, or from the
    /// building next to it, by the door alone: floor runs on under the
    /// walls, and the land outside pokes through them, with nothing between
    /// the two to say so.
    pub fn off(&self, from: u32, to: u32, via: rooms::Via) -> bool {
        via != rooms::Via::Door
            && self.inside.contains(&to)
            && (self.inside.contains(&from) || self.outside.values().any(|&r| r == from))
    }
}

/// Each of `doors` with a link in `graph`, walled across its doorway.
fn walls(graph: &Graph, doors: &[Placement]) -> Walls {
    let mut ends = HashMap::new();
    for (f, out) in graph.arcs.iter().enumerate() {
        for arc in out {
            if let Cross::Link {
                via: Via::Door(Some(h)),
                ..
            } = arc.cross
            {
                ends.insert(h, [f, arc.to]);
            }
        }
    }
    let walled = doors.iter().filter_map(|p| {
        let hash = p.hash?;
        let ends = *ends.get(&hash)?;
        Some(Door {
            hash,
            ends,
            wall: line(p),
        })
    });
    Walls(walled.collect())
}

/// The wall across door `p`'s doorway, end to end.
fn line(p: &Placement) -> [[f32; 3]; 2] {
    let [x, y, z] = p.pose.at;
    let [sx, _, sz] = warp::landing_at(&p.pose, Side::Right, HALF_WIDTH);
    [[2.0 * x - sx, y, 2.0 * z - sz], [sx, y, sz]]
}

/// Each face's floor, by its lowest face: what Link walks to and back from
/// through none of `walls`.
fn floors(walls: &Walls, graph: &Graph, shut: &dyn Fn(&[[f32; 3]]) -> bool) -> Vec<usize> {
    let ways: HashSet<(usize, usize)> = walls.ways(graph, true, shut).into_iter().collect();
    let mut near: Vec<Vec<usize>> = vec![vec![]; graph.centers.len()];
    for &(a, b) in ways.iter().filter(|&&(a, b)| ways.contains(&(b, a))) {
        near[a].push(b);
    }
    let mut floor = vec![usize::MAX; near.len()];
    for first in 0..near.len() {
        let mut queue = vec![first];
        while let Some(f) = queue.pop() {
            if floor[f] == usize::MAX {
                floor[f] = first;
                queue.extend(&near[f]);
            }
        }
    }
    floor
}

/// Makes the floor behind each walled door a part of its own in every label
/// it shares with the rest of the map.
fn cut(walls: &Walls, graph: &Graph, labels: &mut Labels, floor: &[usize]) -> Parts {
    let mut parts = Parts::new();
    let mut taken: BTreeSet<u32> = labels.room.iter().flatten().copied().collect();
    let mut within = HashSet::new();
    for door in &walls.0 {
        let [outside, inside] = door.ends;
        let Some(street) = labels.room[outside] else {
            continue;
        };
        if !within.insert(floor[inside]) {
            continue;
        }
        let (mut faces, rest): (Vec<usize>, Vec<usize>) =
            (0..floor.len()).partition(|&f| floor[f] == floor[inside]);
        let beyond: HashSet<Option<u32>> = rest.iter().map(|&f| labels.room[f]).collect();
        let by: Vec<String> = (walls.0.iter())
            .filter(|d| floor[d.ends[1]] == floor[inside])
            .map(|d| d.hash.to_string())
            .collect();
        let why = format!("derived: behind locked door {}", by.join(", "));
        // The door's own floor names its part by where the door lands.
        faces.sort_by_key(|&f| f != inside);
        let mut own: HashMap<Option<u32>, u32> = HashMap::new();
        for f in faces {
            let was = labels.room[f];
            let part = *own.entry(was).or_insert_with(|| {
                let part = match was {
                    // A walk of its own already, a part before the cut.
                    Some(was) if !beyond.contains(&Some(was)) => was,
                    _ => spare(&mut taken, split(was.unwrap_or(street)).0),
                };
                // The floor the door lands on comes first: the building's.
                let region = match f == inside {
                    true => lockable::inside(door.hash),
                    false => None,
                };
                if Some(part) != was || region.is_some() {
                    parts.insert(part, (Point(graph.centers[f]), why.clone(), region));
                }
                part
            });
            labels.room[f] = Some(part);
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use ounce_formats::NavMesh;

    use super::*;
    use crate::known::actor;
    use crate::nav::fixture::{mesh, quad, turned};
    use crate::nav::graph;
    use crate::nav::mesh::{Wall, Walls as Solids};

    /// A street three faces long, south of a building of one face, floor
    /// running on between them through the doorway at x 1. With `open`, a
    /// second way in at x 5.
    fn street(open: bool) -> NavMesh {
        let mut floor = vec![
            quad(0.0, -2.0, 2.0, 0.0, 0.0),
            quad(2.0, -2.0, 4.0, 0.0, 0.0),
            quad(4.0, -2.0, 6.0, 0.0, 0.0),
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
        ];
        if open {
            floor.push(quad(2.0, 0.0, 4.0, 2.0, 0.0));
            floor.push(quad(4.0, 0.0, 6.0, 2.0, 0.0));
        }
        mesh(&floor)
    }

    /// A building's door in the doorway at x 1, turned `yaw`, placed by its
    /// hinge.
    fn door(yaw: f32) -> Placement {
        let hash = lockable::BUILDINGS[0].doors[0];
        let hinge = [1.0 - MIDDLE * yaw.cos(), 0.0, 0.0];
        turned(
            actor::OBJ_DOOR_CHAIN_LOCK_A_01,
            Some(hash),
            hinge,
            [0.0, yaw, 0.0],
        )
    }

    /// The walls and labels of `floor`, all one room, cut by `door`.
    fn parted(floor: &NavMesh, door: &Placement) -> (Walls, Labels, Parts) {
        let doors = doors(std::slice::from_ref(door));
        let mut g = linked(Graph::build(floor, &[], graph::step_up()), &doors);
        let n = floor.faces.len();
        let mut labels = Labels {
            room: vec![Some(3); n],
            part: (0..n).collect(),
            walk: vec![0; n],
            near: vec![],
        };
        let (walls, parts) = wall_and_cut(&mut g, &mut labels, &doors, |_| false);
        (walls, labels, parts)
    }

    #[test]
    fn a_door_is_posed_by_its_doorways_middle() {
        needs_names!();
        for yaw in [0.0, PI] {
            let posed = &doors(&[door(yaw)])[0];
            assert!((posed.pose.at[0] - 1.0).abs() < 1e-4, "{:?}", posed.pose);
        }
        assert!(doors(&[turned(actor::OBJ_POT_A_01, Some(7), [0.0; 3], [0.0; 3])]).is_empty());
    }

    /// The building is the smaller side, whichever way its door faces.
    #[test]
    fn a_buildings_floor_becomes_a_part_of_its_own() {
        needs_names!();
        let floor = street(false);
        for yaw in [0.0, PI] {
            let (walls, labels, parts) = parted(&floor, &door(yaw));
            assert_eq!(walls.0[0].ends, [0, 3]);
            assert_eq!(labels.room[..3], [Some(3); 3]);
            let inside = labels.room[3].expect("a part");
            assert_ne!(inside, 3);
            assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [inside]);
        }
    }

    #[test]
    fn a_building_is_entered_by_its_door_alone() {
        needs_names!();
        let (walls, labels, _) = parted(&street(false), &door(0.0));
        let closed = Closed::of(true, &walls, &labels.room);
        let inside = labels.room[3].expect("a part");
        assert!(closed.off(3, inside, rooms::Via::Drop));
        assert!(!closed.off(3, inside, rooms::Via::Door));
        // Out again, and in from a loft over it, as any floor.
        assert!(!closed.off(inside, 3, rooms::Via::Drop));
        assert!(!closed.off(9, inside, rooms::Via::Drop));
        assert!(!Closed::of(false, &walls, &labels.room).off(3, inside, rooms::Via::Drop));
    }

    #[test]
    fn a_shelf_is_bought_in_the_building_by_it() {
        needs_names!();
        let floor = street(false);
        let (walls, labels, _) = parted(&floor, &door(0.0));
        let closed = Closed::of(true, &walls, &labels.room);
        let graph = Graph::build(&floor, &[], graph::step_up());
        let inside = labels.room[3].expect("a part");
        let shelf = |under, at| closed.shop(&graph, &labels.room, under, at);
        assert_eq!(shelf(inside, [0.0; 3]), Some(inside));
        assert_eq!(shelf(9, graph.centers[3]), Some(inside));
        assert_eq!(shelf(9, [100.0, 0.0, 0.0]), None);
    }

    /// Over the building's floor either way: which side of the wall it
    /// faces says where it's hit from.
    #[test]
    fn a_skulltula_hung_outside_is_hit_from_the_street() {
        needs_names!();
        let floor = street(false);
        let (walls, labels, _) = parted(&floor, &door(0.0));
        let closed = Closed::of(true, &walls, &labels.room);
        let inside = labels.room[3].expect("a part");
        let (a, b) = ([-9.0, -9.0, 0.1], [9.0, -9.0, 0.1]);
        let (c, d) = ([9.0, 9.0, 0.1], [-9.0, 9.0, 0.1]);
        let wall = Wall::new("FakeHouse", vec![[a, b, c], [a, c, d]]);
        let walls = Solids::solid_only(vec![wall]);
        let graph = Graph::build(&floor, &[], graph::step_up()).with_walls(&walls);
        let hung = |turn: f32| {
            let pose = Pose {
                at: [1.0, 2.0, 0.1],
                rotate: [turn, 0.0, 0.0],
                scale: [1.0; 3],
            };
            closed.hung(&graph, &labels.room, |_| true, (inside, &pose))
        };
        assert_eq!(hung(-PI / 2.0), Some(3));
        assert_eq!(hung(PI / 2.0), None);
    }

    /// The clean slate's cut: the street walks to the building's floor by
    /// its door alone, the door's link going in from the street's side,
    /// not by the hinge placed with it. Beside an open way in, the doorway
    /// stays open.
    #[test]
    fn the_clean_slate_enters_a_building_by_its_door_alone() {
        needs_names!();
        let floor = street(false);
        for yaw in [0.0, PI] {
            let placed = door(yaw);
            let hinge = turned(
                actor::OBJ_KOKIRI_DOOR_A_02,
                Some(9),
                placed.pose.at,
                placed.pose.rotate,
            );
            let doors = doors(&[placed]);
            let bare = Graph::build(&floor, std::slice::from_ref(&hinge), graph::step_up());
            let g = walled(bare, &doors, usize::MAX, &[]);
            let into: Vec<Cross> = (0..3)
                .flat_map(|f| g.arcs[f].iter().filter(|a| a.to == 3).map(|a| a.cross))
                .collect();
            let hash = doors[0].hash;
            assert!(!into.is_empty(), "yaw {yaw}");
            let own = |c: &Cross| match c {
                Cross::Link { via, .. } => *via == Via::Door(hash),
                Cross::Edge(_) => false,
            };
            assert!(into.iter().all(own), "yaw {yaw}: {into:?}");
            let hash = hash.expect("a hash");
            let insides = Insides::of(&g, &doors, usize::MAX, &[]);
            assert_eq!(insides.outside(), HashMap::from([(hash, 0)]));
            assert!(insides.refuses(1, 3, None), "a way in past the door");
            assert!(!insides.refuses(0, 3, Some(hash)), "the door's own");
            assert!(!insides.refuses(0, 1, None), "the street");
        }
        let open = street(true);
        let doors = doors(&[door(0.0)]);
        let g = walled(Graph::build(&open, &[], graph::step_up()), &doors, usize::MAX, &[]);
        assert!(Insides::of(&g, &doors, usize::MAX, &[]).outside().is_empty());
        let walk = (g.arcs[0].iter()).any(|a| a.to == 3 && matches!(a.cross, Cross::Edge(_)));
        assert!(walk, "the doorway stays open");
    }

    /// The second way in is collision floor under the wall, joining the
    /// building's floor and the street's: each of its faces is labelled by
    /// the nearest navmesh face it joins, a tie inside.
    #[test]
    fn collision_floor_under_a_wall_is_labelled_face_by_face() {
        needs_names!();
        let open = street(true);
        let doors = doors(&[door(0.0)]);
        let bare = Graph::build(&open, &[], graph::step_up());
        let insides = Insides::of(&linked(bare, &doors), &doors, 4, &[]);
        let region = doors[0].hash.and_then(lockable::inside);
        assert_eq!(insides.of_face(3), region.as_deref());
        assert_eq!(insides.of_face(4), region.as_deref());
        assert_eq!(insides.of_face(5), None);
        assert!(insides.refuses(4, 5, None) && insides.refuses(1, 4, None));
        assert!(!insides.refuses(0, 1, None));
    }

    #[test]
    fn a_door_beside_an_open_way_in_parts_nothing() {
        needs_names!();
        let (walls, labels, parts) = parted(&street(true), &door(0.0));
        assert!(walls.0.is_empty() && parts.is_empty());
        assert!(labels.room.iter().all(|r| *r == Some(3)));
    }
}
