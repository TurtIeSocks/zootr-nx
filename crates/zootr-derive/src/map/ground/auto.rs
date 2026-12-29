//! Draft zones for a whole map at once: each patch of floor a bucket would
//! fill that Link gets to.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, ensure};
use ounce_formats::{murmur3, par_map};
use ounce_romfs::Romfs;
use zootr_game::known::{MapName, actor};
use zootr_logic::rules::Book;
use zootr_logic::rules::kinds::Kind as Derived;
use zootr_logic::rules::rooms::Via;
use zootr_seed::map::shown::State;

use super::paint::CELL;
use super::{Edge, Ground, Holes, Paint};
use crate::map::objects::{Kind, kind_of};
use crate::map::room_links::{Crossing, crossings};
use crate::nav;
use crate::nav::air::{AirBox, air_boxes};
use crate::nav::bounds::rooms_on;
use crate::nav::graph::Graph;
use crate::nav::limits::{Jumps, limits};
use crate::nav::mesh::facing_up;

/// How near the navmesh a square is on it, across and up, in m.
const BESIDE: f32 = 1.0;
const LEVEL: f32 = 1.0;
/// How far off a patch's floor, up or down, a thing on it is, in m, and how
/// far over the bed one in water.
const STANDS: f32 = 2.0;
const DEEP: f32 = 30.0;
/// How far a grotto's mouth is from the ground round its hole, in m.
const MOUTH: f32 = 3.0;
/// How many squares of a patch say whether it's water.
const ASKED: usize = 100;

/// A patch of floor.
#[derive(Clone, Debug)]
pub struct Patch {
    pub squares: Vec<Paint>,
    /// It's water he swims in.
    pub water: bool,
    /// How many things are placed on it: enemies, chests, rocks, ways in.
    pub holds: usize,
}

impl Patch {
    /// How big it is, in m².
    pub fn size(&self) -> f32 {
        self.squares.len() as f32 * CELL * CELL
    }
}

/// How a map is cut into drafts.
pub struct Drafts<'a> {
    pub edge: Edge<'a>,
    /// The part of the map to cut: from (x, z) to (x, z), in m.
    pub within: [[f32; 2]; 2],
    /// Which holes in them are filled.
    pub holes: Holes<'a>,
    /// The share of Link's measured jumps he's counted on to make.
    pub jumps: f32,
    /// Set, the work ends early with an error.
    pub stop: &'a AtomicBool,
}

/// How high over the floor Link's waist is, in m.
const WAIST: f32 = 0.6;

impl AirBox {
    /// Whether it stops Link on foot between `a` and `b`.
    pub(crate) fn stops(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let [low, high] = [a[1].min(b[1]), a[1].max(b[1])].map(|y| y + WAIST);
        self.touch.on_foot
            && self.solid.low <= high
            && self.solid.high >= low
            && self.solid.over([a[0], a[2]], [b[0], b[2]]).is_some()
    }
}

/// Which faces of `graph` Link gets to on `level` from its arrivals, the
/// checks `held` and the map's `marks`, by the ways `open` to him: walking,
/// climbing, swimming, jumping, falling and floating on the Hover Boots. Some
/// rooms have none but a mark: the fountain past Hyrule Castle's garden has no
/// arrival, and its gift isn't placed.
fn reached(
    level: &nav::Level,
    graph: &Graph,
    held: &BTreeSet<u64>,
    marks: &[[f32; 3]],
    open: Vec<Crossing>,
) -> Vec<bool> {
    let mut ways = vec![vec![]; graph.centers.len()];
    for w in open {
        ways[w.from].push(w.to);
    }
    let from = (level.placed.iter())
        .filter(|p| p.name == actor::START_POS.get() || p.hash.is_some_and(|h| held.contains(&h)))
        .map(|p| p.pose.at)
        .chain(marks.iter().copied());
    let mut on = vec![false; ways.len()];
    let mut next: VecDeque<usize> = from.filter_map(|at| Some(graph.locate(at)?.face)).collect();
    while let Some(f) = next.pop_front() {
        if !std::mem::replace(&mut on[f], true) {
            next.extend(ways[f].iter().filter(|to| !on[**to]));
        }
    }
    on
}

/// Which faces of `graph`, a level's with its collision floors from face
/// `first` on, are ledges the navmesh leaves out that Link climbs up to from
/// the navmesh faces he `reached`, or walks or hops on to level with one. Only
/// from a climb: the rest of what the navmesh leaves out is mostly the tops of
/// rocks and roots.
fn ledges(graph: &Graph, first: usize, reached: &[bool], open: &[Crossing]) -> Vec<bool> {
    let mut on = vec![false; graph.centers.len()];
    on[..first].copy_from_slice(reached);
    let onto = |w: &Crossing| {
        let rise = w.land[1] - w.leave[1];
        match w.via {
            Via::Climb if w.by.is_some() => rise > LEVEL,
            _ => w.from >= first && (w.via == Via::Walk || rise.abs() < LEVEL),
        }
    };
    let mut ways = vec![vec![]; on.len()];
    for w in open.iter().filter(|w| w.to >= first && onto(w)) {
        ways[w.from].push(w.to);
    }
    let mut next: VecDeque<usize> = (0..first).filter(|f| on[*f]).collect();
    while let Some(f) = next.pop_front() {
        for &to in &ways[f] {
            if !std::mem::replace(&mut on[to], true) {
                next.push_back(to);
            }
        }
    }
    on
}

/// Whether an object of kind `kind` says Link goes where it is: a tree or a
/// wall stands on scenery too.
fn tells(kind: Kind) -> bool {
    !matches!(kind, Kind::Wall | Kind::Tree | Kind::Climb | Kind::Other)
}

impl Ground {
    /// Each way Link has across `graph` in `state` that no wall, ground or
    /// `air` stops: walking, climbing, swimming, jumping, falling and floating
    /// on the Hover Boots.
    pub(super) fn open_ways(
        &self,
        graph: &Graph,
        air: &[AirBox],
        jumps: &Jumps,
        state: &(impl State + Sync),
    ) -> Vec<Crossing> {
        let floats = graph
            .floats(jumps)
            .into_iter()
            .map(Crossing::hop(Via::Hover));
        let ways = crossings(graph, jumps).into_iter().chain(floats).collect();
        self.unblocked(graph, air, ways, state)
    }

    /// Those of `ways` no invisible wall of `air` stops and no ground lies
    /// over in `state`.
    pub(super) fn unblocked(
        &self,
        graph: &Graph,
        air: &[AirBox],
        ways: Vec<Crossing>,
        state: &(impl State + Sync),
    ) -> Vec<Crossing> {
        let open = par_map(&ways, |w| {
            let [from, to] = [w.from, w.to].map(|f| graph.centers[f]);
            let path = match w.leave == w.land {
                true => vec![from, w.leave, to],
                false => vec![w.leave, w.land],
            };
            let falls = matches!(w.via, Via::Drop | Via::Jump | Via::Hover);
            !(path.windows(2))
                .any(|p| air.iter().any(|w| w.stops(p[0], p[1])) || graph.walled(p[0], p[1]))
                && !(falls && self.lands_over(w.leave[1], [w.land, to], state))
        });
        (ways.into_iter().zip(open))
            .filter_map(|(w, open)| open.then_some(w))
            .collect()
    }

    /// Whether ground lies over both `spots` that Link falls to from height
    /// `top`: he lands on that. Over one alone it's the ledge he leaves.
    fn lands_over(&self, top: f32, spots: [[f32; 3]; 2], state: &impl State) -> bool {
        spots.into_iter().all(|[x, y, z]| {
            (self.mesh.column(x, z).into_iter()).any(|(over, i, piece)| {
                (y + self.room..top + LEVEL).contains(&over)
                    && piece.kind != super::Kind::Unseen
                    && facing_up(&self.mesh.triangle(i))
                    && state.there(piece.placed, piece.presence.as_ref())
            })
        })
    }

    /// `map`'s patches cut as `drafts` says in `state`, the largest first.
    /// Link gets to all of each.
    pub fn drafts(
        &self,
        romfs: &Romfs,
        map: &MapName,
        drafts: &Drafts,
        state: &(impl State + Sync),
    ) -> Result<Vec<Patch>> {
        let stopped = || drafts.stop.load(Ordering::Relaxed);
        // Each takes seconds on a big map, the first time.
        let level = nav::kept::bare(romfs, map)?;
        ensure!(!stopped(), "stopped");
        let graph = level.graph();
        ensure!(!stopped(), "stopped");
        let air = air_boxes(romfs, &level.placed)?;
        let book = Book::load()?;
        let held: BTreeSet<u64> = (rooms_on(&book, map).iter())
            .flat_map(|r| r.file.check.iter().map(|c| c.hash))
            .collect();
        let derived: HashMap<u32, &Derived> = book.kinds.iter().map(|k| (k.hash, k)).collect();
        // By name alone: `objects` works out the map's floor zones too, which
        // took most of the time and 5 GB on Zora River.
        let objects: Vec<[f32; 3]> = (level.placed.iter())
            .filter(|p| {
                let kind = kind_of(&p.name, derived.get(&murmur3(&p.name)).copied());
                p.name == actor::START_POS.get() || kind.is_some_and(tells)
            })
            .map(|p| p.pose.at)
            .collect();
        let marks = drafts.holes.things;
        // Most marks are an object's, which counts already.
        let alone = marks
            .iter()
            .filter(|m| (objects.iter()).all(|o| (0..3).any(|i| (o[i] - m[i]).abs() > BESIDE)));
        let mouths = (level.placed.iter())
            .filter(|p| p.name == **actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE)
            .map(|p| (p.pose.at, MOUTH));
        // Each with how far from it the ground it's on may be.
        let things: Vec<([f32; 3], f32)> = (objects.iter().chain(alone))
            .map(|at| (*at, BESIDE))
            .chain(mouths)
            .collect();
        let jumps = limits().measured(drafts.jumps);
        let open = self.open_ways(&graph, &air, &jumps, state);
        let reached = reached(&level, &graph, &held, marks, open);
        ensure!(!stopped(), "stopped");
        let floored = nav::kept::floored_off(romfs, map, level.child)?;
        let whole = floored.graph();
        let first = floored.floors.unwrap_or(whole.centers.len());
        ensure!(
            first == reached.len(),
            "{map}: its floors aren't after its navmesh"
        );
        let onto = crossings(&whole, &jumps)
            .into_iter()
            .filter(|w| w.to >= first);
        let onto = self.unblocked(&whole, &air, onto.collect(), state);
        let reached = ledges(&whole, first, &reached, &onto);
        let on = |[x, y, z]: [f32; 3]| {
            whole
                .locate_where([x, y, z], |f| reached[f])
                .is_some_and(|s| {
                    (s.at[0] - x).hypot(s.at[2] - z) < BESIDE && (s.at[1] - y).abs() < LEVEL
                })
        };
        // Afloat, he's on the surface.
        let afloat = |[x, y, z]: [f32; 3]| {
            let deep = self.over([x, y, z], state).first()?.deep;
            (deep >= graph.float).then_some([x, y + deep - graph.float, z])
        };
        let keep = |at| on(at) || afloat(at).is_some_and(on);
        ensure!(!stopped(), "stopped");
        let made = self.patches(drafts.within, &drafts.edge, keep, state, drafts.stop);
        ensure!(!stopped(), "stopped");
        let made = par_map(&made, |squares| {
            let some = squares.iter().step_by(1 + squares.len() / ASKED);
            let wet = some.clone().filter(|p| afloat(p.at).is_some()).count();
            let water = wet * 2 > some.count();
            // What swims or floats is anywhere over the bed.
            let up = if water { DEEP } else { STANDS };
            let holds = |([x, y, z], beside): &([f32; 3], f32)| {
                (squares.iter()).any(|p| {
                    (p.at[0] - x).abs() < *beside
                        && (p.at[2] - z).abs() < *beside
                        && (-STANDS..up).contains(&(y - p.at[1]))
                })
            };
            Patch {
                water,
                holds: things.iter().filter(|t| holds(t)).count(),
                squares: squares.clone(),
            }
        });
        Ok(self.mended(made, drafts.edge.zones, &drafts.holes, state))
    }
}

#[cfg(test)]
mod tests {
    use zootr_seed::map::shown::Shown;

    use zootr_game::world::Presence;

    use super::super::Wet;
    use super::super::tests::{ground, slab};
    use super::*;
    use crate::nav::water::float;

    /// Zora's River's cliffs have floor of their own inside, under the ground
    /// they're sunk into.
    #[test]
    fn a_fall_stops_at_the_first_ground() {
        let made = ground(
            vec![slab("inside", 100.0, None), slab("ground", 104.0, None)],
            vec![],
        );
        let state = |_: Option<&Presence>| true;
        let [under, out] = [[4.0, 100.0, 3.0], [12.0, 100.0, 3.0]];
        assert!(made.lands_over(104.5, [under, under], &state));
        assert!(
            !made.lands_over(104.5, [under, out], &state),
            "off its edge"
        );
        assert!(
            !made.lands_over(101.0, [under, under], &state),
            "from under it"
        );
    }

    /// Nothing on the castle's map says Link gets to the fountain past the
    /// garden but the gift's own mark.
    #[test]
    fn a_room_with_only_a_mark_is_drafted_from_it() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let castle = zootr_game::known::map::HYRULE_CASTLE;
        let ground = Ground::of(&romfs, castle, None).unwrap();
        let state = Shown::new_file(true);
        let gift = [118.5, 108.8, -76.8];
        let drafted = |things: &[[f32; 3]]| {
            let drafts = Drafts {
                edge: Edge {
                    step: 0.5,
                    wet: Wet::Swum(float(true)),
                    zones: &[],
                    area: &|_| None,
                },
                within: [[73.0, -96.0], [139.0, -59.0]],
                holes: Holes {
                    under: 20.0,
                    things,
                    float: float(true),
                },
                jumps: 1.0,
                stop: &AtomicBool::new(false),
            };
            ground.drafts(&romfs, castle, &drafts, &state).unwrap()
        };
        // Under it, or by it: other ground of the map lies over the room.
        let at_gift = |p: &&Patch| {
            (p.squares.iter()).any(|s| (0..3).all(|i| (s.at[i] - gift[i]).abs() <= BESIDE))
        };
        assert!(!drafted(&[]).iter().any(|p| at_gift(&p)));
        let made = drafted(&[gift]);
        let on = made.iter().find(at_gift).unwrap();
        assert!(on.holds > 0 && on.size() > 20.0, "{}", on.size());
    }

    /// Two of Zora's River's islands: a ledge 3 m from the grottos' cliff, and
    /// a pillar further from it and 3 m lower. Link jumps to both.
    #[test]
    fn an_island_is_drafted_when_link_is_counted_on_to_jump_that_far() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let river = zootr_game::known::map::ZORA_RIVER_CHILD;
        let ground = Ground::of(&romfs, river, None).unwrap();
        let state = Shown::new_file(true);
        let drafted = |jumps: f32| {
            let drafts = Drafts {
                edge: Edge {
                    step: 0.5,
                    wet: Wet::Swum(float(true)),
                    zones: &[],
                    area: &|_| None,
                },
                within: [[-40.0, -45.0], [20.0, 22.0]],
                holes: Holes {
                    under: 20.0,
                    things: &[],
                    float: float(true),
                },
                jumps,
                stop: &AtomicBool::new(false),
            };
            ground.drafts(&romfs, river, &drafts, &state).unwrap()
        };
        // How big the draft at `at` is, and how much is on it.
        let there = |made: &[Patch], at: [f32; 3]| {
            let on = |p: &&Patch| {
                (p.squares.iter()).any(|s| (0..3).all(|i| (s.at[i] - at[i]).abs() <= BESIDE))
            };
            made.iter().find(on).map(|p| (p.size(), p.holds))
        };
        let [ledge, pillar] = [[-21.5, 115.2, 12.0], [7.0, 108.4, -36.0]];
        let made = drafted(1.0);
        for at in [ledge, pillar] {
            let (m2, holds) = there(&made, at).unwrap();
            assert!(m2 > 10.0, "{at:?}: {m2}");
            // The ledge's open grotto is on it, the pillar is bare.
            assert_eq!(holds > 0, at == ledge);
        }
        assert_eq!(there(&drafted(0.4), pillar), None);
    }

    /// The Deku Tree's first vines go up to a ledge the navmesh leaves out,
    /// and a hop on from it is another.
    #[test]
    fn a_ledge_at_a_climbs_top_is_drafted() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let tree = zootr_game::known::map::INSIDE_THE_DEKU_TREE;
        let ground = Ground::of(&romfs, tree, None).unwrap();
        let drafts = Drafts {
            edge: Edge {
                step: 0.5,
                wet: Wet::Swum(float(true)),
                zones: &[],
                area: &|_| None,
            },
            within: [[-8.0, -13.0], [6.0, -5.0]],
            holes: Holes {
                under: 20.0,
                things: &[],
                float: float(true),
            },
            jumps: 1.0,
            stop: &AtomicBool::new(false),
        };
        let made = ground
            .drafts(&romfs, tree, &drafts, &Shown::new_file(true))
            .unwrap();
        for at in [[-1.5, 107.0, -8.4], [3.2, 107.1, -8.2]] {
            let on = |p: &&Patch| {
                (p.squares.iter()).any(|s| (0..3).all(|i| (s.at[i] - at[i]).abs() <= 0.5))
            };
            let m2 = made.iter().find(on).map(Patch::size);
            assert!(m2.is_some_and(|m2| m2 > 10.0), "{at:?}: {m2:?}");
        }
    }
}
