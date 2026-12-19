//! A map's floor zones joined by Link's moves (the clean slate, the
//! maintainer, 2026-12-18). Each way the nav graph finds from one zone to
//! another is a [`ZoneLink`], with the need its move takes
//! ([`Via::tool`]). Zones joined both ways by moves that need nothing are
//! one part: a stretch Link walks freely once inside, as the maintainer
//! draws them.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Unbounded};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::{Romfs, murmur3};
use serde::Deserialize;

use super::objects::{edge, holds, zone_of};
use super::room_links::crossings;
use super::zones::{Floor, Surface};
use crate::beans::rides::NEAR;
use crate::derive::rooms::beans::ride_offs;
use crate::derive::rooms::grotto;
use crate::known::actor;
use crate::nav::climb::Climb;
use crate::nav::lens;
use crate::nav::graph::{CLIMB_REACH, Cross, Graph};
use crate::rules::Book;
use crate::rules::kinds::Sets;
use crate::rules::rooms::{BEAN, UNDER, Via};
use crate::warp::{Placement, placements_in};
use zootr::damage::breaks::BLADE;
use zootr::tools::words;

/// One way from a zone to another, at one place.
#[derive(Clone, Debug)]
pub struct ZoneLink {
    pub from: usize,
    pub to: usize,
    pub via: Via,
    pub leave: [f32; 3],
    pub land: [f32; 3],
    /// The door, climb, crawl or water it goes by, by hash.
    pub by: Option<u64>,
    /// What taking it needs, every word at once: its way's ability word
    /// (none for the map's own age) and the need of each obstacle beside
    /// where it sets off.
    pub needs: Needs,
}

/// Ability words, all needed at once: empty needs nothing.
pub type Needs = BTreeSet<String>;

/// An obstacle that opens a way (its kind's `sets = "opens"`): a move
/// setting off within [`GATE_REACH`] of it needs what it needs.
struct Gate {
    /// Its placement, by hash.
    hash: Option<u64>,
    at: [f32; 3],
    needs: String,
}

/// How far from an obstacle, across and up or down, a move sets off past
/// it, in m: a crawl hole's rock stands half a metre from its anchor, a
/// grotto's cover over its mouth.
const GATE_REACH: f32 = 2.0;
const GATE_RISE: f32 = 1.5;

/// The word a Link who doesn't know the Well's fake walls and holes takes
/// past each (the maintainer, 2026-12-19).
const LENS: &str = "lens";

/// The ability word going `via` takes in the clean slate: a jump's is
/// `hover-jump`, as the maintainer's drawn needs write every gap he
/// jumps, since the Hover Boots float further than he jumps. The old
/// derive keeps [`Via::tool`]'s `jump`.
fn word(via: Via) -> Option<&'static str> {
    match via {
        Via::Jump => Some("hover-jump"),
        _ => via.tool(),
    }
}

/// Each of `placed` whose kind `sets` what it does with a need: an
/// obstacle that opens a way, an enemy beaten. A kind settled by its name
/// alone (`guess`) is left out until play settles it.
fn gates(book: &Book, placed: &[Placement], sets: Sets) -> Vec<Gate> {
    let needs = kind_needs(book, sets);
    (placed.iter())
        .filter_map(|p| {
            let needs = needs.get(&murmur3(p.name.as_bytes()))?;
            Some(Gate {
                hash: p.hash,
                at: p.pose.at,
                needs: (*needs).to_owned(),
            })
        })
        .collect()
}

/// The need of each kind (by name hash) that `sets`, where it has one and
/// the book doesn't guess it.
fn kind_needs(book: &Book, sets: Sets) -> BTreeMap<u32, &str> {
    (book.kinds.iter())
        .filter(|k| k.sets == sets && !k.guess && k.needs != "always")
        .map(|k| (k.hash, k.needs.as_str()))
        .collect()
}

/// Which of `count` zones Link reaches by `links`, whatever they need,
/// from those `root` says, going into only those `into` says.
fn reach(
    count: usize,
    links: &[ZoneLink],
    root: impl Fn(usize) -> bool,
    into: impl Fn(usize) -> bool,
) -> Vec<bool> {
    let mut out: Vec<Vec<usize>> = vec![vec![]; count];
    for l in links {
        out[l.from].push(l.to);
    }
    let mut reached: Vec<bool> = (0..count).map(root).collect();
    let mut todo: Vec<usize> = (0..count).filter(|&z| reached[z]).collect();
    while let Some(z) = todo.pop() {
        for &to in &out[z] {
            if !reached[to] && into(to) {
                reached[to] = true;
                todo.push(to);
            }
        }
    }
    reached
}

/// What climbing up `c` takes past the enemies on it, `foes`: each one it
/// holds is killed from the floor at its foot before Link climbs into it,
/// by its kind's `-far` word (where the book has one) once it hangs past
/// a blade's reach over the foot.
fn up_past(c: &Climb, foes: &[Gate], book: &Book) -> Vec<String> {
    (foes.iter())
        .filter(|f| c.holds(f.at))
        .map(|f| {
            let far = format!("{}-far", f.needs);
            let high = f.at[1] - c.foot[1] > BLADE;
            match high && book.ability_origin(&far).is_some() {
                true => far,
                false => f.needs.clone(),
            }
        })
        .collect()
}

/// The climb a move up from `leave` to `land` goes by: of `climbs`, the
/// one whose foot and top lie nearest them, flat, each within
/// [`CLIMB_REACH`].
fn climb_of(climbs: &[Climb], leave: [f32; 3], land: [f32; 3]) -> Option<&Climb> {
    let flat = |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).hypot(a[2] - b[2]);
    (climbs.iter())
        .filter(|c| flat(c.foot, leave) <= CLIMB_REACH && flat(c.top, land) <= CLIMB_REACH)
        .min_by(|a, b| {
            let gap = |c: &Climb| flat(c.foot, leave) + flat(c.top, land);
            gap(a).total_cmp(&gap(b))
        })
}

/// A grotto: the floor down a hole, which the game enters with a fade
/// and not through open air (Hyrule Castle's lies under a gap in the
/// moat's ground). Link gets in only down its mouth, and out only back
/// up to it.
struct Grotto {
    /// Its mouth's marker, [`actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE`].
    hash: Option<u64>,
    mouth: [f32; 3],
    /// The zone round the mouth he steps in from and comes back to.
    rim: usize,
    /// The zone he lands in, and where.
    land: usize,
    landing: [f32; 3],
    /// Its zones: the landing's, and those its moves reach that lie all
    /// more than [`UNDER`] under the mouth.
    zones: BTreeSet<usize>,
}

/// Each grotto in `placed` with a rim round its mouth and a floor under
/// it ([`grotto::mouths`]: under the grotto's model, where one stands
/// there).
fn grottos(
    graph: &Graph,
    zone: &[Option<usize>],
    placed: &[Placement],
    links: &[ZoneLink],
) -> Vec<Grotto> {
    (grotto::mouths(graph, placed, |f| zone[f].is_some()).into_iter())
        .filter_map(|(p, hop)| {
            let at = p.pose.at;
            let (rim, land) = (zone[hop.from]?, zone[hop.to]?);
            // The room: what its floor reaches on, under the mouth. Not
            // what falls into it: the trail over Death Mountain's grottos
            // falls in past their walls.
            let deep = |z: usize| z != rim;
            let mut zones = BTreeSet::from([land]);
            let mut todo = vec![land];
            while let Some(z) = todo.pop() {
                for l in links.iter().filter(|l| l.from == z) {
                    let low = l.leave[1].max(l.land[1]) < at[1] - UNDER;
                    if low && deep(l.to) && zones.insert(l.to) {
                        todo.push(l.to);
                    }
                }
            }
            (rim != land).then_some(Grotto {
                hash: p.hash,
                mouth: at,
                rim,
                land,
                landing: hop.land,
                zones,
            })
        })
        .collect()
}

/// Whether a move from `leave` to `land` goes past `gate`: its way,
/// flat, passes within [`GATE_REACH`] of it, at its height give or take
/// [`GATE_RISE`]. A jump that sets off further from a cracked wall still
/// lands through it.
fn past(gate: &Gate, leave: [f32; 3], land: [f32; 3]) -> bool {
    let (dx, dz) = (land[0] - leave[0], land[2] - leave[2]);
    let long = dx * dx + dz * dz;
    let t = match long > 0.0 {
        true => {
            (((gate.at[0] - leave[0]) * dx + (gate.at[2] - leave[2]) * dz) / long).clamp(0.0, 1.0)
        }
        false => 0.0,
    };
    let across = (gate.at[0] - leave[0] - t * dx).hypot(gate.at[2] - leave[2] - t * dz);
    let (lo, hi) = (leave[1].min(land[1]), leave[1].max(land[1]));
    across <= GATE_REACH && (lo - GATE_RISE..=hi + GATE_RISE).contains(&gate.at[1])
}

/// A map's zones, the links between them and the parts they make.
pub struct Parts {
    pub floor: Floor,
    pub links: Vec<ZoneLink>,
    /// Each zone's part.
    pub part: Vec<usize>,
    pub count: usize,
}

/// `map`'s [`Parts`], Link a child or not where `child` says.
pub fn parts(romfs: &Romfs, game: &Path, map: &str, child: Option<bool>) -> Result<Parts> {
    let book = Book::load()?;
    let opens = kind_needs(&book, Sets::Opens);
    let opens = |name: &str| opens.contains_key(&murmur3(name.as_bytes()));
    let mut floor = Floor::as_age(romfs, game, map, child, opens)?;
    let placed = placements_in(romfs, map)?;
    let foes = gates(&book, &placed, Sets::Defeat);
    // A lens object that disappears takes the Lens by where it lies, not
    // by its anchor: a fake wall Link walks through, a hole he drops down
    // or walks beside.
    let (walls, holes) = (&floor.level.fake_walls, &floor.level.holes);
    let fakes: BTreeSet<u64> = walls.iter().chain(holes).filter_map(|w| w.hash).collect();
    let gates: Vec<Gate> = (gates(&book, &placed, Sets::Opens).into_iter())
        .filter(|g| !g.hash.is_some_and(|h| fakes.contains(&h)))
        .collect();
    let walled: BTreeSet<u64> = walls.iter().filter_map(|w| w.hash).collect();
    // Through a fake wall, its footprint included. Down a hole is no such
    // way: without the Lens he falls in all the same (Dead Hand's room).
    let hidden = |from: usize, to: usize, leave: [f32; 3], land: [f32; 3]| {
        let door = |z: usize| floor.zones[z].doorway;
        let wall = |z: usize| door(z).is_some_and(|h| walled.contains(&h));
        lens::across(walls, leave, land) || (door(from) != door(to) && (wall(from) || wall(to)))
    };
    // A crawl's `child` is no need in a child's map, nor `adult` in his.
    let age = if floor.level.child { "child" } else { "adult" };
    // The map paints it water: a water box also spans dry floor (the
    // Great Fairy's fountain, the moat's over the road in).
    let painted_wet = |z: usize| floor.zones[z].surface == Surface::Water;
    let doorways: BTreeSet<u64> = floor.zones.iter().filter_map(|z| z.doorway).collect();
    let links = {
        let graph = floor.level.graph();
        let mut seen = BTreeSet::new();
        let mut links: Vec<ZoneLink> = vec![];
        // A scrap of a water's top is afloat: it belongs to the water it
        // runs into, never the floor beside it (the Well's moat at the
        // scrub's nook).
        let wet: Vec<Option<usize>> = (floor.zone.iter())
            .map(|z| z.filter(|&z| painted_wet(z)))
            .collect();
        let zone = |f: usize, at: [f32; 3]| {
            let zones = if floor.level.on_sheet(f) { &wet } else { &floor.zone };
            (floor.zone[f])
                .or_else(|| walked_zone(&graph, zones, f))
                .or_else(|| level_zone(&graph, zones, at))
        };
        let jump = crate::nav::limits::limits().level_jump_of(floor.level.child);
        for c in crossings(&graph, jump) {
            let (Some(from), Some(to)) = (zone(c.from, c.leave), zone(c.to, c.land)) else {
                continue;
            };
            // Landing afloat is a swim, whatever way he went in: on a
            // water's top, or deep in water the map paints.
            let tool = match c.via {
                Via::Swim | Via::Dive | Via::Sink => word(c.via),
                _ if floor.level.on_sheet(c.to) => word(Via::Swim),
                _ if painted_wet(to) && graph.deep(c.land) => word(Via::Swim),
                _ => word(c.via),
            };
            let tool = tool.filter(|&t| t != age).map(str::to_owned);
            // Into or out of a gate's doorway takes the gate (a room
            // only the gate opens drops it on the way out, `drop_held`);
            // a gate with none, one its way passes.
            let door = |z: usize| floor.zones[z].doorway;
            let crossed = |h: u64| (door(from) == Some(h)) != (door(to) == Some(h));
            let past = (gates.iter())
                .filter(|g| match g.hash.filter(|h| doorways.contains(h)) {
                    Some(h) => crossed(h),
                    None => past(g, c.leave, c.land),
                })
                .map(|g| g.needs.clone());
            let up = c.land[1] > c.leave[1];
            let on = (c.via == Via::Climb && up)
                .then(|| climb_of(&floor.level.climbs, c.leave, c.land))
                .flatten()
                .map(|climb| up_past(climb, &foes, &book))
                .unwrap_or_default();
            // Onto floor beside a hole, unless walked along it.
            let pit = |z: usize| floor.zones[z].pit;
            let along = pit(from) && matches!(c.via, Via::Walk | Via::Step);
            let lens = (hidden(from, to, c.leave, c.land) || (pit(to) && !along))
                .then(|| LENS.to_owned());
            let needs: Needs = (tool.into_iter())
                .chain(past)
                .chain(on)
                .chain(lens)
                .collect();
            if from != to && seen.insert((from, to, c.via, needs.clone())) {
                links.push(ZoneLink {
                    from,
                    to,
                    via: c.via,
                    leave: c.leave,
                    land: c.land,
                    by: c.by,
                    needs,
                });
            }
        }
        for g in grottos(&graph, &floor.zone, &placed, &links) {
            links.retain(|l| g.zones.contains(&l.from) == g.zones.contains(&l.to));
            let down = (gates.iter()).filter(|gate| past(gate, g.mouth, g.mouth));
            let way = |from, to, via, leave, land, needs: Needs| ZoneLink {
                from,
                to,
                via,
                leave,
                land,
                by: g.hash,
                needs,
            };
            let needs = down.map(|gate| gate.needs.clone()).collect();
            links.push(way(g.rim, g.land, Via::Drop, g.mouth, g.landing, needs));
            links.push(way(
                g.land,
                g.rim,
                Via::Climb,
                g.landing,
                g.mouth,
                Needs::new(),
            ));
        }
        // A bean ride, from the soil's zone to each floor Link gets off
        // its leaf onto: the soil's word, and the way off's.
        for off in ride_offs(romfs, &floor.level, &graph, map)? {
            let soil = graph.nearest_floor(off.from, NEAR, |f| floor.zone[f].is_some());
            let from = soil.and_then(|s| floor.zone[s.face]);
            let (Some(from), Some(to)) = (from, zone(off.face, off.way.1)) else {
                continue;
            };
            let bean = format!("{BEAN}{}", off.soil);
            let needs: Needs = std::iter::once(bean)
                .chain(off.via.and_then(word).map(str::to_owned))
                .collect();
            if from != to && seen.insert((from, to, Via::Ride, needs.clone())) {
                links.push(ZoneLink {
                    from,
                    to,
                    via: Via::Ride,
                    leave: off.way.0,
                    land: off.way.1,
                    by: Some(off.plant),
                    needs,
                });
            }
        }
        links
    };
    // Without the Lens he steps onto a hole's rim and falls in: the way
    // onto it leads down the hole with no Lens (Dead Hand's room).
    let links = {
        let pit = |z: usize| floor.zones[z].pit;
        let rim = |l: &ZoneLink| {
            pit(l.to)
                && !pit(l.from)
                && matches!(l.via, Via::Walk | Via::Step)
                && !hidden(l.from, l.to, l.leave, l.land)
        };
        let falls: Vec<&ZoneLink> = (links.iter())
            .filter(|l| l.via == Via::Drop && pit(l.from) && lens::down(holes, l.leave, l.land))
            .collect();
        let mut seen = BTreeSet::new();
        let fell: Vec<ZoneLink> = (links.iter().filter(|l| rim(l)))
            .flat_map(|on| falls.iter().filter(move |f| f.from == on.to).map(move |f| (on, f)))
            .filter_map(|(on, f)| {
                let needs: Needs = (on.needs.iter())
                    .filter(|w| *w != LENS)
                    .chain(&f.needs)
                    .cloned()
                    .collect();
                let new = on.from != f.to && seen.insert((on.from, f.to, needs.clone()));
                new.then(|| ZoneLink {
                    from: on.from,
                    to: f.to,
                    via: Via::Drop,
                    leave: on.leave,
                    land: f.land,
                    by: f.by,
                    needs,
                })
            })
            .collect();
        links.into_iter().chain(fell).collect::<Vec<_>>()
    };
    let starts: Vec<usize> = {
        let graph = floor.level.graph();
        (placed.iter())
            .filter(|p| p.name == actor::START_POS.get())
            .filter_map(|p| {
                let face = graph.locate(p.pose.at).and_then(|s| floor.zone[s.face]);
                face.or_else(|| level_zone(&graph, &floor.zone, p.pose.at))
            })
            .collect()
    };
    // The only way on from where Link stands takes no Lens: back out of a
    // nook behind a fake wall is the way he came in. Nor does the way back
    // through one on the only way on from where he starts: the Well's
    // entrance runs into its fake wall.
    let links = {
        let free: Vec<_> = (links.iter())
            .filter(|l| l.needs.is_empty())
            .map(|l| (l.from, l.to))
            .collect();
        let part = strong(floor.zones.len(), &free);
        let out = |l: &ZoneLink| part[l.from] != part[l.to];
        let seen = |l: &ZoneLink| !hidden(l.from, l.to, l.leave, l.land);
        let open: BTreeSet<usize> = (links.iter())
            .filter(|l| out(l) && seen(l))
            .map(|l| part[l.from])
            .collect();
        let only = |l: &ZoneLink| out(l) && !open.contains(&part[l.from]);
        let front: BTreeSet<(usize, usize)> = (links.iter())
            .filter(|l| only(l) && starts.iter().any(|&s| part[s] == part[l.from]))
            .map(|l| (part[l.to], part[l.from]))
            .collect();
        (links.iter())
            .map(|l| {
                let mut l = l.clone();
                if only(&l) || (!seen(&l) && front.contains(&(part[l.from], part[l.to]))) {
                    l.needs.remove(LENS);
                }
                l
            })
            .collect::<Vec<_>>()
    };
    // Floor the art leaves bare is kept where Link walks into it through
    // the doorway of a gate he gets to: the room behind a cracked wall, not
    // the mountain past the trail's edge.
    let zones = &floor.zones;
    let reached = reach(zones.len(), &links, |z| starts.contains(&z), |_| true);
    let doorway = |z: usize| reached[z] && zones[z].doorway.is_some();
    let behind = reach(zones.len(), &links, doorway, |z| zones[z].bare);
    let new = floor.keep(|z, zone| !zone.bare || behind[z]);
    let mut links: Vec<ZoneLink> = (links.into_iter())
        .filter_map(|l| {
            let (from, to) = (new[l.from]?, new[l.to]?);
            Some(ZoneLink { from, to, ..l })
        })
        .collect();
    let starts: Vec<usize> = starts.iter().filter_map(|&z| new[z]).collect();
    let parted = |links: &[ZoneLink]| {
        let free: Vec<_> = (links.iter())
            .filter(|l| l.needs.is_empty())
            .map(|l| (l.from, l.to))
            .collect();
        strong(floor.zones.len(), &free)
    };
    let mut part = parted(&links);
    while drop_held(&mut links, &part, &starts) {
        part = parted(&links);
    }
    let count = part.iter().max().map_or(0, |m| m + 1);
    Ok(Parts {
        floor,
        links,
        part,
        count,
    })
}

/// Drops from each way out of a part the words Link holds in it, and says
/// whether any went. He holds in a part what every way into it gives:
/// the way's own words and what he held where it starts, none in a part
/// a start marker (of `starts`, by zone) stands in. Leaving the room
/// behind a cracked wall, or the Great Fairy's nook past its pool, needs
/// no explosive again.
fn drop_held(links: &mut [ZoneLink], part: &[usize], starts: &[usize]) -> bool {
    let count = part.iter().max().map_or(0, |m| m + 1);
    let open: BTreeSet<usize> = starts.iter().map(|&z| part[z]).collect();
    // `None` until a way in from a part reached is seen.
    let mut held: Vec<Option<Needs>> = (0..count)
        .map(|p| open.contains(&p).then(Needs::new))
        .collect();
    let ways: Vec<(usize, usize, &Needs)> = (links.iter())
        .map(|l| (part[l.from], part[l.to], &l.needs))
        .filter(|&(a, b, _)| a != b && !open.contains(&b))
        .collect();
    loop {
        let mut changed = false;
        for &(a, b, needs) in &ways {
            let Some(came) = &held[a] else {
                continue;
            };
            let with: Needs = needs.union(came).cloned().collect();
            let next = match &held[b] {
                None => with,
                Some(h) => h.intersection(&with).cloned().collect(),
            };
            if held[b].as_ref() != Some(&next) {
                held[b] = Some(next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut dropped = false;
    for l in links.iter_mut() {
        let (from, to) = (part[l.from], part[l.to]);
        let Some(words) = held[from].as_ref().filter(|_| from != to) else {
            continue;
        };
        if l.needs.iter().any(|w| words.contains(w)) {
            l.needs.retain(|w| !words.contains(w));
            dropped = true;
        }
    }
    dropped
}

/// The faces walked through at most, looking for a zone from a face
/// with none.
const WALK_FACES: usize = 64;

/// The zone first reached walking the floor from face `from`, which has
/// none: a scrap of floor too small for a zone, like the collision floor
/// in a crawl hole's mouth, belongs to the zone it walks into.
pub fn walked_zone(graph: &Graph, zone: &[Option<usize>], from: usize) -> Option<usize> {
    let mut seen = BTreeSet::from([from]);
    let mut todo = std::collections::VecDeque::from([from]);
    while let Some(f) = todo.pop_front() {
        if let Some(z) = zone[f] {
            return Some(z);
        }
        for arc in &graph.arcs[f] {
            if matches!(arc.cross, Cross::Edge(_)) && seen.len() < WALK_FACES && seen.insert(arc.to)
            {
                todo.push_back(arc.to);
            }
        }
    }
    None
}

/// How far from a spot on a zoneless scrap its zone is looked for, and
/// how far above or below, in m: a crawl hole's mouth stands half a metre
/// past the floor before it, behind the rock that fills it.
const LEVEL_REACH: f32 = 3.0;
const LEVEL_RISE: f32 = 1.0;

/// The zone of the floor nearest `at`, within [`LEVEL_REACH`] and level
/// with it: for a scrap [`walked_zone`] walks out of to none.
pub fn level_zone(graph: &Graph, zone: &[Option<usize>], at: [f32; 3]) -> Option<usize> {
    let level = |f: usize, q: [f32; 3]| zone[f].is_some() && (q[1] - at[1]).abs() < LEVEL_RISE;
    graph
        .nearest(at, LEVEL_REACH, level)
        .and_then(|s| zone[s.face])
}

impl Parts {
    /// The part at `at`: the zone of the nav face under it, else the zone
    /// whose outline holds it ([`zone_of`]: big sloped zones overlap there).
    pub fn at(&self, at: [f32; 3]) -> Option<usize> {
        self.zone(at).map(|z| self.part[z])
    }

    /// The zone at `at`, as [`Parts::at`] finds it.
    pub fn zone(&self, at: [f32; 3]) -> Option<usize> {
        let graph = self.floor.level.graph();
        let face = graph.locate(at).and_then(|s| self.floor.zone[s.face]);
        face.or_else(|| zone_of(&self.floor.zones, at))
    }

    /// The zones within `reach` m of `at` across, and 4 m up or down.
    pub fn near(&self, at: [f32; 3], reach: f32) -> Vec<usize> {
        let [x, y, z] = at;
        (self.floor.zones.iter().enumerate())
            .filter(|(_, zone)| y >= zone.heights[0] - 4.0 && y <= zone.heights[1] + 4.0)
            .filter(|(_, zone)| holds(&zone.rings, x, z) || edge(&zone.rings, x, z) <= reach)
            .map(|(i, _)| i)
            .collect()
    }

    /// Each part's floor area, in m².
    pub fn areas(&self) -> Vec<f32> {
        let mut out = vec![0.0; self.count];
        for (z, zone) in self.floor.zones.iter().enumerate() {
            out[self.part[z]] += zone.area;
        }
        out
    }

    /// What going from part `a` to part `b` takes, through any parts:
    /// `always` when moves that need nothing get there, else the fewest
    /// words that do (one, or else two at once), joined by `or`; none
    /// when no two words do.
    pub fn path_need(&self, a: usize, b: usize) -> Option<String> {
        reach_need(&self.between(), a, b)
    }

    /// The ways from one part to another, by what each needs.
    pub fn between(&self) -> BTreeMap<(usize, usize), BTreeSet<Needs>> {
        let mut out: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
        for l in &self.links {
            let (a, b) = (self.part[l.from], self.part[l.to]);
            if a != b {
                out.entry((a, b)).or_default().insert(l.needs.clone());
            }
        }
        out
    }
}

/// What a path from `a` to `b` needs over `ways` (each pair of nodes
/// joined, by what each way between them needs): `always` when ways that
/// need nothing reach it, else each word that alone opens a path, else
/// each pair of words; `None` when no pair does.
pub fn reach_need(
    ways: &BTreeMap<(usize, usize), BTreeSet<Needs>>,
    a: usize,
    b: usize,
) -> Option<String> {
    let reaches = |have: &[&str]| {
        let mut seen = BTreeSet::from([a]);
        let mut todo = vec![a];
        while let Some(p) = todo.pop() {
            for ((_, to), needs) in ways.range((p, 0)..(p + 1, 0)) {
                let open = |n: &Needs| n.iter().all(|w| have.contains(&w.as_str()));
                if needs.iter().any(open) && seen.insert(*to) {
                    todo.push(*to);
                }
            }
        }
        seen.contains(&b)
    };
    if reaches(&[]) {
        return Some("always".to_owned());
    }
    let words: BTreeSet<&str> = (ways.values().flatten().flatten())
        .map(String::as_str)
        .collect();
    let ones: Vec<&str> = words.iter().copied().filter(|w| reaches(&[w])).collect();
    if !ones.is_empty() {
        return Some(ones.join(" or "));
    }
    let pairs: Vec<String> = (words.iter())
        .flat_map(|&x| {
            words
                .range::<&str, _>((Excluded(x), Unbounded))
                .map(move |&y| (x, y))
        })
        .filter(|&(x, y)| reaches(&[x, y]))
        .map(|(x, y)| format!("{x} and {y}"))
        .collect();
    (!pairs.is_empty()).then(|| pairs.join(" or "))
}

/// The maintainer's drawn parts for a map (`spots.drawn.toml`,
/// `links.drawn.toml`, `checks.drawn.toml`): what the parts are scored
/// against.
#[derive(Debug, Default)]
pub struct Drawn {
    /// Each part's spot, by key. Part `a` has none in the file: it's where
    /// Link comes in ([`Drawn::read`] puts the map's entrance there).
    pub spots: BTreeMap<String, [f32; 3]>,
    pub links: Vec<DrawnLink>,
    pub checks: Vec<DrawnCheck>,
}

#[derive(Debug, Deserialize)]
pub struct DrawnLink {
    #[serde(default = "first")]
    pub from: String,
    pub to: String,
    pub needs: String,
    pub via: String,
    #[serde(default)]
    pub guess: bool,
}

#[derive(Debug, Deserialize)]
pub struct DrawnCheck {
    pub hash: u64,
    /// Part `a` when not named, as logic's rooms read a check.
    #[serde(default = "first")]
    pub part: String,
    pub needs: String,
}

fn first() -> String {
    "a".to_owned()
}

impl Drawn {
    /// The drawn files in `dir`, part `a` where Link lands at an arrival
    /// they name no part for.
    pub fn read(romfs: &Romfs, map: &str, dir: &Path) -> Result<Self> {
        #[derive(Deserialize)]
        struct Spots {
            #[serde(default)]
            part: Vec<Spot>,
            #[serde(default)]
            arrival: Vec<Arrival>,
        }
        #[derive(Deserialize)]
        struct Arrival {
            name: String,
            part: Option<String>,
        }
        #[derive(Deserialize)]
        struct Spot {
            key: String,
            at: String,
        }
        #[derive(Deserialize)]
        struct Links {
            #[serde(default)]
            link: Vec<DrawnLink>,
        }
        #[derive(Deserialize)]
        struct Checks {
            #[serde(default)]
            check: Vec<DrawnCheck>,
        }
        let read = |name: &str| {
            let path = dir.join(name);
            std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
        };
        let spots: Spots = toml::from_str(&read("spots.drawn.toml")?)?;
        let links: Links = toml::from_str(&read("links.drawn.toml")?)?;
        let checks: Checks = toml::from_str(&read("checks.drawn.toml")?)?;
        let mut out = Drawn {
            links: links.link,
            checks: checks.check,
            ..Drawn::default()
        };
        for s in spots.part {
            let p: Vec<f32> =
                s.at.split(',')
                    .map(|n| n.trim().parse())
                    .collect::<Result<_, _>>()?;
            out.spots.insert(s.key, [p[0], p[1], p[2]]);
        }
        let placed = placements_in(romfs, map)?;
        let starts: Vec<(String, [f32; 3])> = (placed.into_iter())
            .filter(|p| p.name == actor::START_POS.get())
            .filter_map(|p| Some((words(p.label.as_deref()?), p.pose.at)))
            .collect();
        let main = (spots.arrival.iter())
            .filter(|a| a.part.is_none())
            .find_map(|a| landing(&starts, &a.name));
        if let Some(at) = main {
            out.spots.entry(first()).or_insert(at);
        }
        Ok(out)
    }
}

/// Where the arrival `name` lands Link: the start marker of `starts`
/// (each its label in words) whose label ends `name`, when one alone
/// does. Every way into the trail has an `EntrancePos` marker beside its
/// own, so that label names none of them.
fn landing(starts: &[(String, [f32; 3])], name: &str) -> Option<[f32; 3]> {
    let named: Vec<[f32; 3]> = (starts.iter())
        .filter(|(label, _)| name.ends_with(&format!(" {label}")))
        .map(|&(_, at)| at)
        .collect();
    match named[..] {
        [at] => Some(at),
        _ => None,
    }
}

/// Where each placement in `map` stands, by hash.
pub fn placed_at(romfs: &Romfs, map: &str) -> Result<BTreeMap<u64, [f32; 3]>> {
    Ok((placements_in(romfs, map)?.into_iter())
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect())
}

/// What going between two parts takes: `always` when one of `ways` needs
/// nothing, else each way's words joined by `and`, the ways by `or`,
/// leaving out a way that needs more than another.
pub fn need(ways: &BTreeSet<Needs>) -> String {
    if ways.iter().any(BTreeSet::is_empty) {
        return "always".to_owned();
    }
    let least = |w: &&Needs| !ways.iter().any(|o| o != *w && o.is_subset(w));
    let words: Vec<String> = (ways.iter().filter(least))
        .map(|w| {
            w.iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" and ")
        })
        .collect();
    words.join(" or ")
}

/// Each of `n` nodes' strongly connected component under `edges`,
/// numbered from 0 (Kosaraju's, without recursion).
fn strong(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut out = vec![vec![]; n];
    let mut into = vec![vec![]; n];
    for &(a, b) in edges {
        out[a].push(b);
        into[b].push(a);
    }
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    for s in 0..n {
        if seen[s] {
            continue;
        }
        seen[s] = true;
        let mut stack = vec![(s, 0)];
        while let Some(top) = stack.last_mut() {
            let v = top.0;
            if let Some(&w) = out[v].get(top.1) {
                top.1 += 1;
                if !seen[w] {
                    seen[w] = true;
                    stack.push((w, 0));
                }
            } else {
                order.push(v);
                stack.pop();
            }
        }
    }
    let mut comp = vec![usize::MAX; n];
    let mut count = 0;
    for &s in order.iter().rev() {
        if comp[s] != usize::MAX {
            continue;
        }
        comp[s] = count;
        let mut stack = vec![s];
        while let Some(v) = stack.pop() {
            for &w in &into[v] {
                if comp[w] == usize::MAX {
                    comp[w] = count;
                    stack.push(w);
                }
            }
        }
        count += 1;
    }
    comp
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gap he jumps takes `hover-jump`, as her drawn needs write it;
    /// every other way its own word.
    #[test]
    fn a_jump_takes_the_hover_jump_word() {
        assert_eq!(word(Via::Jump), Some("hover-jump"));
        assert_eq!(word(Via::Swim), Some("swim"));
        assert_eq!(word(Via::Walk), None);
    }

    #[test]
    fn a_one_way_drop_keeps_two_parts_and_a_loop_makes_one() {
        // 0 <-> 1 walk both ways, 1 -> 2 a drop only.
        let comp = strong(3, &[(0, 1), (1, 0), (1, 2)]);
        assert_eq!(comp[0], comp[1]);
        assert_ne!(comp[1], comp[2]);
        let comp = strong(3, &[(0, 1), (1, 2), (2, 0)]);
        assert!(comp.iter().all(|&c| c == comp[0]));
    }

    #[test]
    fn a_need_is_always_once_any_way_needs_nothing() {
        let ways = |w: &[&[&str]]| -> BTreeSet<Needs> {
            (w.iter())
                .map(|n| n.iter().map(|s| (*s).to_owned()).collect())
                .collect()
        };
        assert_eq!(need(&ways(&[&["swim"], &[]])), "always");
        assert_eq!(need(&ways(&[&["swim"], &["jump"]])), "jump or swim");
        // A way needing more than another adds nothing.
        assert_eq!(need(&ways(&[&["smash"], &["smash", "child"]])), "smash");
        assert_eq!(need(&ways(&[&["smash", "child"]])), "child and smash");
    }

    fn way(from: usize, to: usize, needs: &[&str]) -> ZoneLink {
        ZoneLink {
            from,
            to,
            via: Via::Walk,
            leave: [0.0; 3],
            land: [0.0; 3],
            by: None,
            needs: needs.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn a_jump_landing_through_a_gate_goes_past_it_and_one_wide_of_it_does_not() {
        let wall = Gate {
            hash: None,
            at: [0.0, 0.0, 0.0],
            needs: "smash".into(),
        };
        // Sets off 2.3 m out and lands 1.3 m past it, as by the trail's
        // cracked wall.
        assert!(past(&wall, [-2.2, 0.0, 0.5], [-0.6, 0.6, 1.1]));
        assert!(!past(&wall, [-3.0, 0.0, 3.0], [3.0, 0.0, 3.0]));
        assert!(
            !past(&wall, [-1.0, 5.0, 0.0], [1.0, 5.0, 0.0]),
            "far over it"
        );
    }

    #[test]
    fn a_way_out_drops_what_every_way_in_needs() {
        // Zones 0 (the start), 1 behind a wall, 2 a pool off 1 stepped
        // back out of for free.
        let mut links = vec![
            way(0, 1, &["smash"]),
            way(1, 0, &["smash"]),
            way(1, 2, &["swim"]),
            way(2, 1, &[]),
            way(2, 0, &["smash", "jump"]),
        ];
        let part = vec![0, 1, 2];
        assert!(drop_held(&mut links, &part, &[0]));
        let needs: Vec<Vec<&str>> = (links.iter())
            .map(|l| l.needs.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(
            needs,
            vec![vec!["smash"], vec![], vec!["swim"], vec![], vec!["jump"]]
        );
    }

    #[test]
    fn a_gate_with_ground_open_both_sides_takes_its_word_both_ways() {
        // The trail (0) and the cavern's mouth (2), both arrived at, either
        // side of a boulder's doorway (1), each crossing of its edge
        // taking the boulder's word.
        let mut links = vec![
            way(0, 1, &["goron-bracelet"]),
            way(1, 0, &["goron-bracelet"]),
            way(1, 2, &["goron-bracelet"]),
            way(2, 1, &["goron-bracelet"]),
        ];
        assert!(drop_held(&mut links, &[0, 1, 2], &[0, 2]));
        let needs: Vec<usize> = links.iter().map(|l| l.needs.len()).collect();
        // Out of the doorway is free once in it, but in from either side
        // takes the bracelet.
        assert_eq!(needs, vec![1, 0, 0, 1]);
    }

    #[test]
    fn a_start_part_holds_nothing() {
        let mut links = vec![way(0, 1, &["smash"]), way(1, 0, &["smash"])];
        assert!(!drop_held(&mut links, &[0, 1], &[0, 1]));
    }

    /// The adult rides the bean the child planted on Death Mountain Trail
    /// up to the heart piece's ledge, by its soil's word.
    #[test]
    fn a_bean_ride_reaches_the_trails_heart_piece_ledge() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = crate::known::map::DEATH_MOUNTAIN_TRAIL_ADULT.get();
        let parts = parts(&romfs, game, map, Some(false)).unwrap();
        let ledge = [-40.6, 122.3, -26.3];
        let near = |p: [f32; 3]| (p[0] - ledge[0]).hypot(p[2] - ledge[2]) < 3.0;
        let rides: Vec<_> = (parts.links.iter())
            .filter(|l| l.via == Via::Ride && near(l.land))
            .map(|l| need(&BTreeSet::from([l.needs.clone()])))
            .collect();
        assert!(
            rides.contains(&"bean:18350441421271687772".to_owned()),
            "{rides:?}"
        );
    }
}
