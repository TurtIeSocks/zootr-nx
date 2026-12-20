//! A map as derive reads it: its level, its rooms and the obstacles
//! placed in it, with how a path meets one.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3, par_map};

use super::confirmed::split;
use super::label::{self, InWay, label};
use super::tuning::{BESIDE, CATCH};
use crate::nav::Level;
use crate::nav::clear::grown;
use crate::nav::graph::dist;
use crate::nav::shape::{Solid, inside, parts_of};
use crate::rules::kinds::{Kind, Sets};
use crate::tools::is_block;

/// How far round an obstacle's collision a path still meets it, in m.
const ON: f32 = 0.5;

/// How long an edge of floor round an overworld obstacle may be, in m:
/// finer than the gaps Link fits through between the Goron City maze's
/// rocks.
const FINE: f32 = 0.5;
/// How far round an obstacle's footprint the floor is cut fine, in m.
const ROUND: f32 = 0.5;

/// Whether the straight path from `a` to `b` passes through `solid`.
/// Over an overworld's open floor (`area`), a path that starts and ends
/// within it stands in it, as on the floor of a rock's own part, unless
/// it leaves through its bottom, as down a grotto's covered hole from its
/// top or from the floor under it.
fn blocks(solid: &Solid, a: [f32; 3], b: [f32; 3], area: bool) -> bool {
    let within = |p: [f32; 3]| solid.holds([p[0], p[2]]);
    let through = a[1].min(b[1]) < solid.low - ON;
    meets(solid, a, b) && !(area && within(a) && within(b) && !through)
}

/// Whether `solid` stands on `way`: a link's leg from its face's center,
/// its two spots, and its leg on, or a hop's two spots. On an overworld's
/// open floor each leg counts, as the faces round a rock are cut fine; a
/// dungeon reads the two spots alone.
fn blocks_way(solid: &Solid, way: &[[f32; 3]], area: bool) -> bool {
    match (area, way) {
        (true, _) => way.windows(2).any(|w| blocks(solid, w[0], w[1], true)),
        (false, [_, a, b, _] | [a, b]) => meets(solid, *a, *b),
        (false, _) => false,
    }
}

/// Whether `way` stands on `solid`'s top: a point of it over its
/// footprint at its height. A Song of Time block that starts hidden is
/// that alone, a floor the song raises, in no way before then.
fn stands_on(solid: &Solid, way: &[[f32; 3]]) -> bool {
    (way.iter()).any(|p| solid.holds([p[0], p[2]]) && (p[1] - solid.high).abs() <= ON)
}

/// Whether `way` needs a hidden Song of Time block `solid` that bridges
/// a gap: it stands on its top or crosses its footprint, where only the
/// raised block holds Link.
fn bridged(solid: &Solid, way: &[[f32; 3]], area: bool) -> bool {
    stands_on(solid, way) || blocks_way(solid, way, area)
}

/// The faces (by their `centers`) round `solids`' footprints: within
/// `by` m of one, in none, and at its height.
pub(super) fn beside(centers: &[[f32; 3]], solids: &[Solid], by: f32) -> Vec<usize> {
    let rings: Vec<Vec<[f32; 2]>> = solids.iter().map(|s| grown(&s.ring, by)).collect();
    (0..centers.len())
        .filter(|&f| {
            let (c, flat) = (centers[f], [centers[f][0], centers[f][2]]);
            let level = |s: &Solid| c[1] >= s.low - ON && c[1] <= s.high + ON;
            !solids.iter().any(|s| s.holds(flat))
                && (solids.iter().zip(&rings)).any(|(s, r)| level(s) && inside(r, flat))
        })
        .collect()
}

/// The node Link breaks `solids` (an area's rock that is itself a check,
/// at `at`) from: the faces beside it in room `base` (`room` holds each
/// face's node), a part Link enters (`entered`) before a pocket nothing
/// leads into, then the nearest.
pub(super) fn broken_from(
    centers: &[[f32; 3]],
    room: &[Option<u32>],
    solids: &[Solid],
    (base, at): (u32, [f32; 3]),
    entered: &HashSet<u32>,
) -> Option<u32> {
    let key = |f: usize| {
        let n = room[f].unwrap_or(base);
        let pocket = split(n).1 != crate::rules::rooms::MAIN && !entered.contains(&n);
        (pocket, dist(centers[f], at))
    };
    let f = (beside(centers, solids, BESIDE).into_iter())
        .filter(|&f| room[f].is_some_and(|n| split(n).0 == base))
        .min_by(|&a, &b| {
            let (ka, kb) = (key(a), key(b));
            ka.0.cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
        })?;
    room[f]
}

/// Whether face corners `c` lie round `solid`, flat and in height.
fn round(solid: &Solid, c: &[[f32; 3]]) -> bool {
    let at = |i: usize| span(c.iter().map(|v| v[i]));
    let of = |i: usize| span(solid.ring.iter().map(|v| v[i]));
    let near = |(lo, hi): (f32, f32), (a, b): (f32, f32), by: f32| lo <= b + by && hi >= a - by;
    near(at(0), of(0), ROUND)
        && near(at(2), of(1), ROUND)
        && near(at(1), (solid.low, solid.high), ON)
}

/// The least and most of `xs`.
fn span(xs: impl Iterator<Item = f32>) -> (f32, f32) {
    xs.fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
}

/// Whether the straight path from `a` to `b` passes through `solid`.
fn meets(solid: &Solid, a: [f32; 3], b: [f32; 3]) -> bool {
    meets_by(solid, a, b, ON)
}

/// Whether the straight path from `a` to `b` passes through `solid`, or
/// within `slack` m over or under it.
pub(in crate::derive) fn meets_by(solid: &Solid, a: [f32; 3], b: [f32; 3], slack: f32) -> bool {
    // Exactly, not by samples: a Deku shutter is 0.11 m thick, and the
    // collision floors' small triangles make short paths that step over it.
    let Some((t0, t1)) = solid.over([a[0], a[2]], [b[0], b[2]]) else {
        return false;
    };
    let y = |t: f32| a[1] + (b[1] - a[1]) * t;
    let (lo, hi) = (y(t0).min(y(t1)), y(t0).max(y(t1)));
    lo <= solid.high + slack && hi >= solid.low - slack
}

/// One map as derive reads it: its level, the rooms its placements
/// number, and the obstacles placed in it with their collision.
pub(in crate::derive) struct Floor<'k> {
    pub level: Level,
    pub rooms_of: HashMap<u64, u32>,
    pub obstacles: Vec<(u64, &'k Kind, Vec<Solid>)>,
    /// The gold skulltulas that drop to the floor when they show.
    pub pops_out: HashSet<u64>,
    /// The obstacles that are blocks Link moves aside.
    blocks: HashSet<u64>,
    /// The Song of Time blocks hidden until the song: floor that needs it.
    hidden: HashSet<u64>,
    /// Of `hidden`, those over no floor, whose footprint needs it too.
    bridges: HashSet<u64>,
    /// An overworld map: its floor is cut fine round its obstacles.
    area: bool,
}

impl<'k> Floor<'k> {
    /// `map`, with the rooms the game numbers in it, or with every
    /// placement in room `seed` (an overworld map is one room). A dungeon
    /// map is read as a child (how deep he wades, his crawls): age lives
    /// in its `needs`. An overworld map is read at its own age.
    pub fn of(
        romfs: &Romfs,
        game: &Path,
        map: &str,
        seed: Option<u32>,
        kinds: &HashMap<u32, &'k Kind>,
    ) -> Result<Self> {
        let mut level = Level::of(romfs, game, map)?;
        let rooms_of = match seed {
            Some(room) => (level.placed.iter())
                .filter_map(|p| Some((p.hash?, room)))
                .collect(),
            None => {
                level.child = true;
                crate::warp::rooms_in(romfs, map)?
            }
        };
        let mut obstacles = vec![];
        // No collision floor under a shutter or a web: a doorway joins its
        // rooms through the navmesh, where the obstacle stands on the way.
        // A block Link moves aside leaves its floor, which a walk crosses
        // through it.
        let mut under: Vec<Solid> = vec![];
        let mut blocks = HashSet::new();
        // A Song of Time block hidden at the start keeps its top, floor
        // once the song raises it.
        let stands = crate::warp::song_blocks(romfs, map)?;
        let mut hidden = HashSet::new();
        for p in &level.placed {
            if let (Some(h), Some(k)) = (p.hash, kinds.get(&murmur3(p.name.as_bytes())))
                && k.sets == Sets::Opens
            {
                let solids = parts_of(romfs, p)?;
                if is_block(&p.name) {
                    blocks.insert(h);
                } else if stands.get(&h) == Some(&false) {
                    hidden.insert(h);
                } else {
                    under.extend(solids.iter().cloned());
                }
                obstacles.push((h, *k, solids));
            }
        }
        let mut level = level.with_floors(romfs, &under)?;
        // One over no floor bridges a gap: a way across where it rises
        // needs the song as well as its top.
        let floored = |s: &Solid| {
            let n = s.ring.len() as f32;
            let c = (s.ring.iter()).fold([0.0, 0.0], |c, p| [c[0] + p[0] / n, c[1] + p[1] / n]);
            level.mesh.footing([c[0], s.low, c[1]], 1.0).is_some()
        };
        let bridges = (obstacles.iter())
            .filter(|(h, _, solids)| hidden.contains(h) && !solids.iter().any(floored))
            .map(|(h, _, _)| *h)
            .collect();
        let area = seed.is_some();
        if area {
            // Link passes between two rocks only where his girth fits, as
            // the navmesh keeps him from a wall.
            let girth = level.mesh.erosion;
            for s in obstacles.iter_mut().flat_map(|(_, _, s)| s.iter_mut()) {
                s.ring = grown(&s.ring, girth);
            }
            // Fine round a building's door too: a face spanning its doorway
            // would stand on both sides of its lock.
            let doors: Vec<Solid> = (super::doors::parting(true, &level.placed).iter())
                .map(super::buildings::round)
                .collect();
            let obstacles = obstacles.iter().flat_map(|(_, _, s)| s);
            let solids: Vec<&Solid> = obstacles.chain(&doors).collect();
            level = level.refined(|c| solids.iter().any(|s| round(s, c)), FINE);
        }
        Ok(Self {
            level,
            rooms_of,
            obstacles,
            pops_out: crate::warp::pops_out(romfs, map)?,
            blocks,
            hidden,
            bridges,
            area,
        })
    }

    /// Each of `maps` with its room (see [`Floor::of`]), in their order. A
    /// map's floor hangs on no other map's: all are read at once, over the
    /// cores.
    pub fn each(
        romfs: &Romfs,
        game: &Path,
        maps: &[(String, Option<u32>)],
        kinds: &HashMap<u32, &'k Kind>,
    ) -> Vec<Result<Self>> {
        par_map(maps, |(map, seed)| Self::of(romfs, game, map, *seed, kinds))
    }

    /// The obstacles standing on the way from `a` to `b`.
    pub fn on(&self, a: [f32; 3], b: [f32; 3]) -> Vec<(u64, &'k Kind)> {
        self.on_way(&[a, b])
    }

    /// The obstacles standing on `way` ([`blocks_way`]), and the hidden
    /// Song of Time blocks it stands on ([`stands_on`]) or, over a gap,
    /// crosses ([`bridged`]).
    pub fn on_way(&self, way: &[[f32; 3]]) -> Vec<(u64, &'k Kind)> {
        let on = |h: &u64, s: &Solid| match (self.hidden.contains(h), self.bridges.contains(h)) {
            (true, false) => stands_on(s, way),
            (true, true) => bridged(s, way, self.area),
            (false, _) => blocks_way(s, way, self.area),
        };
        (self.obstacles.iter())
            .filter(|(h, _, solids)| solids.iter().any(|s| on(h, s)))
            .map(|(h, k, _)| (*h, *k))
            .collect()
    }

    /// The obstacles standing on the way from `a` to `b` ([`Floor::on`]),
    /// each with whether its body itself meets the way, rather than only
    /// the slack over and under it ([`ON`]).
    pub fn on_body(&self, a: [f32; 3], b: [f32; 3]) -> Vec<(u64, &'k Kind, bool)> {
        let body = |h: u64| {
            (self.obstacles.iter())
                .filter(|(o, ..)| *o == h)
                .flat_map(|(_, _, solids)| solids)
                .any(|s| meets_by(s, a, b, 0.0))
        };
        (self.on(a, b).into_iter())
            .map(|(h, k)| (h, k, body(h)))
            .collect()
    }

    /// Whether obstacle `h` is a block Link moves aside.
    pub fn is_block(&self, h: u64) -> bool {
        self.blocks.contains(&h)
    }

    /// Each face's room, labelled over `graph`, nothing crossing a way
    /// `walled` says a confirmed wall stands on.
    pub(super) fn labels(
        &self,
        graph: &crate::nav::graph::Graph,
        walled: impl Fn(&[[f32; 3]]) -> bool + Sync,
    ) -> label::Labels {
        let first = self.level.floors.unwrap_or(usize::MAX);
        label(graph, &self.level.placed, &self.rooms_of, first, |way| {
            let on = self.on_way(way);
            if walled(way) || on.iter().any(|(h, _)| !self.blocks.contains(h)) {
                InWay::Shut
            } else if on.is_empty() {
                InWay::Clear
            } else {
                InWay::Block
            }
        })
    }
}

/// Each small-key door's lock among `floors`' obstacles, by placement,
/// as a kind of its own that asks for its door by name: `lock:` and the
/// door's id (`keys::doors`), so a link through it says which door.
pub(super) fn named_locks(floors: &[Floor]) -> Result<HashMap<u64, Kind>> {
    let mut named = HashMap::new();
    for f in floors {
        let doors = crate::keys::doors::doors(&f.level.placed);
        for (h, k, _) in &f.obstacles {
            if let Some(&id) = doors.get(h) {
                let word = crate::keys::doors::word(id);
                named.insert(*h, k.needing(word, k.why.clone())?);
            }
        }
    }
    Ok(named)
}

/// Each small-key door's lock among `obstacles` takes its own kind from
/// `named` ([`named_locks`]).
pub(super) fn name_locks<'k>(
    obstacles: &mut [(u64, &'k Kind, Vec<Solid>)],
    named: &'k HashMap<u64, Kind>,
) {
    for (h, k, _) in obstacles {
        if let Some(n) = named.get(h) {
            *k = n;
        }
    }
}

/// Where a fall through the breaking floor at `at` stops, when it would
/// land at height `land`: the highest other breaking floor on its way
/// down, which holds until it's broken in turn.
pub(super) fn catches(breaking: &[[f32; 3]], at: [f32; 3], land: f32) -> Option<[f32; 3]> {
    let flat = |q: &[f32; 3]| (q[0] - at[0]).hypot(q[2] - at[2]);
    (breaking.iter())
        .filter(|q| q[1] < at[1] && q[1] > land && flat(q) <= CATCH)
        .max_by(|a, b| a[1].total_cmp(&b[1]))
        .copied()
}

#[cfg(test)]
mod tests {
    /// Two face blocks the hammer breaks, one 14 m over the other, over a
    /// floor 8 m further down: the fall through the top one stops on the
    /// lower one; the lower one's falls to the floor.
    #[test]
    fn a_fall_stops_on_the_breaking_floor_under_it() {
        let (top, low) = ([0.0, 167.5, 0.0], [0.0, 153.1, 0.0]);
        let breaking = [top, low, [9.0, 160.0, 0.0]];
        assert_eq!(catches(&breaking, top, 145.0), Some(low));
        assert_eq!(catches(&breaking, low, 145.0), None);
        assert_eq!(catches(&breaking, top, 155.0), None);
    }

    use super::*;

    #[test]
    fn a_path_meets_a_solid_it_passes_through() {
        let wall = Solid {
            name: "Obj_FakeShutter".into(),
            hash: Some(3),
            ring: vec![[1.9, 0.0], [2.1, 0.0], [2.1, 2.0], [1.9, 2.0]],
            low: 0.0,
            high: 3.0,
        };
        assert!(meets(&wall, [1.0, 0.0, 1.0], [3.0, 0.0, 1.0]));
        assert!(!meets(&wall, [3.0, 0.0, 1.0], [5.0, 0.0, 1.0]));
        // Over its top, past the margin.
        assert!(!meets(&wall, [1.0, 4.0, 1.0], [3.0, 4.0, 1.0]));
    }

    /// On an overworld's open floor a path within a rock stands in it: the
    /// floor under it is the rock's own part, and only a path in or out
    /// passes through it.
    /// A link's way runs from its face's center to the spot it leaves
    /// from, across, and on to the far face's center: on open floor a way
    /// whose spots lie just within a rock still enters it from outside.
    #[test]
    fn a_way_into_a_rock_from_outside_meets_it_though_its_spots_are_within() {
        let rock = Solid {
            name: "Obj_FakeRock".into(),
            hash: Some(4),
            ring: vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
            low: 0.0,
            high: 1.5,
        };
        let way = [
            [-2.0, 0.0, 0.0],
            [-0.9, 0.0, 0.0],
            [-0.5, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        assert!(blocks_way(&rock, &way, true));
        let inside = [
            [-0.8, 0.0, 0.0],
            [-0.6, 0.0, 0.0],
            [-0.4, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        assert!(!blocks_way(&rock, &inside, true));
        let past = [
            [-2.0, 0.0, 3.0],
            [-0.5, 0.0, 3.0],
            [0.5, 0.0, 3.0],
            [2.0, 0.0, 3.0],
        ];
        assert!(!blocks_way(&rock, &past, true));
        // A dungeon reads the link's two spots alone, as before.
        let outside_in = [
            [-2.0, 0.0, 0.0],
            [-3.0, 0.0, 0.0],
            [-2.5, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        assert!(!blocks_way(&rock, &outside_in, false));
        assert!(blocks_way(&rock, &way, false));
    }

    /// A fall down a grotto's hole starts on its cover and ends far under
    /// it, both within its footprint: it passes through the cover.
    #[test]
    fn a_fall_from_a_cover_to_under_it_passes_through_it() {
        let cover = Solid {
            name: "Land_FakeCover".into(),
            hash: Some(5),
            ring: vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
            low: 9.8,
            high: 10.2,
        };
        let fall = [
            [0.2, 10.15, 0.1],
            [0.0, 10.15, 0.0],
            [0.0, -50.0, 0.0],
            [0.3, -50.0, 0.2],
        ];
        assert!(blocks_way(&cover, &fall, true));
        let across = [
            [0.2, 10.15, 0.1],
            [0.0, 10.15, 0.0],
            [-0.5, 10.1, 0.0],
            [-0.6, 10.1, 0.2],
        ];
        assert!(!blocks_way(&cover, &across, true));
    }

    /// The Lost Woods' grotto by the shortcuts: the floor round the mouth
    /// lies under the rock, far below its top. A fall from that floor
    /// down the hole still leaves through the rock's bottom.
    #[test]
    fn a_fall_from_the_floor_under_a_rock_passes_through_it() {
        let rock = Solid {
            name: "Obj_FakeRock".into(),
            hash: Some(6),
            ring: vec![[-1.5, -1.5], [1.5, -1.5], [1.5, 1.5], [-1.5, 1.5]],
            low: 9.3,
            high: 13.3,
        };
        let fall = [
            [-1.1, 10.0, 0.0],
            [-1.1, 10.0, -0.1],
            [0.0, -7.0, 0.0],
            [0.5, -7.0, -0.4],
        ];
        assert!(blocks_way(&rock, &fall, true));
    }

    /// The floor round a rock, outside its footprint and within reach of
    /// it, is where Link stands to break it.
    #[test]
    fn the_floor_beside_a_rock_rings_it_outside_its_footprint() {
        let rock = Solid {
            name: "Obj_FakeRock".into(),
            hash: Some(4),
            ring: vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
            low: 0.0,
            high: 1.5,
        };
        let centers = [
            [0.0, 0.0, 0.0],
            [1.5, 0.0, 0.0],
            [0.0, 0.0, -1.8],
            [4.0, 0.0, 0.0],
            [1.5, 5.0, 0.0],
        ];
        assert_eq!(beside(&centers, &[rock], 1.0), [1, 2]);
    }

    /// A Song of Time block that stands blocks a walk through it until the
    /// song clears it; one hidden until the song is in no walk's way but
    /// onto or off its top, or across it where it bridges a gap.
    #[test]
    fn a_hidden_block_needs_the_song_and_a_standing_one_blocks() {
        let block = Solid {
            name: "Obj_FakeSongBlock".into(),
            hash: Some(5),
            ring: vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
            low: 0.0,
            high: 2.5,
        };
        let (west, east) = ([-3.0, 0.0, 0.0], [3.0, 0.0, 0.0]);
        let through = [west, west, east, east];
        assert!(blocks_way(&block, &through, false), "standing, it blocks");
        let top = [0.0, 2.5, 0.0];
        let onto = [west, west, top, top];
        assert!(stands_on(&block, &onto), "hidden, its top needs the song");
        let ledge = [3.0, 2.5, 0.0];
        assert!(stands_on(&block, &[top, top, ledge, ledge]), "and off it");
        assert!(
            !stands_on(&block, &through),
            "hidden on floor, a walk through is free"
        );
        assert!(
            bridged(&block, &through, false),
            "over a gap, its footprint needs the song"
        );
        let (north, south) = ([0.0, 0.0, 3.0], [3.0, 0.0, 3.0]);
        assert!(
            !bridged(&block, &[north, south], false),
            "a way beside it doesn't"
        );
    }

    #[test]
    fn a_path_within_a_rock_stands_in_it_on_open_floor() {
        let rock = Solid {
            name: "Obj_FakeRock".into(),
            hash: Some(4),
            ring: vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
            low: 0.0,
            high: 1.5,
        };
        let (a, b, out) = ([-0.5, 0.0, 0.0], [0.5, 0.0, 0.2], [2.0, 0.0, 0.0]);
        assert!(!blocks(&rock, a, b, true));
        assert!(blocks(&rock, a, b, false), "a dungeon keeps its rules");
        assert!(blocks(&rock, b, out, true));
        assert!(round(
            &rock,
            &[[1.3, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 0.0, 2.0]]
        ));
        assert!(!round(
            &rock,
            &[[1.6, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 0.0, 2.0]]
        ));
        assert!(!round(
            &rock,
            &[[0.0, 3.0, 0.0], [1.0, 3.0, 0.0], [1.0, 3.0, 1.0]]
        ));
    }

    /// A small-key door's lock asks for its door by name; another lock
    /// keeps its kind's word.
    #[test]
    fn a_named_lock_asks_for_its_door() {
        let text = "hash = 1\nname = \"Fake Lock\"\nneeds = \"small-key\"\nsets = \"opens\"\nwhy = \"fake\"";
        let kind: Kind = toml::from_str(text).unwrap();
        let door = kind.needing("lock:5".into(), "fake".into()).unwrap();
        let named = HashMap::from([(7, door)]);
        let mut obstacles = vec![(7, &kind, vec![]), (8, &kind, vec![])];
        name_locks(&mut obstacles, &named);
        assert_eq!(obstacles[0].1.needs, "lock:5");
        assert_eq!(obstacles[1].1.needs, "small-key");
    }
}
