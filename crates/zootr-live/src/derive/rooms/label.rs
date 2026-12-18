//! Each navmesh face's room: the room of the nearest placement the game
//! numbers, by walking distance, stopping at obstacles.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

use ounce_formats::par_map;

use super::Segment;
use super::spots::flat;
use crate::derive::ENEMY_COUNTER;
use crate::known::actor;
use crate::nav::graph::{Arc, Cross, Graph, Via, border_drop, dist};
use crate::rules::rooms;
use crate::warp::Placement;

/// The widest level gap a room spreads across, in m: a short hop over a
/// crack or a ledge's lip, well inside any jump. For labelling only, never a
/// reach claim (`player/limits.toml` holds those).
pub(super) const GAP: f32 = 2.0;

/// A distance the heap can order.
#[derive(Clone, Copy)]
struct Far(f32);
impl PartialEq for Far {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Far {}
impl PartialOrd for Far {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Far {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The rules' way across, and the thing it waits on, for a navmesh link's.
pub(crate) fn via_of(via: Via) -> (rooms::Via, Option<u64>) {
    match via {
        Via::Walk => (rooms::Via::Walk, None),
        Via::Door(h) => (rooms::Via::Door, h),
        Via::Drop => (rooms::Via::Drop, None),
        Via::Step => (rooms::Via::Step, None),
        Via::Climb(h) => (rooms::Via::Climb, h),
        Via::Crawl(h) => (rooms::Via::Crawl, h),
        Via::Swim(h) => (rooms::Via::Swim, h),
    }
}

/// The rules' way across a walk or a step from face `a` to `b`: a sink in
/// the Iron Boots where either lies on a water's bed ([`Graph::bottoms`]),
/// since Link floats there without them (the maintainer, 2026-12-12).
pub(super) fn on_foot(via: rooms::Via, bottoms: &[bool], a: usize, b: usize) -> rooms::Via {
    let walked = matches!(via, rooms::Via::Walk | rooms::Via::Step);
    match walked && (bottoms[a] || bottoms[b]) {
        true => rooms::Via::Sink,
        false => via,
    }
}

/// What stands on a way: nothing, only a block Link moves aside, or a
/// door's shutter, a web or another obstacle that parts two rooms.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum InWay {
    Clear,
    Block,
    Shut,
}

/// The path an arc takes: face to face across a shared edge (a shutter in
/// the doorway sits on it), or a link's own ends.
pub(super) fn path_of(graph: &Graph, from: usize, arc: &Arc) -> Segment {
    match arc.cross {
        Cross::Edge(_) => (graph.centers[from], graph.centers[arc.to]),
        Cross::Link { from: a, to: b, .. } => (a, b),
    }
}

/// Each face's room and part.
pub(super) struct Labels {
    /// `None` for a face no named placement reaches.
    pub room: Vec<Option<u32>>,
    /// The faces joined with nothing in the way share a part: a chest
    /// behind a web is in another part of its room.
    pub part: Vec<usize>,
    /// A room's floor Link walks both ways with nothing in the way,
    /// numbered by a face: what a confirmed `[[part]]` cuts from its room.
    pub walk: Vec<usize>,
    /// Each face's neighbours across what joins a part, both ways: `part`
    /// numbers its pieces.
    pub near: Vec<Vec<usize>>,
}

/// Each face's room. A room spreads across anything but a door or a path
/// `blocked` says an obstacle stands on, so rooms meet at their doors,
/// shutters and webs. A block parts its floor, not its room: the floor
/// past it is still the room's.
pub(super) fn label(
    graph: &Graph,
    placed: &[Placement],
    rooms: &HashMap<u64, u32>,
    first_floor: usize,
    blocked: impl Fn(&[[f32; 3]]) -> InWay + Sync,
) -> Labels {
    let n = graph.centers.len();
    // Whether an obstacle stands on each arc's path: asked of every one
    // at once, over the cores, since no answer hangs on another's.
    let faces: Vec<usize> = (0..n).collect();
    let shut = par_map(&faces, |&from| -> Vec<InWay> {
        let shut = |arc| {
            let (a, b) = path_of(graph, from, arc);
            blocked(&[graph.centers[from], a, b, graph.centers[arc.to]])
        };
        graph.arcs[from].iter().map(shut).collect()
    });
    // Both ways: a ledge whose only arc is a drop off it is still its room's.
    // `near` leaves out what an obstacle stands on, `all` keeps it, and
    // `roomy` keeps a block's: a room spreads past one.
    let [mut near, mut all, mut roomy]: [Vec<Vec<usize>>; 3] =
        std::array::from_fn(|_| vec![vec![]; n]);
    // One way, against the arc: who gets to each face with nothing but a
    // block in the way.
    let mut back: Vec<Vec<usize>> = vec![vec![]; n];
    // Both ways, a walk or a step with nothing in the way.
    let mut walk: Vec<Vec<usize>> = vec![vec![]; n];
    // A water's bed is a part of its own, Link reaching it only in the
    // Iron Boots, but stays in its walk: an area's walks keep their keys.
    let bottoms = graph.bottoms();
    // Both ways, anything but a crawl; and each crawl's two ends.
    let mut beside: Vec<Vec<usize>> = vec![vec![]; n];
    let mut crawls: Vec<usize> = vec![];
    let mut join = |a: usize, b: usize, way: InWay, walked: bool, crawl: bool, long: bool| {
        all[a].push(b);
        all[b].push(a);
        if crawl {
            crawls.extend([a, b]);
        } else {
            beside[a].push(b);
            beside[b].push(a);
        }
        let open = !crawl && way == InWay::Clear;
        if open && !long && bottoms[a] == bottoms[b] {
            near[a].push(b);
            near[b].push(a);
        }
        if !crawl && way != InWay::Shut {
            roomy[a].push(b);
            roomy[b].push(a);
            back[b].push(a);
        }
        if open && walked {
            walk[a].push(b);
            walk[b].push(a);
        }
    };
    for (from, (arcs, shut)) in graph.arcs.iter().zip(shut).enumerate() {
        for (arc, shut) in arcs.iter().zip(shut) {
            if !matches!(
                arc.cross,
                Cross::Link {
                    via: Via::Door(_),
                    ..
                }
            ) {
                // A crawl may join two rooms (the basement's has a room
                // change at each mouth), so a room crosses one only to floor
                // no placement reached first, like floor between obstacles.
                let crawl = matches!(
                    arc.cross,
                    Cross::Link {
                        via: Via::Crawl(_),
                        ..
                    }
                );
                let walked = matches!(
                    arc.cross,
                    Cross::Edge(_)
                        | Cross::Link {
                            via: Via::Walk | Via::Step,
                            ..
                        }
                );
                // A long drop is one way: the floor under it is a part of
                // its own, as step 2's redo makes every drop's.
                let long = matches!(
                    arc.cross,
                    Cross::Link { via: Via::Drop, from: top, to: foot } if top[1] - foot[1] > border_drop()
                );
                join(from, arc.to, shut, walked, crawl, long);
            }
        }
    }
    let gaps = graph.gaps(GAP);
    let shut = par_map(&gaps, |hop| blocked(&[hop.leave, hop.land]));
    for (hop, shut) in gaps.iter().zip(shut) {
        join(hop.from, hop.to, shut, true, false, false);
    }
    let mut best: Vec<Option<(f32, u32)>> = vec![None; n];
    let mut heap = BinaryHeap::new();
    let seeds: Vec<Seed> = (placed.iter())
        .filter_map(|p| {
            Some(Seed {
                at: p.pose.at,
                room: *rooms.get(&p.hash?)?,
                counter: p.name.contains(ENEMY_COUNTER),
                wall: p.name == actor::AIR_WALL_ENEMY.get(),
                facing: facing(p.pose.rotate),
            })
        })
        .collect();
    for (at, room) in doorway_seeds(&seeds) {
        // On the navmesh: a door's leaf stands where the collision floors
        // run on through the doorway, on whichever side.
        let Some(snap) = graph.locate_where(at, |f| f < first_floor) else {
            continue;
        };
        let d = dist(snap.at, graph.centers[snap.face]);
        if best[snap.face].is_none_or(|(b, _)| d < b) {
            best[snap.face] = Some((d, room));
            heap.push(Reverse((Far(d), snap.face, room)));
        }
    }
    spread(graph, &roomy, &mut best, heap, &vec![false; n]);
    // The floor between two obstacles (Deku hangs shutters in pairs) joins
    // the nearest room past them; a face pass one placed keeps its room.
    // Collision floor takes its room only from the first spread: one no room
    // reached without crossing an obstacle stays roomless, never the
    // nearest room through the shutter beside it.
    let kept: Vec<bool> = (best.iter().enumerate())
        .map(|(f, b)| b.is_some() || f >= first_floor)
        .collect();
    let heap = (0..n)
        .filter_map(|f| Some(Reverse((Far(0.0), f, best[f]?.1))))
        .collect();
    for b in best.iter_mut().flatten() {
        b.0 = 0.0;
    }
    spread(graph, &all, &mut best, heap, &kept);
    let mut room: Vec<Option<u32>> = best.into_iter().map(|b| b.map(|(_, r)| r)).collect();
    let home = homeward(&room, &back, first_floor);
    for (f, r) in room.iter_mut().enumerate().skip(first_floor) {
        if !home[f] {
            *r = None;
        }
    }
    // A crawl's end on floor no room took (between a crawl hole's walls)
    // is the room it leads into, past the hole beside it, so the crawl
    // joins that room: the Lon Lon silo's is its only way in.
    for &f in &crawls {
        if room[f].is_none() {
            room[f] = beside[f].iter().find_map(|&b| room[b]);
        }
    }
    let part = parts(&near);
    // A pool no placement reaches, that Link plunges into from one room
    // only, with nothing in the way (the Ice Cavern's back door lies in one
    // 11 m down), is that room's. One plunged into from two rooms stays in
    // none: which it belongs to is a confirmed entry's call.
    let mut pools: HashMap<usize, BTreeSet<u32>> = HashMap::new();
    for hop in graph.plunges() {
        if let (Some(r), None) = (room[hop.from], room[hop.to])
            && blocked(&[hop.leave, hop.land]) == InWay::Clear
        {
            pools.entry(part[hop.to]).or_default().insert(r);
        }
    }
    for (f, r) in room.iter_mut().enumerate() {
        if r.is_none()
            && let Some([only]) = pools
                .get(&part[f])
                .map(|rs| rs.iter().copied().collect::<Vec<_>>())
                .as_deref()
        {
            *r = Some(*only);
        }
    }
    let walk = parts_where(&walk, |a, b| room[a] == room[b]);
    Labels {
        room,
        part,
        walk,
        near,
    }
}

/// Which faces lead Link back to their room's navmesh (the faces before
/// `first_floor`) through their own room's faces, by `back`'s arcs
/// reversed. Collision floor that doesn't (a corridor's roof, reached only
/// by dropping from the floor above) is in no room: standing on it puts
/// Link in none of the rooms round it.
fn homeward(room: &[Option<u32>], back: &[Vec<usize>], first_floor: usize) -> Vec<bool> {
    let mut home: Vec<bool> = (0..room.len())
        .map(|f| f < first_floor && room[f].is_some())
        .collect();
    let mut stack: Vec<usize> = (0..room.len()).filter(|&f| home[f]).collect();
    while let Some(f) = stack.pop() {
        for &from in &back[f] {
            if !home[from] && room[from] == room[f] {
                home[from] = true;
                stack.push(from);
            }
        }
    }
    home
}

/// How far past its doorway a door leaf seeds its room, in m: the game's
/// room change volumes stand about that far out from a shutter.
const DOORWAY_OUT: f32 = 1.0;

/// How near two placements of different rooms stand to be one door's
/// leaves, in m: a Deku shutter's are 0.4 to 0.9 m apart.
const LEAVES: f32 = 1.2;

/// How far over or under an enemy counter an air wall across its door
/// stands, in m: 1.3 m over the Water Temple's Dark Link room's, 2.4 m
/// over the Ice Cavern's Freezard bars.
const COUNTER_RISE: f32 = 3.0;

/// A placement that numbers a room, where it stands.
#[derive(Clone, Copy)]
struct Seed {
    at: [f32; 3],
    room: u32,
    /// Whether it's an enemy counter.
    counter: bool,
    /// Whether it's an air wall a fight puts up across a door.
    wall: bool,
    /// The way it faces, flat: a door leaf's, across its doorway.
    facing: [f32; 2],
}

/// The way a placement turned by `rotate` faces, flat: its own +z. A turn
/// of half a circle on x and z flips its yaw, as many door leaves stand.
fn facing(rotate: [f32; 3]) -> [f32; 2] {
    let turn = crate::heights::euler(rotate);
    [turn[0][2], turn[2][2]]
}

/// Whether two placements of different rooms are one door's leaves: side
/// by side, or an enemy counter and the air wall across its door, measured
/// flat since the wall stands well over or under it.
fn leaves(a: &Seed, b: &Seed) -> bool {
    let across = (a.counter && b.wall) || (a.wall && b.counter);
    a.room != b.room
        && (dist(a.at, b.at) <= LEAVES
            || (across && flat(a.at, b.at) <= LEAVES && (a.at[1] - b.at[1]).abs() <= COUNTER_RISE))
}

/// `seeds` with each one on a doorway moved to its own side. Placements of
/// two rooms side by side are a door's leaves (a Deku shutter's carry the
/// room on each side), so each moves [`DOORWAY_OUT`] further along the line
/// from the other rooms' leaves to it, across the doorway the way it faces:
/// a leaf at its doorway's edge stands beside the other side's, and straight
/// away would slide it along the doorway, past its frame. An enemy counter
/// or air wall faces no doorway, so moves straight away. Side by side, not
/// on one face: the collision floors' small faces put a doorway's leaves on
/// several.
fn doorway_seeds(seeds: &[Seed]) -> Vec<([f32; 3], u32)> {
    (seeds.iter())
        .map(|s| {
            let others: Vec<[f32; 3]> = (seeds.iter())
                .filter(|o| leaves(s, o))
                .map(|o| o.at)
                .collect();
            let (at, room) = (s.at, s.room);
            if others.is_empty() {
                return (at, room);
            }
            let n = others.len() as f32;
            let mid: [f32; 3] =
                std::array::from_fn(|k| others.iter().map(|o| o[k]).sum::<f32>() / n);
            let away = [at[0] - mid[0], 0.0, at[2] - mid[2]];
            let away = match s.counter || s.wall {
                true => away,
                false => {
                    let [x, z] = s.facing;
                    let across = away[0] * x + away[2] * z;
                    [x * across, 0.0, z * across]
                }
            };
            let len = dist(away, [0.0; 3]).max(f32::EPSILON);
            (
                std::array::from_fn(|k| at[k] + away[k] / len * DOORWAY_OUT),
                room,
            )
        })
        .collect()
}

/// Each face's part: the faces `near` joins, numbered by their first face.
fn parts(near: &[Vec<usize>]) -> Vec<usize> {
    parts_where(near, |_, _| true)
}

/// Each face's part: the faces `near` joins where `same` holds of both
/// ends, numbered by their first face.
pub(super) fn parts_where(near: &[Vec<usize>], same: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let mut part = vec![usize::MAX; near.len()];
    for start in 0..near.len() {
        if part[start] != usize::MAX {
            continue;
        }
        part[start] = start;
        let mut stack = vec![start];
        while let Some(f) = stack.pop() {
            for &to in &near[f] {
                if part[to] == usize::MAX && same(f, to) {
                    part[to] = start;
                    stack.push(to);
                }
            }
        }
    }
    part
}

/// Spreads each room in `heap` over `near`, nearest first, never into a
/// face `kept` holds.
fn spread(
    graph: &Graph,
    near: &[Vec<usize>],
    best: &mut [Option<(f32, u32)>],
    mut heap: BinaryHeap<Reverse<(Far, usize, u32)>>,
    kept: &[bool],
) {
    while let Some(Reverse((Far(d), face, room))) = heap.pop() {
        if best[face].is_some_and(|(b, r)| b < d || (b == d && r != room)) {
            continue;
        }
        for &to in near[face].iter().filter(|&&to| !kept[to]) {
            let next = d + dist(graph.centers[face], graph.centers[to]);
            if best[to].is_none_or(|(b, _)| next < b) {
                best[to] = Some((next, room));
                heap.push(Reverse((Far(next), to, room)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph;
    use crate::warp::Pose;

    #[test]
    fn collision_floor_that_never_leads_back_to_its_room_is_in_none() {
        // Faces 0 and 1 are navmesh, 2 and 3 collision floor. 2 drops back
        // into 1; 3 is reached from 2 only, and leads nowhere.
        let room = vec![Some(1), Some(1), Some(1), Some(1)];
        let back = vec![vec![1], vec![0, 2], vec![1], vec![2]];
        assert_eq!(homeward(&room, &back, 2), vec![true, true, true, false]);
        // A face of another room on the way home doesn't count.
        let room = vec![Some(1), Some(2), Some(1), Some(1)];
        assert_eq!(homeward(&room, &back, 2), vec![true, true, false, false]);
    }

    fn tag(hash: u64, at: [f32; 3]) -> Placement {
        Placement {
            name: "Obj_FakeTag".into(),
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

    /// Four floors in a row, x 0 to 8, a room tagged at each end, and one
    /// floor far off that nothing tags.
    fn row() -> (ounce_formats::NavMesh, Vec<Placement>, HashMap<u64, u32>) {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(4.0, 0.0, 6.0, 2.0, 0.0),
            quad(6.0, 0.0, 8.0, 2.0, 0.0),
            quad(50.0, 0.0, 52.0, 2.0, 0.0),
        ]);
        let placed = vec![tag(1, [1.0, 0.0, 1.0]), tag(2, [7.0, 0.0, 1.0])];
        (m, placed, HashMap::from([(1, 1), (2, 2)]))
    }

    #[test]
    fn each_floor_takes_the_room_of_the_nearest_tag_by_walking() {
        let (m, placed, rooms) = row();
        let g = Graph::build(&m, &placed, graph::step_up(true));
        let labels = label(&g, &placed, &rooms, usize::MAX, |_| InWay::Clear).room;
        assert_eq!(labels, [Some(1), Some(1), Some(2), Some(2), None]);
    }

    /// A pool 5 m deep over the middle two floors: its bed is a part of
    /// its own, still its room's, and a walk onto it sinks.
    #[test]
    fn a_pools_bed_is_a_part_of_its_own() {
        use crate::nav::water::{Water, tests};
        let (m, placed, rooms) = row();
        let pool = Water::of(
            &tests::placed([4.0, 5.0, 1.0], 0.0, [0.3, 1.0, 0.3]),
            tests::TILE,
        );
        let g = Graph::build(&m, &placed, graph::step_up(true)).with_swims(&[pool], true);
        let labels = label(&g, &placed, &rooms, usize::MAX, |_| InWay::Clear);
        assert_eq!(labels.room, [Some(1), Some(1), Some(2), Some(2), None]);
        assert_eq!(labels.part, [0, 1, 1, 3, 4]);
        let bottoms = g.bottoms();
        assert_eq!(on_foot(rooms::Via::Walk, &bottoms, 0, 1), rooms::Via::Sink);
        assert_eq!(on_foot(rooms::Via::Step, &bottoms, 2, 1), rooms::Via::Sink);
        assert_eq!(on_foot(rooms::Via::Walk, &bottoms, 3, 4), rooms::Via::Walk);
        assert_eq!(on_foot(rooms::Via::Drop, &bottoms, 0, 1), rooms::Via::Drop);
    }

    /// Whether a way crosses x `x`.
    fn crosses(w: &[[f32; 3]], x: f32) -> bool {
        (w[0][0] - x) * (w[w.len() - 1][0] - x) < 0.0
    }

    /// An obstacle at x 2 holds room 1 back, so the floor past it is room 2's.
    #[test]
    fn a_room_stops_at_an_obstacle() {
        let (m, placed, rooms) = row();
        let g = Graph::build(&m, &placed, graph::step_up(true));
        let at_two = |w: &[[f32; 3]]| {
            if crosses(w, 2.0) {
                InWay::Shut
            } else {
                InWay::Clear
            }
        };
        let labels = label(&g, &placed, &rooms, usize::MAX, at_two).room;
        assert_eq!(labels, [Some(1), Some(2), Some(2), Some(2), None]);
    }

    /// Navmesh at x 0 to 2, then collision floor past an obstacle at x 2,
    /// as past the crates in Lon Lon Ranch's store room. Floor past a
    /// shutter is no room's but by its own navmesh; a block parts its
    /// floor, not its room.
    #[test]
    fn collision_floor_past_a_block_is_its_room() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(4.0, 0.0, 6.0, 2.0, 0.0),
        ]);
        let placed = vec![tag(1, [1.0, 0.0, 1.0])];
        let rooms = HashMap::from([(1, 1)]);
        let g = Graph::build(&m, &placed, graph::step_up(true));
        let labels = |stands| {
            let at_two = move |w: &[[f32; 3]]| {
                if crosses(w, 2.0) {
                    stands
                } else {
                    InWay::Clear
                }
            };
            label(&g, &placed, &rooms, 1, at_two)
        };
        assert_eq!(labels(InWay::Shut).room, [Some(1), None, None]);
        let block = labels(InWay::Block);
        assert_eq!(block.room, [Some(1), Some(1), Some(1)]);
        assert_ne!(block.part[0], block.part[1], "the block parts it");
    }

    /// The floor between two obstacles joins the nearest room past them.
    #[test]
    fn the_floor_between_two_obstacles_joins_a_room() {
        let (m, placed, rooms) = row();
        let g = Graph::build(&m, &placed, graph::step_up(true));
        let between = |w: &[[f32; 3]]| {
            let shut = [2.0, 6.0].iter().any(|&x| crosses(w, x));
            if shut { InWay::Shut } else { InWay::Clear }
        };
        let labels = label(&g, &placed, &rooms, usize::MAX, between).room;
        assert!(labels[1].is_some() && labels[2].is_some(), "{labels:?}");
    }

    /// A crawl from floor at x 0 to 2 ends on collision floor at x 10 to 12,
    /// beside a crawl hole at x 12 with its room past it, as into the Lon
    /// Lon silo: the crawl's end is that room's.
    #[test]
    fn a_crawls_end_is_the_room_it_leads_into() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(12.0, 0.0, 14.0, 2.0, 0.0),
            quad(10.0, 0.0, 12.0, 2.0, 0.0),
        ]);
        let placed = vec![tag(1, [1.0, 0.0, 1.0]), tag(2, [13.0, 0.0, 1.0])];
        let rooms = HashMap::from([(1, 1), (2, 2)]);
        let mut g = Graph::build(&m, &placed, graph::step_up(true));
        for (from, to, at) in [
            (0, 2, [[2.0, 0.0, 1.0], [10.0, 0.0, 1.0]]),
            (2, 0, [[10.0, 0.0, 1.0], [2.0, 0.0, 1.0]]),
        ] {
            g.arcs[from].push(Arc {
                to,
                cost: 8.0,
                cross: Cross::Link {
                    via: Via::Crawl(None),
                    from: at[0],
                    to: at[1],
                },
            });
        }
        let hole = |w: &[[f32; 3]]| {
            if crosses(w, 12.0) {
                InWay::Shut
            } else {
                InWay::Clear
            }
        };
        let labels = label(&g, &placed, &rooms, 2, hole);
        assert_eq!(labels.room, [Some(1), Some(2), Some(2)]);
        assert_ne!(labels.part[1], labels.part[2], "the hole parts it");
    }

    fn seed(at: [f32; 3], room: u32, counter: bool, wall: bool) -> Seed {
        Seed {
            at,
            room,
            counter,
            wall,
            facing: [0.0, 1.0],
        }
    }

    /// The Fire Temple lobby's door leaf stands at its doorway's edge,
    /// beside the lava room's lock rather than across from it: it moves out
    /// across the doorway, the way it faces, never along it onto the lava
    /// room's floor past the frame.
    #[test]
    fn a_leaf_at_its_doorways_edge_moves_out_across_it() {
        let across = |at, room| Seed {
            facing: [-1.0, 0.0],
            ..seed(at, room, false, false)
        };
        let moved = doorway_seeds(&[across([0.6, 0.0, 0.0], 1), across([0.5, 0.0, 1.0], 0)]);
        assert_eq!(
            moved[1].0,
            [-0.5, 0.0, 1.0],
            "the door's leaf, to its room's side"
        );
        assert_eq!(moved[0].0, [1.6, 0.0, 0.0], "the lock, to its own");
    }

    /// The fire wall maze's leaves by room 24's door are turned half a
    /// circle on x and z, so face a quarter turn off their yaw: across the
    /// doorway, as room 24's own leaf there does.
    #[test]
    fn a_leaf_flipped_on_x_and_z_faces_by_its_whole_turn() {
        use std::f32::consts::{FRAC_PI_4, PI};
        let near =
            |[x, z]: [f32; 2], [a, b]: [f32; 2]| (x - a).abs() < 1e-5 && (z - b).abs() < 1e-5;
        let flipped = facing([PI, FRAC_PI_4, PI]);
        let plain = facing([0.0, -FRAC_PI_4, 0.0]);
        assert!(
            near(flipped, [-plain[0], -plain[1]]),
            "{flipped:?} {plain:?}"
        );
        assert!(near(facing([0.0, -FRAC_PI_4 * 2.0, 0.0]), [-1.0, 0.0]));
    }

    /// The air wall across an enemy counter's door hangs 1.25 m over the
    /// counter: it's the door's other leaf, and each moves out to its own
    /// side, as the Dark Link room's do.
    #[test]
    fn an_air_wall_over_an_enemy_counter_is_its_doors_other_leaf() {
        let wall = seed([0.0, 1.25, -0.32], 7, false, true);
        let counter = seed([0.0, 0.0, 0.0], 22, true, false);
        let moved = doorway_seeds(&[wall, counter]);
        assert!(moved[0].0[2] < -1.0, "the air wall seeds its room's side");
        assert!(moved[1].0[2] > 0.9, "the counter seeds its own");
        // One a floor above isn't the counter's door's.
        let above = seed([0.0, 6.0, -0.32], 7, false, true);
        assert_eq!(doorway_seeds(&[above, counter])[1].0, counter.at);
        // Nor is a shutter 2 m over the counter, nor an air wall over a
        // shutter with no counter: both stay a 3D measure apart.
        let shutter = seed([0.0, 2.0, -0.2], 8, false, false);
        assert_eq!(doorway_seeds(&[shutter, counter])[0].0, shutter.at);
        let lattice = seed([0.0, 0.0, 0.0], 12, false, false);
        assert_eq!(doorway_seeds(&[wall, lattice])[0].0, wall.at);
    }
}
