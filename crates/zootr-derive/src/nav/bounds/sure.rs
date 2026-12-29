//! The floor whose part of the logic is beyond doubt, for putting
//! something on it that a rule then asks for. [`parts::label`] gives every
//! face a part, the nearest's, so a house's runs out of its door onto the
//! street and a check's runs down the ledge it stands on. Here a face has
//! one only where the walk from that part's own spot goes both ways, meets
//! no door and no way out of the map, and is much the shortest.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

use anyhow::Result;
use ounce_formats::vec3::{dist, flat};
use ounce_romfs::Romfs;

use super::parts::{self, Far, Part};
use super::rooms_on;
use crate::nav::graph::{Arc, Cross, Graph, Via};
use crate::nav::shape::{Part as Piece, Solid, solid};
use crate::nav::{Level, kinds};
use zootr_game::known::actor;
use zootr_game::placed::Map;
use zootr_game::world::{Era, eras_of};
use zootr_ids::dungeon::Dungeon;
use zootr_logic::rules::rooms::{Key, MAIN, Part as PartEntry, Room, part_of, spot};
use zootr_logic::rules::{Book, Ctx};

/// How near a door's placement, flat and in height, a step from face to
/// face goes through it, in m.
const DOORWAY: f32 = 1.5;
/// How many times further than its own part's spot every other's has to
/// be for a face to be surely the nearest's.
const SURELY: f32 = 3.0;

/// An `Area`'s shape before its placement scales it: it reaches its scale
/// each way and stands on its placement, both measured in the game. Its top
/// isn't, so it's as tall as it's wide, and Link's body meets one a little
/// over his feet.
const AREA: ([f32; 3], [f32; 3]) = ([-1.0, -0.5, -1.0], [1.0, 2.0, 1.0]);

/// What says a face is in a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Says {
    /// The part's own spot, or an arrival in it.
    Spot,
    /// A placement the game numbers its room for, which can stand in
    /// another part of the room.
    Number,
    /// A check it reaches, which can stand on a ledge over it.
    Check,
}

/// A face a part claims, and what says so.
#[derive(Clone, Copy, Debug)]
pub struct Claim {
    pub face: usize,
    pub part: Part,
    pub says: Says,
}

/// A map's faces whose part is sure, and the parts logic reaches there
/// with every item, by age.
pub struct Sure {
    pub parts: Vec<Option<Part>>,
    pub reached: BTreeMap<Era, BTreeSet<Part>>,
    /// The boxes that take Link out of the map ([`ways_out`]).
    pub outs: Vec<Solid>,
}

impl Sure {
    /// `level`'s, by `book`'s room files.
    pub fn of(romfs: &Romfs, level: &Level, graph: &Graph, book: &Book) -> Result<Self> {
        let rooms = rooms_on(book, &level.map);
        // Only a dungeon's map numbers its placements' rooms.
        let map = Map::open(romfs, &level.map)?;
        let numbered = match rooms.iter().any(|r| Dungeon::from_name(&r.node).is_some()) {
            true => map.rooms(),
            false => HashMap::new(),
        };
        let claims = claims(graph, level, &rooms, &numbered);
        let doors: Vec<[f32; 3]> = (level.placed.iter())
            .filter(|p| kinds::is_door(&p.name))
            .map(|p| p.pose.at)
            .collect();
        let ctxs = Ctx::for_checks().at_levels(&book.places, &level.map);
        let every = parts::every_item(book, &ctxs, &rooms)?;
        let mut reached = BTreeMap::new();
        for era in eras_of(&level.map) {
            reached.insert(era, parts::reached(book, &ctxs, &rooms, &every, era)?);
        }
        let outs = ways_out(&map);
        Ok(Self {
            parts: surely(graph, &strolls(graph, &doors, &outs), &claims),
            reached,
            outs,
        })
    }
}

/// Every face of `level`'s floor a part of `rooms` claims.
fn claims(
    graph: &Graph,
    level: &Level,
    rooms: &[&Room],
    numbered: &HashMap<u64, u32>,
) -> Vec<Claim> {
    let mut out = vec![];
    let mut claim = |at: [f32; 3], part: Part, says: Says| {
        out.extend((graph.locate(at)).map(|s| Claim {
            face: s.face,
            part,
            says,
        }));
    };
    for r in rooms {
        let room = r.file.room;
        for p in r.file.part.iter().filter(|p| met(graph, level, r, p)) {
            claim(p.at.0, (room, p.key), Says::Spot);
        }
        for (at, key) in arrivals(level, r) {
            claim(at, (room, key), Says::Spot);
        }
        for p in &level.placed {
            let at = p.pose.at;
            let lies = r.file.check.iter().filter(|c| !c.fetched);
            for c in lies.filter(|c| Some(c.hash) == p.hash) {
                claim(at, (room, part_of(c.part)), Says::Check);
            }
            if p.hash.and_then(|h| numbered.get(&h)) == Some(&room) {
                claim(at, (room, MAIN), Says::Number);
            }
        }
    }
    out
}

/// Where Link arrives in `r`, and the part he's then in.
fn arrivals<'a>(level: &'a Level, r: &'a Room) -> impl Iterator<Item = ([f32; 3], Key)> + 'a {
    (level.placed.iter())
        .filter(|p| p.name == actor::START_POS.get())
        .filter_map(|p| Some((p.pose.at, spot(&level.map, p.label.as_deref()?))))
        .flat_map(|(at, hash)| {
            (r.file.arrival.iter())
                .filter(move |a| a.hash == hash)
                .map(move |a| (at, part_of(a.part)))
        })
}

/// Whether Link gets to `part`'s own spot from an arrival in it, by any way
/// the floor has. One drawn on a hill he only sees holds the whole hill. A
/// part with no arrival has nothing to say.
fn met(graph: &Graph, level: &Level, r: &Room, part: &PartEntry) -> bool {
    let from: Vec<usize> = (arrivals(level, r))
        .filter(|&(_, key)| key == part.key)
        .filter_map(|(at, _)| Some(graph.locate(at)?.face))
        .collect();
    let Some(own) = graph.locate(part.at.0) else {
        return false;
    };
    from.is_empty() || routed(graph, from).contains(&own.face)
}

/// Every face there's a way to from one of `from`.
fn routed(graph: &Graph, from: Vec<usize>) -> BTreeSet<usize> {
    let mut seen: BTreeSet<usize> = from.iter().copied().collect();
    let mut todo = from;
    while let Some(f) = todo.pop() {
        let next = graph.arcs[f].iter().map(|a| a.to);
        todo.extend(next.filter(|&to| seen.insert(to)));
    }
    seen
}

/// The boxes that take Link out of `map` as he walks into them: the areas
/// run by one graph with the actor that sends him. The floor goes on past
/// some, out to scenery he only sees.
fn ways_out(map: &Map) -> Vec<Solid> {
    let placed = map.placements();
    let by: HashMap<u64, _> = (placed.iter()).filter_map(|p| Some((p.hash?, p))).collect();
    let (min, max) = AREA;
    let piece = Piece {
        kind: String::new(),
        min,
        max,
        points: vec![],
    };
    let sends = actor::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR.get();
    (map.grouped().iter())
        .map(|group| group.iter().filter_map(|h| by.get(h)).collect::<Vec<_>>())
        .filter(|group| group.iter().any(|p| p.name == sends))
        .flatten()
        .filter(|p| p.name == actor::AREA.get())
        .map(|p| solid(&piece, p))
        .collect()
}

/// Each face's neighbours Link walks to and back from, no door between and
/// none of `outs` in the way.
fn strolls(graph: &Graph, doors: &[[f32; 3]], outs: &[Solid]) -> Vec<Vec<usize>> {
    let out_by = |a: [f32; 3], b: [f32; 3]| {
        (outs.iter()).any(|o| {
            let level = a[1].min(b[1]) <= o.high && a[1].max(b[1]) >= o.low;
            level && o.over([a[0], a[2]], [b[0], b[2]]).is_some()
        })
    };
    let through = |p: [f32; 3]| {
        (doors.iter()).any(|&d| flat(d, p) < DOORWAY && (d[1] - p[1]).abs() < 2.0 * DOORWAY)
    };
    let open = |f: usize, arc: &Arc| {
        let (from, to) = match &arc.cross {
            Cross::Edge([a, b]) => [std::array::from_fn(|k| (a[k] + b[k]) / 2.0); 2].into(),
            // A step up one way and a drop the other is a low ledge.
            Cross::Link {
                via: Via::Walk | Via::Step | Via::Drop,
                from,
                to,
            } => (*from, *to),
            Cross::Link { .. } => return false,
        };
        let legs = [graph.centers[f], from, to, graph.centers[arc.to]];
        !through(from) && !through(to) && !legs.windows(2).any(|leg| out_by(leg[0], leg[1]))
    };
    let out: Vec<BTreeSet<usize>> = (graph.arcs.iter())
        .enumerate()
        .map(|(f, arcs)| arcs.iter().filter(|a| open(f, a)).map(|a| a.to).collect())
        .collect();
    (out.iter().enumerate())
        .map(|(f, to)| {
            (to.iter().copied())
                .filter(|&t| t != f && out[t].contains(&f))
                .collect()
        })
        .collect()
}

/// How far each face is by `near` from the nearest of `from`.
fn far(graph: &Graph, near: &[Vec<usize>], from: impl Iterator<Item = usize>) -> Vec<f32> {
    let mut best = vec![f32::INFINITY; near.len()];
    let mut heap = BinaryHeap::new();
    for f in from {
        best[f] = 0.0;
        heap.push(Reverse((Far(0.0), f)));
    }
    while let Some(Reverse((Far(d), f))) = heap.pop() {
        if d > best[f] {
            continue;
        }
        for &to in &near[f] {
            let next = d + dist(graph.centers[f], graph.centers[to]);
            if next < best[to] {
                best[to] = next;
                heap.push(Reverse((Far(next), to)));
            }
        }
    }
    best
}

/// Each face's part where one of `claims` holds it surely: walked to from
/// that part's spot, [`SURELY`] times nearer than from any other claim's.
/// Where a walk has no spot of its room, a room's numbered placements hold
/// it for the room's main part, on the biggest such walk alone.
fn surely(graph: &Graph, near: &[Vec<usize>], claims: &[Claim]) -> Vec<Option<Part>> {
    let n = near.len();
    let walks = walks(near);
    let mut by: BTreeMap<(Part, Says), Vec<usize>> = BTreeMap::new();
    for c in claims {
        by.entry((c.part, c.says)).or_default().push(c.face);
    }
    // The rooms with a spot on each walk, and the rooms' numbered walks.
    let spotted: BTreeSet<(usize, u32)> = (claims.iter())
        .filter(|c| c.says == Says::Spot)
        .map(|c| (walks[c.face], c.part.0))
        .collect();
    let mut size: BTreeMap<usize, usize> = BTreeMap::new();
    for &w in &walks {
        *size.entry(w).or_default() += 1;
    }
    let mut main: BTreeMap<u32, usize> = BTreeMap::new();
    for c in claims.iter().filter(|c| c.says == Says::Number) {
        let walk = walks[c.face];
        let kept = main.entry(c.part.0).or_insert(walk);
        if size[&walk] > size[&*kept] {
            *kept = walk;
        }
    }
    // The nearest claim on each face, and how near the next part's is.
    let mut first: Vec<(f32, Option<(Part, Says)>)> = vec![(f32::INFINITY, None); n];
    let mut second = vec![f32::INFINITY; n];
    for (&(part, says), faces) in &by {
        for (f, d) in far(graph, near, faces.iter().copied())
            .into_iter()
            .enumerate()
        {
            let same = first[f].1.is_some_and(|(p, _)| p == part);
            if d < first[f].0 {
                if !same {
                    second[f] = first[f].0;
                }
                first[f] = (d, Some((part, says)));
            } else if !same {
                second[f] = second[f].min(d);
            }
        }
    }
    (0..n)
        .map(|f| {
            let (d, claim) = first[f];
            let (part, says) = claim?;
            let holds = match says {
                Says::Spot => true,
                Says::Number => {
                    !spotted.contains(&(walks[f], part.0)) && main.get(&part.0) == Some(&walks[f])
                }
                Says::Check => false,
            };
            (holds && d * SURELY < second[f]).then_some(part)
        })
        .collect()
}

/// Each face's walk by `near`: the lowest face it can stroll to.
fn walks(near: &[Vec<usize>]) -> Vec<usize> {
    let mut walk = vec![usize::MAX; near.len()];
    for f in 0..near.len() {
        if walk[f] != usize::MAX {
            continue;
        }
        walk[f] = f;
        let mut todo = vec![f];
        while let Some(g) = todo.pop() {
            for &to in &near[g] {
                if walk[to] == usize::MAX {
                    walk[to] = f;
                    todo.push(to);
                }
            }
        }
    }
    walk
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};

    const B: Key = Key(1);

    /// Three floors 10 m long in a row, a door between the last two.
    fn row() -> ounce_formats::NavMesh {
        mesh(&[
            quad(0.0, 0.0, 10.0, 4.0, 0.0),
            quad(10.0, 0.0, 20.0, 4.0, 0.0),
            quad(20.0, 0.0, 30.0, 4.0, 0.0),
        ])
    }

    fn claim(face: usize, part: Part, says: Says) -> Claim {
        Claim { face, part, says }
    }

    #[test]
    fn a_part_ends_at_a_door_and_where_another_is_as_near() {
        let m = row();
        let graph = Graph::build(&m, &[], 0.0);
        let at = |x: f32| graph.locate([x, 0.0, 2.0]).unwrap().face;
        let faces = [at(5.0), at(15.0), at(25.0)];
        let (street, house) = ((1, MAIN), (1, B));
        let near = strolls(&graph, &[[20.0, 0.0, 2.0]], &[]);
        let one = [claim(faces[0], street, Says::Spot)];
        let parts = surely(&graph, &near, &one);
        assert_eq!(faces.map(|f| parts[f]), [Some(street), Some(street), None]);
        let two = [one[0], claim(faces[1], house, Says::Check)];
        let parts = surely(&graph, &near, &two);
        assert_eq!(faces.map(|f| parts[f]), [Some(street), None, None]);
    }

    /// The navmesh runs on past the way out, to floor he never stands on.
    #[test]
    fn a_part_ends_at_a_way_out_of_the_map() {
        let m = row();
        let graph = Graph::build(&m, &[], 0.0);
        let at = |x: f32| graph.locate([x, 0.0, 2.0]).unwrap().face;
        let wide = |x: f32, low: f32| Solid {
            name: String::new(),
            hash: None,
            ring: vec![[x, -1.0], [x + 1.0, -1.0], [x + 1.0, 5.0], [x, 5.0]],
            low,
            high: low + 3.0,
        };
        let street = [claim(at(5.0), (1, MAIN), Says::Spot)];
        let past = |out: Solid| {
            let parts = surely(&graph, &strolls(&graph, &[], &[out]), &street);
            [at(5.0), at(15.0), at(25.0)].map(|f| parts[f].is_some())
        };
        assert_eq!(past(wide(17.0, -1.0)), [true, true, false]);
        assert_eq!(past(wide(17.0, 6.0)), [true; 3], "over his head");
    }

    /// Played: he walked on at the first spot, and the next step took him to
    /// Hyrule Field.
    #[test]
    fn a_way_out_takes_link_where_the_game_does() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let map = Map::open(&romfs, zootr_game::known::map::GERUDO_VALLEY_CHILD).unwrap();
        let outs = ways_out(&map);
        let out = |at: [f32; 2]| outs.iter().any(|o| o.touches(at, 0.0));
        assert_eq!([[77.4, 29.3], [78.1, 30.8]].map(out), [false, true]);
    }

    #[test]
    fn a_numbered_placement_holds_a_walk_only_where_its_room_has_no_spot() {
        let m = row();
        let graph = Graph::build(&m, &[], 0.0);
        let at = |x: f32| graph.locate([x, 0.0, 2.0]).unwrap().face;
        let near = strolls(&graph, &[[20.0, 0.0, 2.0]], &[]);
        let number = claim(at(5.0), (3, MAIN), Says::Number);
        assert_eq!(surely(&graph, &near, &[number])[at(5.0)], Some((3, MAIN)));
        let spot = claim(at(15.0), (3, B), Says::Spot);
        let parts = surely(&graph, &near, &[number, spot]);
        assert_eq!(parts[at(5.0)], None);
        assert_eq!(parts[at(15.0)], Some((3, B)));
    }
}
