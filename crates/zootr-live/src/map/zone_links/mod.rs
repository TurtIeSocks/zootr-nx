//! A map's floor zones joined by Link's moves (the clean slate, the
//! maintainer, 2026-12-18). Each way the nav graph finds from one zone to
//! another is a [`ZoneLink`], with the need its move takes
//! ([`Via::tool`]). Zones joined both ways by moves that need nothing are
//! one part: a stretch Link walks freely once inside, as the maintainer
//! draws them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3};

use super::objects::{edge, holds, zone_of};
use super::room_links::{Crossing, crossings, walled_tops};
use super::zones::{Floor, Gates, Surface, sealed, through};
use crate::beans::rides::NEAR;
use crate::derive::rooms::beans::ride_offs;
use crate::derive::rooms::buildings::{self, Insides};
use crate::door_keys::doors as lockable;
use crate::known::actor;
use crate::nav::climb::Climb;
use crate::nav::graph::{CLIMB_REACH, Cross, Graph, Hop};
use crate::nav::limits::limits;
use crate::nav::water::Water;
use crate::rules::Book;
use crate::rules::kinds::Sets;
use crate::rules::rooms::{BEAN, Via};
use crate::warp::placements_in;

mod drawn;
pub use drawn::{Drawn, DrawnCheck, DrawnLink, placed_at};
mod gates;
pub use gates::passes;
use gates::{Gate, counted, gates, keyed, kind_needs, past, up_past};
mod grottos;
use grottos::grottos;
mod held;
use held::drop_held;
mod lens;
use lens::Lens;
mod needs;
use needs::DIVE;
pub use needs::{Needs, need, reach_need};
mod paths;
pub(crate) use paths::strong;
use paths::{parted, reach, way};
mod states;
use states::{held, settled, states};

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

/// The ability word going `via` takes in the clean slate: a jump's is
/// `hover-jump`, as the maintainer's drawn needs write every gap he
/// jumps, since the Hover Boots float further than he jumps, and a
/// hover's `hover-boots`. The old derive keeps [`Via::tool`]'s `jump`.
fn word(via: Via) -> Option<&'static str> {
    match via {
        Via::Jump => Some("hover-jump"),
        _ => via.tool(),
    }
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

/// A map's zones, the links between them and the parts they make.
pub struct Parts {
    pub floor: Floor,
    pub links: Vec<ZoneLink>,
    /// Each zone's part.
    pub part: Vec<usize>,
    pub count: usize,
    /// The zones Link arrives in: a start marker stands in each.
    pub starts: Vec<usize>,
    /// Each flag that redraws the map, with what each way of setting it
    /// takes: the links only it makes carry one of them.
    pub states: Vec<(String, Vec<Needs>)>,
}

/// `map`'s [`Parts`], Link a child or not where `child` says.
pub fn parts(romfs: &Romfs, game: &Path, map: &str, child: Option<bool>) -> Result<Parts> {
    parts_by(romfs, game, map, child, false)
}

/// `map`'s [`Parts`] for a dungeon both ages enter, read at the child's
/// reach (`child`), whose every jump, hover and climb the adult makes
/// too, or else the adult's. A crawl, which only the child fits, names
/// `child` either way.
pub fn parts_both(romfs: &Romfs, game: &Path, map: &str, child: bool) -> Result<Parts> {
    parts_by(romfs, game, map, Some(child), true)
}

/// [`parts`], the age's own word kept where `both` ages enter.
fn parts_by(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    child: Option<bool>,
    both: bool,
) -> Result<Parts> {
    let book = Book::load()?;
    let named = |sets| {
        let needs = kind_needs(&book, sets, false);
        move |name: &str| needs.contains_key(&murmur3(name.as_bytes()))
    };
    let cut = Gates {
        opens: &named(Sets::Opens),
        beaten: &named(Sets::Defeat),
    };
    let placed = placements_in(romfs, map)?;
    let states = states(romfs, game, map, &placed)?;
    let drained: Vec<&[Water]> = states.iter().map(|s| s.waters.as_slice()).collect();
    let mut floor = Floor::as_age(romfs, game, map, child, cut, &drained)?;
    let foes = gates(&book, &placed, Sets::Defeat);
    let counted = counted(romfs, map, &book, &placed)?;
    // A lens object that disappears takes the Lens by where it lies, not
    // by its anchor: a fake wall Link walks through, a hole he drops down
    // or walks beside.
    let lens = Lens::of(&floor);
    let gates: Vec<Gate> = (gates(&book, &placed, Sets::Opens).into_iter())
        .filter(|g| !g.hash.is_some_and(|h| lens.fake(h)))
        .chain(keyed(&floor.level))
        .collect();
    // A crawl's `child` is no need in a child's map, nor `adult` in his,
    // but it is where both ages enter.
    let age = match (both, floor.level.child) {
        (true, _) => None,
        (false, true) => Some("child"),
        (false, false) => Some("adult"),
    };
    // The map paints it water: a water box also spans dry floor (the
    // Great Fairy's fountain, the moat's over the road in).
    let painted_wet = |z: usize| floor.zones[z].surface == Surface::Water;
    let doorways: BTreeSet<u64> = floor.zones.iter().filter_map(|z| z.doorway).collect();
    let links = {
        let graph = floor.level.graph();
        // A building's inside is entered by its door alone.
        let navmesh = floor.level.floors.unwrap_or(floor.level.mesh.faces.len());
        let ins = buildings::ways_in(&floor.level.placed);
        let insides = Insides::of(&graph, &floor.level.doorways, navmesh, &ins);
        let outside = insides.outside();
        // Each zone's building. A face with no zone of its own, a scrap
        // the fine cut round a door leaves, takes the zone its floor walks
        // into, so a move is judged by its zones as well as its faces.
        let mut building: Vec<Option<&str>> = vec![None; floor.zones.len()];
        for (f, z) in floor.zone.iter().enumerate() {
            if let (Some(z), Some(b)) = (z, insides.of_face(f)) {
                building[*z] = Some(b);
            }
        }
        let apart = |from: usize, to: usize, by: Option<u64>| {
            building[from] != building[to] && !by.is_some_and(|h| insides.opens(h))
        };
        let mut seen = BTreeSet::new();
        let mut links: Vec<ZoneLink> = vec![];
        // A scrap of a water's top is afloat: it belongs to the water it
        // runs into, never the floor beside it (the Well's moat at the
        // scrub's nook).
        let wet: Vec<Option<usize>> = (floor.zone.iter())
            .map(|z| z.filter(|&z| painted_wet(z)))
            .collect();
        let zone = |graph: &Graph, f: usize, at: [f32; 3]| {
            let zones = if floor.level.on_sheet(f) {
                &wet
            } else {
                &floor.zone
            };
            (floor.zone[f])
                .or_else(|| walked_zone(graph, zones, f))
                .or_else(|| level_zone(graph, zones, at))
        };
        let jump = limits().level_jump_of(floor.level.child);
        let hover = limits().hover_of(floor.level.child);
        // A wall over a climb's top stands whatever floor he starts up
        // from, and whatever a flag does to the water at its foot: the
        // Well's block under the scrub's nook, once its moat sinks.
        let shut = walled_tops(&graph, &floor.level.climbs);
        let walled = |c: &Crossing| c.by.is_some_and(|by| shut.contains(&(by, c.top())));
        let link = |graph: &Graph, c: &Crossing| -> Option<ZoneLink> {
            if c.via == Via::Climb && walled(c) {
                return None;
            }
            let by_door = (c.via == Via::Door).then_some(c.by).flatten();
            if insides.refuses(c.from, c.to, by_door) {
                return None;
            }
            let (from, to) = (zone(graph, c.from, c.leave)?, zone(graph, c.to, c.land)?);
            if apart(from, to, by_door) {
                return None;
            }
            // He doesn't crawl where he floats.
            if c.via == Via::Crawl && (graph.deep(c.leave) || graph.deep(c.land)) {
                return None;
            }
            // Nor pass a wall stood in a water's top, from one of its
            // faces to another.
            let afloat = floor.level.on_sheet(c.from) && floor.level.on_sheet(c.to);
            if afloat && graph.afloat_walled(c.from, c.to, c.leave, c.land) {
                return None;
            }
            // Landing afloat is a swim, whatever way he went in: on a
            // water's top. On a bed he floats over it's a dive: the Iron
            // Boots stand him on it. A climb off a bank is a swim too:
            // its foot stands in water he floats in, and the nav graph
            // joins its top to the shore he swims to it from (the Well's
            // moat, between its front bank and the centre's south strip).
            let ashore = c.ashore(&floor.level.climbs);
            let tool = match c.via {
                Via::Swim | Via::Dive | Via::Sink => word(c.via),
                _ if floor.level.on_sheet(c.to) => word(Via::Swim),
                _ if painted_wet(to) && graph.deep(c.land) => Some(DIVE),
                _ if ashore && !floor.level.on_sheet(c.from) => word(Via::Swim),
                _ => word(c.via),
            };
            let tool = tool.filter(|&t| Some(t) != age).map(str::to_owned);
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
            let unseen = lens.word(from, to, c.via, c.leave, c.land);
            // A building's door asks its key from outside.
            let keyed = (c.via == Via::Door)
                .then(|| c.by.filter(|h| outside.get(h) == Some(&c.from)))
                .flatten()
                .and_then(lockable::need);
            let needs: Needs = (tool.into_iter())
                .chain(keyed)
                .chain(past)
                .chain(on)
                .chain(unseen)
                .collect();
            (from != to).then_some(ZoneLink {
                from,
                to,
                via: c.via,
                leave: c.leave,
                land: c.land,
                by: c.by,
                needs,
            })
        };
        // Under a wall stood in a water's top he dives, with the scale
        // that takes him as deep as its foot: the grate across the Well's
        // west pool.
        let dive = |graph: &Graph, (h, deep): (Hop, f32)| -> Option<ZoneLink> {
            if insides.refuses(h.from, h.to, None) {
                return None;
            }
            let (from, to) = (zone(graph, h.from, h.leave)?, zone(graph, h.to, h.land)?);
            if apart(from, to, None) {
                return None;
            }
            let scale = limits().dive.word(deep)?;
            (from != to).then(|| ZoneLink {
                from,
                to,
                via: Via::Dive,
                leave: h.leave,
                land: h.land,
                by: None,
                needs: Needs::from([scale.to_owned()]),
            })
        };
        let moves = |graph: &Graph| -> Vec<ZoneLink> {
            let ways = crossings(graph, jump, hover);
            let dives = floor.level.sheets.map(|first| graph.dives(first));
            (ways.iter().filter_map(|c| link(graph, c)))
                .chain(dives.into_iter().flatten().filter_map(|d| dive(graph, d)))
                .collect()
        };
        let key = |l: &ZoneLink| (l.from, l.to, l.via, l.needs.clone());
        for l in moves(&graph) {
            if seen.insert(key(&l)) {
                links.push(l);
            }
        }
        // A move only a state makes takes the state's word: down onto
        // the Well's bed once its water is sunk, with no swim.
        for s in &states {
            let graph = floor.level.graph_in(&s.waters);
            let mut own = BTreeSet::new();
            for mut l in moves(&graph) {
                if !seen.contains(&key(&l)) && own.insert(key(&l)) {
                    l.needs.insert(s.held());
                    links.push(l);
                }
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
            let (Some(from), Some(to)) = (from, zone(&graph, off.face, off.way.1)) else {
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
    let links = lens.with_falls(links);
    // Where the game puts him back in a boss's room is no way in.
    let anchors = crate::world::anchors(romfs)?;
    let starts: Vec<usize> = {
        let graph = floor.level.graph();
        (placed.iter())
            .filter(|p| p.name == actor::START_POS.get())
            .filter(|p| !p.label.as_ref().is_some_and(|l| anchors.contains(l)))
            .filter_map(|p| {
                let face = graph.locate(p.pose.at).and_then(|s| floor.zone[s.face]);
                face.or_else(|| level_zone(&graph, &floor.zone, p.pose.at))
            })
            .collect()
    };
    // The Lens rules read the map as it lies before any state: a way on
    // that only a state makes is no way on yet.
    let (own, links): (Vec<ZoneLink>, Vec<ZoneLink>) = links.into_iter().partition(held);
    let mut links = lens.only_ways(&links, &starts);
    links.extend(own);
    // An enemy stops him at the doorway its block makes, and at the one a
    // counter seals until it's beaten. Its word comes after the Lens
    // rules, which read the floor as it lies: the Well's entrance is one
    // dead end up to its fake wall, Skulltula or not.
    let walls = sealed(romfs, &floor.level)?;
    for l in &mut links {
        let door = |z: usize| floor.zones[z].doorway;
        let crossed = |h: u64| (door(l.from) == Some(h)) != (door(l.to) == Some(h));
        let wall = |h: u64| walls.iter().find(|w| w.hash == Some(h));
        let sealed = |h: u64| crossed(h) || wall(h).is_some_and(|w| through(w, l.leave, l.land));
        let stopped = (foes.iter().filter(|f| f.hash.is_some_and(crossed)))
            .chain(counted.iter().filter(|c| c.hash.is_some_and(sealed)));
        let stopped: Vec<String> = stopped.map(|f| f.needs.clone()).collect();
        l.needs.extend(stopped);
    }
    let (links, states) = {
        let graph = floor.level.graph();
        let zone = |at: [f32; 3]| {
            let face = graph.locate(at).and_then(|s| floor.zone[s.face]);
            face.or_else(|| level_zone(&graph, &floor.zone, at))
        };
        settled(links, &states, &starts, zone)
    };
    // Floor the art leaves bare is kept where Link walks into it through
    // the doorway of a gate he gets to, or through a fake wall: the room
    // behind a cracked wall and the ladder out of Dead Hand's room, not
    // the mountain past the trail's edge.
    let zones = &floor.zones;
    let reached = reach(zones.len(), &links, |z| starts.contains(&z), |_| true);
    let unseen: BTreeSet<usize> = (links.iter())
        .filter(|l| reached[l.from] && zones[l.to].bare && lens.hidden(l))
        .map(|l| l.to)
        .collect();
    let way_in = |z: usize| reached[z] && zones[z].doorway.is_some() || unseen.contains(&z);
    let behind = reach(zones.len(), &links, way_in, |z| zones[z].bare);
    let new = floor.keep(|z, zone| !zone.bare || behind[z]);
    let mut links: Vec<ZoneLink> = (links.into_iter())
        .filter_map(|l| {
            let (from, to) = (new[l.from]?, new[l.to]?);
            Some(ZoneLink { from, to, ..l })
        })
        .collect();
    let starts: Vec<usize> = starts.iter().filter_map(|&z| new[z]).collect();
    let mut part = parted(floor.zones.len(), &links);
    while drop_held(&mut links, &part, &starts) {
        part = parted(floor.zones.len(), &links);
    }
    let count = part.iter().max().map_or(0, |m| m + 1);
    Ok(Parts {
        floor,
        links,
        part,
        count,
        starts,
        states,
    })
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

    /// [`way`] over its links.
    pub fn route(&self, a: usize, b: usize) -> Option<Vec<&ZoneLink>> {
        way(&self.links, a, b)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::graph::DROP_MIN;
    use crate::rules::rooms::LOCK;

    /// A gap he jumps takes `hover-jump`, as her drawn needs write it;
    /// every other way its own word.
    #[test]
    fn a_jump_takes_the_hover_jump_word() {
        assert_eq!(word(Via::Jump), Some("hover-jump"));
        assert_eq!(word(Via::Swim), Some("swim"));
        assert_eq!(word(Via::Walk), None);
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

    /// The windmill stands in Kakariko's own map, its floor running on
    /// from the street's: a child walks in from the street through its
    /// door alone, on its key, and back out freely.
    #[test]
    fn kakarikos_windmill_takes_its_key_from_the_street() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = crate::known::map::KAKARIKO_VILLAGE_CHILD.get();
        let parts = parts(&romfs, game, map, Some(true)).unwrap();
        // The village's own part is its largest.
        let areas = parts.areas();
        let street = (0..parts.count).max_by(|&a, &b| areas[a].total_cmp(&areas[b]));
        let street = street.expect("a part");
        let windmill = parts.at([-6.42, 104.62, 44.04]).expect("floor there");
        assert_ne!(street, windmill);
        let key = lockable::need(3511672705705312320);
        assert_eq!(parts.path_need(street, windmill), key);
        assert_eq!(parts.path_need(windmill, street).as_deref(), Some("always"));
    }

    /// No move the engine finds joins a building's inside to Kakariko's
    /// street: the House of Skulltula's floor runs on under its walls, and
    /// the cow pen behind Impa's House is reached from the street only by
    /// your link.
    #[test]
    fn kakarikos_buildings_are_entered_by_their_doors_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let maps = [
            (crate::known::map::KAKARIKO_VILLAGE_CHILD, true),
            (crate::known::map::KAKARIKO_VILLAGE_ADULT, false),
        ];
        for (map, child) in maps {
            let map = map.get();
            let parts = parts(&romfs, game, map, Some(child)).unwrap();
            let part = |at| parts.at(at).expect("floor there");
            let (a, b) = match child {
                true => ([-7.8, 104.6, 44.06], [-30.81, 102.9, 62.45]),
                false => ([-55.5, 104.8, 93.8], [-44.2, 108.0, 111.6]),
            };
            let (za, zb) = (parts.zone(a).expect("a"), parts.zone(b).expect("b"));
            let way = parts.route(za, zb).unwrap_or_default();
            assert_ne!(part(a), part(b), "{map}: the way in {way:?}");
        }
    }

    /// Kakariko's child map's parts, built once for the band tests, or
    /// none without the dump.
    fn kakariko() -> Option<&'static Parts> {
        static PARTS: std::sync::OnceLock<Option<Parts>> = std::sync::OnceLock::new();
        let parts = PARTS.get_or_init(|| {
            let romfs = crate::game::dev_dump()?;
            let game = Path::new(crate::game::DEV_DUMP);
            let map = crate::known::map::KAKARIKO_VILLAGE_CHILD.get();
            Some(parts(&romfs, game, map, None).unwrap())
        });
        parts.as_ref()
    }

    /// The jump or hover of `parts` from `leave` to `land`, each within a
    /// probe's rounding (0.1 m a coordinate).
    fn gap(parts: &Parts, leave: [f32; 3], land: [f32; 3]) -> Vec<&ZoneLink> {
        let near = |a: [f32; 3], b: [f32; 3]| crate::nav::graph::dist(a, b) < 0.2;
        (parts.links.iter())
            .filter(|l| matches!(l.via, Via::Jump | Via::Hover))
            .filter(|l| near(l.leave, leave) && near(l.land, land))
            .collect()
    }

    /// The gap from (-30.3, 107.2, 5.3) to (-29.9, 107.0, 3.4), 1.9 m
    /// wide and 0.2 m down: in the clear row, a jump.
    #[test]
    fn a_level_gap_in_the_clear_row_takes_hover_jump() {
        let Some(parts) = kakariko() else {
            return;
        };
        let found = gap(parts, [-30.3, 107.2, 5.3], [-29.9, 107.0, 3.4]);
        let [l] = &found[..] else {
            panic!("{found:?}");
        };
        assert_eq!(l.via, Via::Jump);
        assert!(l.needs.contains("hover-jump"), "{:?}", l.needs);
    }

    /// A level gap past the clear row, within the hover's figure: grey,
    /// the Hover Boots.
    #[test]
    fn a_level_gap_past_the_clear_row_takes_hover_boots() {
        let Some(parts) = kakariko() else {
            return;
        };
        let jump = limits().level_jump_of(true);
        let hover = limits().hover_of(true);
        let wide = |l: &&ZoneLink| {
            let w = (l.land[0] - l.leave[0]).hypot(l.land[2] - l.leave[2]);
            w > jump && w <= hover && (l.land[1] - l.leave[1]).abs() <= DROP_MIN
        };
        let gaps = |l: &&ZoneLink| matches!(l.via, Via::Jump | Via::Hover);
        let found: Vec<&ZoneLink> = parts.links.iter().filter(gaps).filter(wide).collect();
        assert!(!found.is_empty());
        for l in found {
            assert_eq!(l.via, Via::Hover, "{l:?}");
            assert!(l.needs.contains("hover-boots"), "{l:?}");
        }
    }

    /// The leap from (-23.1, 104.3, 41.4) to (-21.7, 99.3, 37.9), 5.0 m
    /// down and 3.8 m out: grey, the Hover Boots.
    #[test]
    fn a_leap_takes_hover_boots() {
        let Some(parts) = kakariko() else {
            return;
        };
        assert_eq!(word(Via::Hover), Some("hover-boots"));
        let found = gap(parts, [-23.1, 104.3, 41.4], [-21.7, 99.3, 37.9]);
        let [l] = &found[..] else {
            panic!("{found:?}");
        };
        assert_eq!(l.via, Via::Hover);
        assert!(l.needs.contains("hover-boots"), "{:?}", l.needs);
    }

    /// The gap from (-87.0, 100.2, 30.0) to (-86.8, 102.0, 28.5), 1.5 m
    /// wide and 1.8 m up: it lands higher than level, so no link.
    #[test]
    fn a_gap_landing_above_level_has_no_link() {
        let Some(parts) = kakariko() else {
            return;
        };
        let found = gap(parts, [-87.0, 100.2, 30.0], [-86.8, 102.0, 28.5]);
        assert!(found.is_empty(), "{found:?}");
    }

    /// The Well's parts for a child, or none without the dump.
    pub(super) fn well() -> Option<Parts> {
        let romfs = crate::game::dev_dump()?;
        let game = Path::new(crate::game::DEV_DUMP);
        let map = crate::known::map::BOTTOM_OF_THE_WELL.get();
        Some(parts(&romfs, game, map, Some(true)).unwrap())
    }

    /// A crawl names `child` in a dungeon both ages enter, read at the
    /// child's reach (the Deku Tree's), and no age in the Well, which only
    /// he enters.
    #[test]
    fn a_crawl_names_child_where_both_ages_enter() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let deku = crate::known::flag::INSIDE_THE_DEKU_TREE.get();
        let deku = parts_both(&romfs, game, deku, true);
        let child = |p: &Parts| -> Vec<bool> {
            (p.links.iter())
                .filter(|l| l.via == Via::Crawl)
                .map(|l| l.needs.contains("child"))
                .collect()
        };
        let deku = child(&deku.unwrap());
        assert!(!deku.is_empty() && deku.iter().all(|&c| c), "{deku:?}");
        let well = child(&well().unwrap());
        assert!(!well.is_empty() && well.iter().all(|&c| !c), "{well:?}");
    }

    /// The Well's front bank and its centre's south strip lie either side
    /// of the moat, at one height. A climb's block stands in the water
    /// under the strip. Off the bank he swims to it, or walks the bed to
    /// it in the Iron Boots, or jumps the moat, or hovers over it where
    /// the gap is grey: never a walk.
    #[test]
    fn the_wells_centre_is_no_walk_from_its_front_bank() {
        let Some(parts) = well() else {
            return;
        };
        let part = |at| parts.at(at).expect("floor there");
        let (bank, strip) = (part([3.8, 100.0, 1.8]), part([0.0, 100.1, -4.0]));
        let need = parts.path_need(bank, strip).expect("a way over");
        let ways: BTreeSet<&str> = need.split(" or ").collect();
        let ways_over = ["dive", "hover-boots", "hover-jump", "swim"];
        assert_eq!(ways, BTreeSet::from(ways_over));
    }

    /// The grate across the Well's west pool stands in a face of the
    /// pool's top, and keeps a swimmer on his side of it. Its foot stands
    /// 7.3 m under the top: only the Gold Scale dives under it.
    #[test]
    fn the_wells_west_pool_parts_at_its_grate() {
        let Some(parts) = well() else {
            return;
        };
        let part = |at| parts.at(at).expect("water there");
        let (east, west) = (part([-30.0, 99.9, -18.5]), part([-35.0, 99.9, -18.5]));
        assert_ne!(east, west);
        let gold = Some("item:silver-scale*2");
        assert_eq!(parts.path_need(east, west).as_deref(), gold);
        assert_eq!(parts.path_need(west, east).as_deref(), gold);
    }

    /// The Lullaby sinks the west pool's top some 5 m, to lie as a zone
    /// either side of the grate, which still stands in it. Each is swum
    /// only once the song is played, off the banks over it. The grate's
    /// foot is then 2.1 m under the top, and any swimmer dives under it.
    #[test]
    fn the_wells_west_pool_sinks_with_its_lullaby() {
        let Some(parts) = well() else {
            return;
        };
        // The grate stands at x -33.
        let sunk = |east: bool| {
            (parts.floor.zones.iter())
                .position(|z| (z.label[1] - 94.7).abs() < 0.1 && (z.label[0] > -33.0) == east)
                .expect("a sunk top there")
        };
        let (east, west) = (sunk(true), sunk(false));
        for (side, other) in [(east, west), (west, east)] {
            let onto = || parts.links.iter().filter(|l| l.to == side);
            let (across, down): (Vec<_>, Vec<_>) = onto().partition(|l| l.from == other);
            assert!(!across.is_empty());
            assert!(across.iter().all(|l| l.via == Via::Dive), "{across:?}");
            assert!(down.iter().any(|l| l.via == Via::Drop));
            let sung = |l: &&ZoneLink| {
                ["swim", "zeldas-lullaby"]
                    .iter()
                    .all(|w| l.needs.contains(*w))
            };
            assert!(down.iter().all(sung), "{down:?}");
        }
    }

    /// The Skulltula over the Well's way in stops a child until he kills
    /// it, with no Lens for the fake wall behind it, and the way back out
    /// past it is free.
    #[test]
    fn the_wells_way_in_takes_its_skulltula() {
        let Some(parts) = well() else {
            return;
        };
        let part = |at| parts.at(at).expect("floor there");
        let (start, past) = (part([0.0, 100.0, 25.0]), part([-2.0, 100.0, 14.0]));
        let need = |a, b| parts.path_need(a, b);
        assert_eq!(need(start, past).as_deref(), Some("kill-skulltula"));
        assert_eq!(need(past, start).as_deref(), Some("always"));
    }

    /// Each of the Well's two locked rooms opens from the corridor on its
    /// own door's key, and the way back out is free.
    #[test]
    fn the_wells_locked_rooms_take_their_keys() {
        let Some(parts) = well() else {
            return;
        };
        let part = |at| parts.at(at).expect("floor there");
        let hall = part([0.9, 100.0, -15.9]);
        let rooms = [[-7.6, 100.0, -28.0], [9.0, 100.0, -25.5]].map(part);
        let keys = rooms.map(|room| parts.path_need(hall, room).expect("a way in"));
        assert!(keys.iter().all(|k| k.starts_with(LOCK)), "{keys:?}");
        assert_ne!(keys[0], keys[1]);
        for room in rooms {
            assert_eq!(parts.path_need(room, hall).as_deref(), Some("always"));
        }
    }

    /// The enemy counter across the mouth of Dead Hand's room holds Link
    /// in until he's beaten, the way back in from the ledges behind it is
    /// free, and the marker the game puts Link back at in there is no way
    /// into the Well.
    #[test]
    fn the_wells_dead_hand_holds_link_in_his_room() {
        let Some(parts) = well() else {
            return;
        };
        let part = |at| parts.at(at).expect("floor there");
        let (room, ledge) = (part([0.0, 92.3, -105.0]), part([10.0, 96.3, -85.5]));
        let need = |a, b| parts.path_need(a, b);
        assert_eq!(need(room, ledge).as_deref(), Some("kill-dead-hand"));
        assert_eq!(need(ledge, room).as_deref(), Some("always"));
        assert!(parts.starts.iter().all(|&z| parts.part[z] != room));
    }
}
