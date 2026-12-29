//! The ways between a map's zones, for links drafted between them: from
//! where each zone's spot is to where each other's is, by the easiest way
//! there, with what it asks of Link.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, ensure};
use ounce_formats::par_map;
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;
use zootr_game::known::MapName;
use zootr_logic::lang::{Expr, parse};
use zootr_logic::rules::rooms::{Part, RoomFile, Via, part_of};
use zootr_logic::rules::{ALWAYS, Book};
use zootr_logic::shape::{Corners, Rings, encloses};
use zootr_seed::map::shown::State;

mod asks;
mod carry;
mod dive;
mod ride;

use self::asks::{Ask, afloat, asked, glided, hops};
use super::{Ground, Level, Zone};
use crate::derive::rooms::area_floor;
use crate::map::room_links::{Crossing, arcs};
use crate::nav::air::{AirBox, air_boxes};
use crate::nav::graph::{Cross, Graph};
use crate::nav::limits::{Jumps, limits};
use crate::nav::water::{SHEET, float};

/// How much wider than it is a gap may read on the navmesh, in m: it stops
/// short of each ledge.
const SHORT: f32 = 1.5;
/// How far apart the spots a gap is measured at are, in m.
const EVERY: f32 = 0.1;
/// How far a ledge may slope from where Link leaves it and still be under
/// him, in m.
const SLOPES: f32 = 0.5;
/// A fall of more than this, in m, is a drop.
const DROP: f32 = 0.5;
/// How far off a zone's height the floor in it may be, in m.
const OFF: f32 = 4.0;
/// Floor no further than this off a zone's height, in m, is its own. Further,
/// it's the zone's it runs on from, if one does: a ledge over a zone's edge.
const LEVEL: f32 = 1.0;

/// How far past its outline a climb's end is still a zone's, in m.
const LIP: f32 = 2.0;
/// How far past its outline a zone's floor runs on, in m, where no zone has
/// it.
const ROUND: f32 = 3.0;
/// How far under another floor, in m, one is hidden by it.
const UNDER: f32 = 5.0;
/// How many hops from one piece of floor to another are measured.
const HOPS: usize = 30;
/// How big a piece of a zone's floor is one of its own, as a share of its
/// biggest.
const PIECE: f32 = 0.1;

/// A zone, and the spot it's gone to and from.
pub struct Place {
    pub zone: Zone,
    pub at: [f32; 3],
    /// The exits in it, each by its spot's key.
    pub exits: Vec<u32>,
}

impl Place {
    /// Zone `part` of `room`, none where it has no outline.
    pub fn of(room: &RoomFile, part: &Part) -> Option<Self> {
        let exits = room.exit.iter().filter(|e| part_of(e.part) == part.key);
        let level = match Corners::of(&part.outline, &part.heights) {
            Some(corners) => Level::Corners(corners),
            None => Level::Near(part.at.0[1]),
        };
        (!part.outline.is_empty()).then(|| Self {
            zone: (part.outline.clone(), level),
            at: part.at.0,
            exits: exits.map(|e| e.hash).collect(),
        })
    }
}

/// What ways are looked for between.
pub struct Search<'a> {
    /// The logic, whose rules clear the obstacles.
    pub book: &'a Book,
    pub places: &'a [Place],
    /// How much of his longest jumps Link is counted on to make.
    pub jumps: f32,
    pub stop: &'a AtomicBool,
}

/// The easiest way from a zone to another.
#[derive(Clone, Debug)]
pub struct Way {
    pub from: usize,
    pub to: usize,
    pub via: Via,
    /// Where it leaves the one and lands in the other.
    pub leave: [f32; 3],
    pub land: [f32; 3],
    /// How far it is across, for a jump or a float.
    pub far: f32,
    /// The rule: what this way asks, or another that asks something else.
    pub needs: String,
    /// The obstacles in this way.
    pub past: Vec<Past>,
}

/// An obstacle in a way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    /// Its placement.
    pub hash: u64,
    /// Its kind's name.
    pub name: String,
    /// Whether what stops Link is an invisible wall that goes with it.
    pub wall: bool,
}

/// One step of a way: from a face to another, by a crossing.
struct Step {
    crossing: Crossing,
    asks: Vec<Ask>,
    /// How far it is across, for a jump or a float.
    far: f32,
}

impl Step {
    /// Its kind: a gap he needn't float over is jumped, and one there isn't
    /// is walked.
    fn via(&self) -> Via {
        let c = &self.crossing;
        match c.via {
            Via::Ride => Via::Ride,
            _ if (self.asks.iter()).any(|a| matches!(a, Ask::Hover | Ask::Glide)) => Via::Hover,
            _ if self.asks.contains(&Ask::Jump) => Via::Jump,
            Via::Jump | Via::Hover if c.leave[1] - c.land[1] > DROP => Via::Drop,
            Via::Jump | Via::Hover => Via::Walk,
            via => via,
        }
    }
}

/// The kind of a way that gets into its zone by `via` and `asks` all this.
fn kind(via: Via, asks: &BTreeSet<Ask>) -> Via {
    let any = |of: fn(&Ask) -> bool| asks.iter().any(of);
    match via {
        _ if any(|a| matches!(a, Ask::Ride(_))) => Via::Ride,
        _ if any(|a| matches!(a, Ask::Silver | Ask::Gold)) => Via::Dive,
        Via::Walk if asks.contains(&Ask::Swim) => Via::Swim,
        via => via,
    }
}

/// The way found to a face: what it cost, the last step and the one into
/// its zone, and what all of it asks.
#[derive(Clone)]
struct Got {
    cost: u64,
    into: Option<usize>,
    asks: BTreeSet<Ask>,
}

impl Ground {
    /// The easiest way from each of `search`'s places straight to each other
    /// one on `map` in `state`. It fails once told to stop.
    pub fn ways(
        &self,
        romfs: &Romfs,
        map: &MapName,
        search: &Search,
        state: &(impl State + Sync),
    ) -> Result<Vec<Way>> {
        let places = search.places;
        let going = || {
            ensure!(!search.stop.load(Ordering::Relaxed), "stopped");
            Ok(())
        };
        let floor = area_floor(romfs, map, search.book)?;
        going()?;
        let graph = floor.level.graph();
        let index: HashMap<u64, usize> = (floor.obstacles.iter().enumerate())
            .map(|(i, (h, ..))| (*h, i))
            .collect();
        // An invisible wall a graph takes away with an obstacle asks for it.
        let gate: HashMap<u64, usize> = (floor.map.grouped().into_iter())
            .filter_map(|g| Some((g.iter().find_map(|h| index.get(h).copied())?, g)))
            .flat_map(|(i, g)| g.into_iter().map(move |h| (h, i)))
            .collect();
        let gated = |w: &AirBox| gate.get(&floor.level.placed[w.placed].hash?).copied();
        let (gates, air): (Vec<_>, Vec<_>) =
            (air_boxes(romfs, &floor.level.placed)?.into_iter()).partition(|w| gated(w).is_some());
        let first = floor.level.floors.unwrap_or(usize::MAX);
        let (own, mut of) = faces_of(&graph, places, first);
        let jumps = limits().measured(search.jumps);
        let found = self.open_ways(&graph, &air, &jumps.padded(SHORT), state);
        going()?;
        lips(places, &found, &mut of);
        // Beds the navmesh leaves out, after its faces: only a walk along the
        // bottom knows them.
        let shut = floor.obstacles.iter().flat_map(|(_, _, solids)| solids);
        let shut: Vec<_> = shut.cloned().collect();
        let level = floor.level.with_beds(romfs, &shut)?;
        let (own_faces, dry, graph) = (of.len(), graph, level.graph());
        of.extend(faces_of(&graph, places, first).1.drain(own_faces..));
        let sunken = arcs(&graph)
            .into_iter()
            .filter(|c| c.from.max(c.to) >= own_faces)
            .collect();
        let sunken = self.unblocked(&graph, &air, sunken, state);
        going()?;
        let bottoms = graph.bottoms();
        let (mut beds, more): (Vec<_>, Vec<_>) =
            (self.beds(&graph, &bottoms, state).into_iter()).partition(|b| b.face < own_faces);
        dive::surfaces(&beds, &mut of);
        // The ground's waters: the navmesh knows none of a river's that is
        // built into its terrain.
        let floats = float(floor.level.child) - SHEET;
        let mut deep: Vec<bool> = (0..of.len())
            .map(|f| {
                let over = || self.over(graph.centers[f], state);
                !bottoms[f] && of[f].is_some() && over().iter().any(|w| w.deep >= floats)
            })
            .collect();
        beds.iter()
            .for_each(|b| deep[b.over] = of[b.over].is_some());
        // What the navmesh leaves out runs on under the rim he wades on.
        beds.extend(more.into_iter().filter(|b| deep[b.over]));
        let reach = match floor.level.child {
            true => &limits().child,
            false => &limits().adult,
        };
        going()?;
        // He pulls himself up a ledge the mesh only lets him down from.
        let own_up = |from: usize| match bottoms[from] {
            true => reach.sunk_step_up.value,
            false => reach.step_up.value,
        };
        let jumped = jumps.padded(SHORT).level();
        let up = found
            .iter()
            .filter_map(|c| c.up(own_up(c.to) + SLOPES, jumped));
        let up: Vec<Crossing> = up.collect();
        let all: Vec<Crossing> = (found.into_iter().chain(up).chain(sunken))
            .filter(|c| of[c.from].is_some() && of[c.to].is_some())
            .collect();
        type Asked = fn(&Crossing, f32, &Jumps) -> Option<Vec<Ask>>;
        let read = |all: Vec<Crossing>, asked: Asked| -> Vec<Step> {
            let read = par_map(&all, |c| {
                let far = match c.via {
                    Via::Jump | Via::Hover | Via::Climb if c.by.is_none() => self.gap(c, state),
                    _ => 0.0,
                };
                let mut asks = asked(c, far, &jumps)?;
                let path = [graph.centers[c.from], c.leave, c.land, graph.centers[c.to]];
                let legs = || path.windows(2);
                // The mesh keeps his body's room off a wall. Floor read off
                // the collision doesn't, and runs on under a slab stood on it,
                // as does a gap that's none.
                let made = c.from >= first && c.to >= first && c.via == Via::Walk;
                let none = (hops(c) || c.pulls()) && asks.is_empty();
                if (made || none) && legs().any(|l| graph.squeezed(l[0], l[1])) {
                    return None;
                }
                if deep[c.from] && (hops(c) || c.pulls()) {
                    let at = graph.centers[c.from];
                    let top = at[1] + self.over(at, state).first().map_or(0.0, |w| w.deep);
                    asks = afloat(c, far, top + reach.climb_out.value, asks)?;
                } else if c.pulls() {
                    let on = c.onward();
                    let rise = self.rise(c, on, state);
                    // A lip with a wall right behind it is nowhere to stand.
                    if rise > own_up(c.from) || graph.squeezed(c.land, on) {
                        return None;
                    }
                }
                let [from, to] = [c.from, c.to].map(|f| bottoms[f]);
                if from || to {
                    // Between a bed and the surface over it he dives, and
                    // nothing's jumped from one.
                    let leaps = from && asks.iter().any(|a| *a != Ask::Crawl);
                    if leaps || deep[c.from] || deep[c.to] {
                        return None;
                    }
                    asks.push(Ask::Bed);
                }
                if deep[c.to] || deep[c.from] {
                    asks.push(Ask::Swim);
                }
                let mut past = floor.on_way(&path);
                // He falls into the gap behind it, open or not.
                past.retain(|(_, k)| !k.bridges || c.via != Via::Drop);
                if past.iter().any(|(_, k)| k.bridges) {
                    asks.retain(|a| !matches!(a, Ask::Jump | Ask::Hover | Ask::Glide));
                }
                asks.extend(past.iter().map(|(h, _)| Ask::Clear(index[h])));
                let shut = |w: &&AirBox| legs().any(|l| w.stops(l[0], l[1]));
                asks.extend(gates.iter().filter(shut).filter_map(gated).map(Ask::Wall));
                Some((asks, far))
            });
            (all.into_iter().zip(read))
                .filter_map(|(crossing, read)| {
                    let (asks, far) = read?;
                    Some(Step {
                        crossing,
                        asks,
                        far,
                    })
                })
                .collect()
        };
        let (hops, walks): (Vec<_>, Vec<_>) = (all.into_iter()).partition(|c| hops(c) || c.pulls());
        let mut steps = read(walks, asked);
        // The pieces of floor he walks all over, or of water he swims all
        // over, within one zone.
        let mut pieces = Pieces::new(of.len());
        for s in &steps {
            let c = &s.crossing;
            let swum = deep[c.from] && deep[c.to] && s.asks.iter().all(|a| *a == Ask::Swim);
            let bed = bottoms[c.from] && bottoms[c.to] && s.asks == [Ask::Bed];
            let all_over = c.via == Via::Walk && (s.asks.is_empty() || swum || bed);
            if all_over && of[c.from] == of[c.to] {
                pieces.join(c.from, c.to);
            }
        }
        let piece: Vec<usize> = (0..of.len()).map(|f| pieces.of(f)).collect();
        going()?;
        steps.extend(read(nearest(hops, &piece), asked));
        steps.extend(dive::sinks(&steps, &beds));
        steps.extend(dive::rises(&steps, &beds, reach.sunk_step_up.value));
        steps.extend(dive::dived(&beds));
        let on = |f: usize| of[f].is_some() && !bottoms[f];
        let (beans, rides) =
            ride::rides((romfs, map, search.book), &floor.level, &dry, &jumps, on)?;
        for s in rides {
            let open = self.unblocked(&dry, &air, vec![s.crossing], state).pop();
            let Some(c) = open else { continue };
            let past = floor.on_way(&[c.leave, c.land]);
            let past = past.iter().map(|(h, _)| Ask::Clear(index[h]));
            let swims = deep[c.to].then_some(Ask::Swim);
            steps.push(Step {
                asks: s.asks.into_iter().chain(past).chain(swims).collect(),
                crossing: c,
                far: s.far,
            });
        }
        going()?;
        let mut out = vec![vec![]; of.len()];
        let index_from = |steps: &[Step], first: usize, out: &mut [Vec<usize>]| {
            for (i, s) in steps.iter().enumerate().skip(first) {
                out[s.crossing.from].push(i);
            }
        };
        index_from(&steps, 0, &mut out);
        // On from where a Cucco takes him, he has it still.
        let mut had = vec![false; of.len()];
        let mut next = match floor.level.child {
            true => carry::cuccos(&dry, &floor.level.placed, state),
            false => vec![],
        };
        loop {
            let new = carry::on(&steps, &out, &mut had, std::mem::take(&mut next));
            if new.is_empty() {
                break;
            }
            going()?;
            let mut from = vec![false; of.len()];
            new.into_iter().for_each(|f| from[f] = true);
            let glides = dry.glides(&jumps.padded(SHORT), &from);
            let glides = glides.into_iter().map(Crossing::hop(Via::Hover)).collect();
            let mut glides = self.unblocked(&graph, &air, glides, state);
            glides.retain(|c| of[c.from].is_some() && of[c.to].is_some());
            let glides = read(nearest(glides, &piece), glided);
            next = (glides.iter())
                .filter(|s| s.asks == [Ask::Glide])
                .map(|s| s.crossing.to)
                .collect();
            let first = steps.len();
            steps.extend(glides);
            index_from(&steps, first, &mut out);
        }
        let sunk = self.sunk(romfs, map, &floor.level, places, state)?;
        let mains: Vec<Vec<usize>> = (places.iter().enumerate())
            .map(|(i, p)| {
                let wet = (&deep[..], &bottoms[..], sunk[i]);
                mains(&graph, &own, &piece, wet, i, p, first)
            })
            .collect();
        let rule = |ask: Ask| match ask {
            Ask::Swim => parse("swim"),
            Ask::Crawl => parse("child"),
            Ask::Jump => parse("hover-jump"),
            Ask::Hover => parse("hover-boots"),
            Ask::Glide => parse("cucco-hover"),
            Ask::Silver => parse("silver-scale"),
            Ask::Gold => parse("item:silver-scale*2"),
            Ask::Bed => parse("iron-boots"),
            Ask::Ride(i) => parse(&beans[i].0),
            Ask::Clear(i) | Ask::Wall(i) => parse(&floor.obstacles[i].1.needs),
        };
        let bans: [fn(Ask) -> bool; 7] = [
            |_| false,
            Ask::floats,
            |a| a == Ask::Hover,
            |a| matches!(a, Ask::Jump | Ask::Hover),
            |a| matches!(a, Ask::Jump | Ask::Hover | Ask::Glide | Ask::Ride(_)),
            |a| a.breaks().is_some(),
            |a| a.breaks().is_some() || a.floats(),
        ];
        let from: Vec<usize> = (0..places.len()).collect();
        let found = par_map(&from, |&a| -> Result<Vec<Way>> {
            let runs = bans.map(|ban| spread(&steps, &out, &of, &mains[a], ban));
            let mut ways = vec![];
            for b in (0..places.len()).filter(|b| *b != a) {
                let got = |run: &[Option<Got>]| {
                    let there = mains[b].iter().filter_map(|f| run[*f].clone());
                    there.min_by_key(|g| g.cost)
                };
                let got: Vec<Option<Got>> = runs.iter().map(|r| got(r)).collect();
                let Some(best) = &got[0] else { continue };
                let Some(into) = best.into else { continue };
                let mut sets: Vec<&BTreeSet<Ask>> = vec![];
                for got in got.iter().flatten() {
                    let met = |by: &BTreeSet<Ask>, all: &BTreeSet<Ask>| {
                        (all.iter()).all(|x| by.iter().any(|y| y.does(*x)))
                    };
                    if !sets.iter().any(|s| met(&got.asks, s)) {
                        sets.retain(|s| !met(s, &got.asks));
                        sets.push(&got.asks);
                    }
                }
                let either = (sets.iter())
                    .map(|s| {
                        let more = |a: &&Ask| !s.iter().any(|b| b.does(**a) && !a.does(*b));
                        let asks = s.iter().filter(more).map(|a| rule(*a));
                        Ok(Expr::All(asks.collect::<Result<_>>()?))
                    })
                    .collect::<Result<Vec<_>>>()?;
                let free = sets.iter().any(|s| s.is_empty());
                let needs = (!free).then(|| Expr::Any(either).simplified()).flatten();
                let step = &steps[into];
                // A leaf is got on by its soil, wherever he gets off it.
                let soil = best.asks.iter().find_map(|a| match a {
                    Ask::Ride(i) => Some(beans[*i].1),
                    _ => None,
                });
                ways.push(Way {
                    from: a,
                    to: b,
                    via: kind(step.via(), &best.asks),
                    leave: soil.unwrap_or(step.crossing.leave),
                    land: step.crossing.land,
                    far: step.far,
                    needs: needs.map_or_else(|| ALWAYS.to_owned(), |n| n.to_string()),
                    past: (best.asks.iter())
                        .filter_map(|a| {
                            let (hash, kind, _) = &floor.obstacles[a.breaks()?];
                            Some(Past {
                                hash: *hash,
                                name: kind.name.clone(),
                                wall: matches!(a, Ask::Wall(_)),
                            })
                        })
                        .collect(),
                });
            }
            Ok(ways)
        });
        Ok((found.into_iter().collect::<Result<Vec<_>>>()?).concat())
    }

    /// How far up the ledge `c` pulls him onto is, by the ground there: the
    /// mesh lies up to half a metre off it. The ledges he was measured on are
    /// flat, so one that slopes up from its edge is as high as `on` it, where
    /// he'd stand.
    fn rise(&self, c: &Crossing, on: [f32; 3], state: &impl State) -> f32 {
        let [low, edge, top] = [c.leave, c.land, on].map(|at| self.under_foot(at, state));
        edge.max(top) - low
    }

    /// How high the ground he stands on at `at` is, or `at` itself where
    /// there's none within [`LEVEL`].
    fn under_foot(&self, [x, y, z]: [f32; 3], state: &impl State) -> f32 {
        let floors = self.floors_when(x, z, state);
        (floors.iter().map(|f| f.y))
            .filter(|f| (f - y).abs() <= LEVEL)
            .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
            .unwrap_or(y)
    }

    /// How wide the gap `c` crosses is, in m, from the end of the floor he
    /// leaves to the start of what he lands on: the navmesh stops short of
    /// both.
    fn gap(&self, c: &Crossing, state: &impl State) -> f32 {
        let (a, b) = (c.leave, c.land);
        let far = flat(a, b);
        let count = (far / EVERY).ceil().max(1.0) as usize;
        let on = |i: usize, y: f32| {
            let t = i as f32 / count as f32;
            let [x, z] = [0, 2].map(|k| a[k] + (b[k] - a[k]) * t);
            let floors = self.floors_when(x, z, state);
            floors.iter().any(|f| (f.y - y).abs() <= SLOPES)
        };
        let ends = |mut spots: Box<dyn Iterator<Item = usize>>, y: f32| {
            // The mesh may hang a little off the floor at its very border.
            let mut last = spots.next().unwrap_or(0);
            for i in spots {
                if !on(i, y) {
                    break;
                }
                last = i;
            }
            last
        };
        let left = ends(Box::new(0..=count), a[1]);
        let lands = ends(Box::new((0..=count).rev()), b[1]);
        lands.saturating_sub(left) as f32 * far / count as f32
    }
}

/// The place each face of `graph` is in: the one whose outline has it, at
/// its height where that's known. Then the same with the faces a walk of
/// [`ROUND`] m from one gets to, where the outlines leave a strip between, or
/// one's edge lies over another's.
fn faces_of(
    graph: &Graph,
    places: &[Place],
    first: usize,
) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
    // A zone that doesn't say how high it is has no floor under another: a
    // grotto lies under the map.
    let under = |f: usize| {
        let [x, y, z] = graph.centers[f];
        let mut over = graph.faces_over(x, z).filter(|g| *g < first && *g != f);
        over.any(|g| (graph.mesh.height_on(g, x, z)).is_some_and(|h| h > y + UNDER))
    };
    let off = |p: &Place, [x, y, z]: [f32; 3]| match &p.zone.1 {
        level @ Level::Corners(_) => (level.middle([x, z]) - y).abs(),
        _ => OFF,
    };
    let faces: Vec<usize> = (0..graph.centers.len()).collect();
    let held: Vec<Option<(f32, usize)>> = par_map(&faces, |&f| {
        let at = graph.centers[f];
        (places.iter().enumerate())
            .filter(|(_, p)| encloses(&p.zone.0, [at[0], at[2]]))
            .filter(|(_, p)| matches!(p.zone.1, Level::Corners(_)) || !under(f))
            .map(|(i, p)| (off(p, at), i))
            .filter(|(off, _)| *off <= OFF)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    });
    let level = |(off, i): (f32, usize)| {
        (off <= LEVEL || !matches!(places[i].zone.1, Level::Corners(_))).then_some(i)
    };
    let mut of: Vec<Option<usize>> = held.iter().map(|h| h.and_then(level)).collect();
    run_on(graph, &mut of);
    let own: Vec<Option<usize>> = (held.iter().zip(&of))
        .map(|(h, of)| h.map(|(_, i)| i).filter(|i| of.is_none_or(|of| of == *i)))
        .collect();
    of.iter_mut()
        .zip(&own)
        .for_each(|(of, own)| *of = of.or(*own));
    run_on(graph, &mut of);
    (own, of)
}

/// Gives each end of a climb among `found` that's in no place the nearest
/// one level with it, no further than [`LIP`] off: outlines stop short of the
/// lip a ladder or ivy ends on.
fn lips(places: &[Place], found: &[Crossing], of: &mut [Option<usize>]) {
    let climbs = (found.iter()).filter(|c| c.via == Via::Climb && c.by.is_some());
    for (f, [x, y, z]) in climbs.flat_map(|c| [(c.from, c.leave), (c.to, c.land)]) {
        if of[f].is_some() {
            continue;
        }
        let off = |p: &Place| {
            let at = nearest_on(&p.zone.0, [x, z])?;
            let level = (p.zone.1.middle(at) - y).abs() <= LEVEL;
            let off = (at[0] - x).hypot(at[1] - z);
            (level && off <= LIP).then_some(off)
        };
        of[f] = (places.iter().enumerate())
            .filter_map(|(i, p)| Some((off(p)?, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i);
    }
}

/// The spot of `rings`' edges nearest `p`, or `p` itself inside them.
fn nearest_on(rings: &Rings, p: [f32; 2]) -> Option<[f32; 2]> {
    if encloses(rings, p) {
        return Some(p);
    }
    let edges = (rings.iter()).flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)));
    let on = edges.map(|(a, b)| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = (d[0] * d[0] + d[1] * d[1]).max(f32::EPSILON);
        let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long).clamp(0.0, 1.0);
        [a[0] + d[0] * t, a[1] + d[1] * t]
    });
    let far = |q: &[f32; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
    on.min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// Gives the faces in no place that a walk of [`ROUND`] m from one gets to
/// the place it's in.
fn run_on(graph: &Graph, of: &mut [Option<usize>]) {
    let mut next: VecDeque<(usize, usize)> = (0..of.len())
        .filter(|&f| of[f].is_some())
        .map(|f| (f, f))
        .collect();
    while let Some((f, from)) = next.pop_front() {
        for arc in &graph.arcs[f] {
            let near = flat(graph.centers[from], graph.centers[arc.to]) <= ROUND;
            if near && matches!(arc.cross, Cross::Edge(_)) && of[arc.to].is_none() {
                of[arc.to] = of[f];
                next.push_back((arc.to, from));
            }
        }
    }
}

/// Faces in groups, each joined to the others.
struct Pieces(Vec<usize>);

impl Pieces {
    fn new(faces: usize) -> Self {
        Self((0..faces).collect())
    }

    fn of(&mut self, mut f: usize) -> usize {
        while self.0[f] != f {
            self.0[f] = self.0[self.0[f]];
            f = self.0[f];
        }
        f
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// The [`HOPS`] shortest of `hops` from each piece of floor to each other,
/// by the piece of each face: one inside a piece he walks.
fn nearest(hops: Vec<Crossing>, piece: &[usize]) -> Vec<Crossing> {
    let mut by: BTreeMap<(usize, usize, bool), Vec<Crossing>> = BTreeMap::new();
    for h in hops {
        let (a, b) = (piece[h.from], piece[h.to]);
        if a != b {
            by.entry((a, b, h.via == Via::Hover)).or_default().push(h);
        }
    }
    let far = |h: &Crossing| flat(h.leave, h.land);
    (by.into_values())
        .flat_map(|mut hops| {
            hops.sort_by(|a, b| far(a).total_cmp(&far(b)));
            hops.truncate(HOPS);
            hops
        })
        .collect()
}

/// How big face `f` of `graph` is from above, in m².
fn area_of(graph: &Graph, f: usize) -> f32 {
    let ring = graph.mesh.ring(f);
    let twice = ring.iter().map(|e| {
        let [a, b] = [e.a, e.b].map(|v| graph.mesh.vertices[v]);
        a[0] * b[2] - b[0] * a[2]
    });
    twice.sum::<f32>().abs() / 2.0
}

/// The faces place `i` is gone to and from: the one at its spot (the
/// highest there for a zone that doesn't say how high it is), and one of
/// each other big piece of its floor, for a zone another's drawn across.
/// The floors made from collision, from face `first` on, are a cliff's top
/// over it as often as not: only for a zone with no others. The rim he wades
/// round deep water is none of it, nor a pool of the land round it. A zone
/// that's `sunk` is gone to on its bed.
fn mains(
    graph: &Graph,
    own: &[Option<usize>],
    piece: &[usize],
    (deep, bottoms, sunk): (&[bool], &[bool], bool),
    i: usize,
    p: &Place,
    first: usize,
) -> Vec<usize> {
    let faces: Vec<usize> = (0..own.len()).filter(|f| own[*f] == Some(i)).collect();
    let known = matches!(p.zone.1, Level::Corners(_));
    let read: Vec<usize> = (faces.iter().copied())
        .filter(|f| known || *f < first)
        .collect();
    let faces = if read.is_empty() { faces } else { read };
    // He floats over a bed.
    let there = (faces.iter().copied()).filter(|f| bottoms[*f] == sunk);
    let there: Vec<usize> = there.collect();
    let faces = if there.is_empty() { faces } else { there };
    let mut size: BTreeMap<usize, (f32, usize)> = BTreeMap::new();
    for &f in &faces {
        let (area, _) = size.entry(piece[f]).or_insert((0.0, f));
        *area += area_of(graph, f);
    }
    let [x, y, z] = p.at;
    let over = (graph.faces_over(x, z).filter(|f| faces.contains(f)))
        .filter_map(|f| Some((f, graph.mesh.height_on(f, x, z)?)))
        .min_by(|a, b| match known {
            true => (a.1 - y).abs().total_cmp(&(b.1 - y).abs()),
            false => b.1.total_cmp(&a.1),
        });
    let near = |f: &usize| flat(graph.centers[*f], p.at);
    let home = (over.map(|(f, _)| f))
        .or_else(|| (faces.iter().copied()).min_by(|a, b| near(a).total_cmp(&near(b))));
    let Some(home) = home else { return vec![] };
    let least = size.values().map(|(a, _)| *a).fold(0.0, f32::max) * PIECE;
    let others = (size.iter())
        .filter(|(p, (area, f))| **p != piece[home] && *area >= least && deep[*f] == deep[home])
        .map(|(_, (_, f))| *f);
    std::iter::once(home).chain(others).collect()
}

/// The easiest way from faces `start` to each face of their own zone, and from
/// there into each other zone and on in it, but what `ban` rules out.
fn spread(
    steps: &[Step],
    out: &[Vec<usize>],
    of: &[Option<usize>],
    start: &[usize],
    ban: fn(Ask) -> bool,
) -> Vec<Option<Got>> {
    let mut best: Vec<Option<Got>> = vec![None; of.len()];
    for &f in start {
        best[f] = Some(Got {
            cost: 0,
            into: None,
            asks: BTreeSet::new(),
        });
    }
    let mut next: BinaryHeap<_> = start.iter().map(|f| Reverse((0u64, *f))).collect();
    while let Some(Reverse((cost, f))) = next.pop() {
        let Some(got) = best[f].clone().filter(|g| g.cost == cost) else {
            continue;
        };
        for &i in &out[f] {
            let s = &steps[i];
            let to = s.crossing.to;
            let crosses = of[to] != of[f];
            if (crosses && got.into.is_some()) || s.asks.iter().any(|a| ban(*a)) {
                continue;
            }
            let new = s.asks.iter().filter(|a| !got.asks.contains(a));
            let kind = match s.crossing.via {
                Via::Walk | Via::Step | Via::Door => 0,
                _ => 1,
            };
            let weight = new.map(|a| a.weight()).sum::<u64>() + kind;
            let length = flat(s.crossing.leave, s.crossing.land) + s.far * 10.0;
            let cost = cost + (weight << 40) + (length * 100.0) as u64 + 1;
            if best[to].as_ref().is_none_or(|b| cost < b.cost) {
                let mut asks = got.asks.clone();
                asks.extend(&s.asks);
                best[to] = Some(Got {
                    cost,
                    into: if crosses { Some(i) } else { got.into },
                    asks,
                });
                next.push(Reverse((cost, to)));
            }
        }
    }
    best
}

#[cfg(test)]
pub(super) mod tests {
    use super::asks::tests::over;
    use super::*;
    use zootr_game::world::Presence;

    use crate::map::ground::tests::{ground, slab};
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;

    fn step(from: usize, to: usize, via: Via, asks: &[Ask]) -> Step {
        Step {
            crossing: over(from, to, via, 1.0, 0.0),
            asks: asks.to_vec(),
            far: 0.0,
        }
    }

    /// The step that gets from face 0 into face `to`'s zone, and what the way
    /// there asks.
    fn way(
        steps: &[Step],
        of: &[usize],
        to: usize,
        ban: fn(Ask) -> bool,
    ) -> Option<(usize, usize)> {
        let mut out = vec![vec![]; of.len()];
        for (i, s) in steps.iter().enumerate() {
            out[s.crossing.from].push(i);
        }
        let of: Vec<_> = of.iter().map(|z| Some(*z)).collect();
        let got = spread(steps, &out, &of, &[0], ban)[to].clone()?;
        Some((got.into?, got.asks.len()))
    }

    /// However far round the walk is, and however short the hop.
    #[test]
    fn a_walk_wins_over_a_jump() {
        let steps = [
            step(0, 3, Via::Jump, &[Ask::Jump]),
            step(0, 1, Via::Walk, &[]),
            step(1, 2, Via::Walk, &[]),
            step(2, 3, Via::Walk, &[]),
        ];
        let of = [0, 0, 0, 1];
        assert_eq!(way(&steps, &of, 3, |_| false), Some((3, 0)));
        assert_eq!(way(&steps[..3], &of, 3, |_| false), Some((0, 1)));
        assert_eq!(way(&steps[..3], &of, 3, |a| a == Ask::Jump), None);
    }

    /// A link goes straight from a zone to the next, never by a third.
    #[test]
    fn a_way_crosses_one_border() {
        let steps = [step(0, 1, Via::Walk, &[]), step(1, 2, Via::Walk, &[])];
        assert_eq!(way(&steps, &[0, 1, 2], 1, |_| false), Some((0, 0)));
        assert_eq!(way(&steps, &[0, 1, 2], 2, |_| false), None);
    }

    /// The Death Mountain Crater's leaf lets him off on a strip beside the
    /// zone he walks into.
    #[test]
    fn a_way_is_a_ride_however_it_ends() {
        let asks = |all: &[Ask]| all.iter().copied().collect();
        assert_eq!(kind(Via::Walk, &asks(&[Ask::Ride(0)])), Via::Ride);
        assert_eq!(kind(Via::Drop, &asks(&[Ask::Gold])), Via::Dive);
        assert_eq!(kind(Via::Walk, &asks(&[Ask::Swim])), Via::Swim);
        assert_eq!(kind(Via::Drop, &asks(&[Ask::Swim])), Via::Drop);
    }

    /// Only the shortest hops between two pieces of floor are looked at, and
    /// none within one.
    #[test]
    fn the_shortest_hops_between_two_pieces_are_kept() {
        let far = |i: usize| (HOPS * 2 - i) as f32;
        let mut hops: Vec<_> = (0..HOPS * 2)
            .map(|i| over(0, 1, Via::Jump, far(i), 0.0))
            .collect();
        hops.push(over(0, 2, Via::Jump, 0.5, 0.0));
        let kept = nearest(hops, &[0, 1, 0]);
        assert_eq!(kept.len(), HOPS);
        assert!(kept.iter().all(|h| h.to == 1 && h.land[0] <= HOPS as f32));
    }

    /// The zone of `rect`'s outline, its floor at `y`.
    pub fn zone([x0, z0, x1, z1]: [f32; 4], y: f32) -> Place {
        let ring = vec![vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]]];
        let corners = Corners::of(&ring, &vec![vec![y; 4]]).unwrap();
        Place {
            at: [(x0 + x1) / 2.0, y, (z0 + z1) / 2.0],
            zone: (ring, Level::Corners(corners)),
            exits: vec![],
        }
    }

    /// Zora's River's grotto ledge runs a little out over the slab below it.
    #[test]
    fn a_ledge_over_a_zones_edge_stays_its_own() {
        let floors = [
            quad(-4.0, 0.0, 0.0, 4.0, 3.0),
            quad(0.0, 0.0, 1.0, 4.0, 3.0),
            quad(1.0, 0.0, 9.0, 4.0, 0.0),
        ];
        let floors = mesh(&floors);
        let graph = Graph::build(&floors, &[], step_up());
        let places = [
            zone([-4.0, 0.0, 0.0, 4.0], 3.0),
            zone([0.0, 0.0, 9.0, 4.0], 0.0),
        ];
        let (own, of) = faces_of(&graph, &places, usize::MAX);
        assert_eq!(of, [Some(0), Some(0), Some(1)]);
        assert_eq!(own, [Some(0), None, Some(1)]);
    }

    /// The ivy by Zora's River's grotto ends on a lip a metre past the zone on
    /// top.
    #[test]
    fn a_climbs_end_just_past_a_zone_is_the_zones() {
        let places = [
            zone([-4.0, 0.0, 0.0, 4.0], 6.5),
            zone([0.5, 0.0, 9.0, 4.0], 3.0),
        ];
        let climb = |x: f32| Crossing {
            leave: [2.0, 3.0, 2.0],
            land: [x, 6.0, 2.0],
            by: Some(1),
            ..over(0, 1, Via::Climb, 0.0, 0.0)
        };
        let ends = |c: Crossing| {
            let mut of = [None; 2];
            lips(&places, &[c], &mut of);
            of
        };
        assert_eq!(ends(climb(1.0)), [Some(1), Some(0)]);
        assert_eq!(ends(climb(2.5)), [Some(1), None], "too far off");
        let ledge = Crossing {
            by: None,
            ..climb(1.0)
        };
        assert_eq!(ends(ledge), [None, None]);
    }

    /// Water swum is gone to where it's swum: neither on its bed nor on the
    /// rim he wades round it.
    #[test]
    fn deep_water_is_gone_to_afloat() {
        let floors = [
            quad(0.0, 0.0, 4.0, 4.0, 0.2),
            quad(4.0, 0.0, 6.0, 4.0, 0.5),
            quad(0.0, 0.0, 4.0, 4.1, 0.0),
        ];
        let floors = mesh(&floors);
        let graph = Graph::build(&floors, &[], step_up());
        let place = zone([0.0, 0.0, 4.0, 4.0], 0.0);
        let (deep, bed) = ([true, false, false], [false, false, true]);
        let to = |sunk: bool| {
            let wet = (&deep[..], &bed[..], sunk);
            mains(&graph, &[Some(0); 3], &[0, 1, 2], wet, 0, &place, 9)
        };
        assert_eq!(to(false), [0]);
        assert_eq!(to(true), [2], "its exit's on the bed");
    }

    /// A ledge is as high as the ground there, not the mesh by it.
    #[test]
    fn a_ledge_is_measured_on_its_ground() {
        let ground = ground(
            vec![slab("low", 0.0, None), slab("high", 2.3, None)],
            vec![],
        );
        let mut c = over(0, 1, Via::Climb, 0.5, 2.0);
        (c.leave, c.land) = ([4.0, 0.3, 4.0], [4.5, 2.0, 4.0]);
        let rise = ground.rise(&c, c.onward(), &|_: Option<&Presence>| true);
        assert!((rise - 2.3).abs() < 1e-3, "{rise}");
    }
}
