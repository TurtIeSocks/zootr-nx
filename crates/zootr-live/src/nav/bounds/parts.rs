//! The room file parts a map's faces stand in, and the parts logic
//! reaches from the map's ways in (dev where spec).

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

use anyhow::Result;

use crate::nav::Far;
use crate::nav::graph::{Cross, Graph, Via, dist};
use crate::rules::rooms::{Key, MAIN, Room, part_of};
use crate::rules::{Book, Ctx, Have, Need};
use crate::world::Era;

/// A room and one of its parts.
pub type Part = (u32, Key);

/// How much further than a part's own spot a room's numbered placement
/// seeds its main part from, in m: a placement can stand in another part
/// of its room, whose spot then wins the floor round it.
pub const NUMBERED: f32 = 5.0;

/// A face a part's floor holds, and how far it starts from the floor's
/// nearest point of that part ([`NUMBERED`] for a guess).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seed {
    pub face: usize,
    pub part: Part,
    pub head: f32,
}

/// How much further a way over a link (a drop, a climb, a crawl, a swim)
/// counts than its length, in m: more than any walk, so a seed takes all
/// the floor it walks to before any it only drops or climbs to.
const LEAP: f32 = 1000.0;

/// Each face's neighbours by any arc but a door, both ways, as derive's
/// rooms spread: a ledge whose only arc is a drop off it is still its
/// room's. Each carries what the way costs beyond its length: [`LEAP`]
/// unless Link walks it.
fn walks(graph: &Graph) -> Vec<Vec<(usize, f32)>> {
    let mut near = vec![vec![]; graph.centers.len()];
    for (from, arcs) in graph.arcs.iter().enumerate() {
        for arc in arcs {
            let extra = match arc.cross {
                Cross::Link {
                    via: Via::Door(_), ..
                } => continue,
                Cross::Edge(_)
                | Cross::Link {
                    via: Via::Walk | Via::Step,
                    ..
                } => 0.0,
                Cross::Link { .. } => LEAP,
            };
            if arc.to != from {
                near[from].push((arc.to, extra));
                near[arc.to].push((from, extra));
            }
        }
    }
    near
}

/// Each face's part: the part of the nearest seed, by walking first
/// ([`LEAP`]). On an area's
/// map (`main` its room), the biggest walk no seed reaches is the room's
/// main part, as derive keeps the biggest walk the room's own. A face no
/// seed reaches is in no part.
pub fn label(graph: &Graph, seeds: &[Seed], main: Option<u32>) -> Vec<Option<Part>> {
    let near = walks(graph);
    let n = graph.centers.len();
    let mut best = vec![f32::INFINITY; n];
    let mut part: Vec<Option<Part>> = vec![None; n];
    let mut heap = BinaryHeap::new();
    for s in seeds.iter().filter(|s| s.face < n) {
        if s.head < best[s.face] {
            best[s.face] = s.head;
            part[s.face] = Some(s.part);
            heap.push(Reverse((Far(s.head), s.face)));
        }
    }
    while let Some(Reverse((Far(d), f))) = heap.pop() {
        if d > best[f] {
            continue;
        }
        for &(to, extra) in &near[f] {
            let next = d + extra + dist(graph.centers[f], graph.centers[to]);
            if next < best[to] {
                best[to] = next;
                part[to] = part[f];
                heap.push(Reverse((Far(next), to)));
            }
        }
    }
    if let Some(room) = main {
        let biggest = (0..n)
            .filter(|&f| part[f].is_none())
            .fold((vec![], vec![false; n]), |(biggest, mut seen), f| {
                if seen[f] {
                    return (biggest, seen);
                }
                let (mut walk, mut todo) = (vec![], vec![f]);
                seen[f] = true;
                while let Some(g) = todo.pop() {
                    walk.push(g);
                    for &(h, _) in &near[g] {
                        if !seen[h] && part[h].is_none() {
                            seen[h] = true;
                            todo.push(h);
                        }
                    }
                }
                match walk.len() > biggest.len() {
                    true => (walk, seen),
                    false => (biggest, seen),
                }
            })
            .0;
        for f in biggest {
            part[f] = Some((room, MAIN));
        }
    }
    part
}

/// Every item a need of `rooms` names at any of `ctxs` (one per water
/// level, [`Ctx::at_levels`]), many times over: what "with every item"
/// holds.
pub fn every_item(book: &Book, ctxs: &[Ctx], rooms: &[&Room]) -> Result<Have> {
    fn add(need: &Need, have: &mut Have) {
        match need {
            Need::Items { actors, .. } => {
                for a in actors {
                    have.items.insert(a.clone(), 99);
                }
            }
            Need::All(needs) | Need::Any(needs) => needs.iter().for_each(|n| add(n, have)),
            _ => {}
        }
    }
    let mut have = Have::default();
    for r in rooms {
        let exprs = (r.file.link.iter().map(|l| &l.expr))
            .chain(r.file.flag.iter().map(|f| &f.expr))
            .chain(r.file.bean.iter().map(|b| &b.expr))
            .chain(r.file.rupee.iter().map(|b| &b.expr));
        for e in exprs {
            for ctx in ctxs {
                add(&book.need(e, ctx)?, &mut have);
            }
        }
    }
    Ok(have)
}

/// The parts of `rooms` logic reaches at `era` with `have` at any of
/// `ctxs`, one per water level ([`Ctx::at_levels`]): a part reached at
/// any level counts.
pub fn reached(
    book: &Book,
    ctxs: &[Ctx],
    rooms: &[&Room],
    have: &Have,
    era: Era,
) -> Result<BTreeSet<Part>> {
    let mut out = BTreeSet::new();
    for ctx in ctxs {
        out.extend(reached_at(book, ctx, rooms, have, era)?);
    }
    Ok(out)
}

/// The parts of `rooms` logic reaches at `era` with `have`, from the parts
/// their arrivals and exits stand in, over their links. A `[[flag]]`, a
/// `[[bean]]` or a `[[rupee]]` is held once its part is reached and its
/// needs are met.
fn reached_at(
    book: &Book,
    ctx: &Ctx,
    rooms: &[&Room],
    have: &Have,
    era: Era,
) -> Result<BTreeSet<Part>> {
    let mut have = have.clone();
    let mut reached: BTreeSet<Part> = BTreeSet::new();
    for r in rooms {
        let ins = r.file.arrival.iter().chain(&r.file.exit);
        reached.extend(ins.map(|s| (r.file.room, part_of(s.part))));
    }
    let mut needs: HashMap<*const crate::rules::Expr, Need> = HashMap::new();
    let mut met = |e: &crate::rules::Expr, have: &Have| -> Result<bool> {
        let need = match needs.get(&(e as *const _)) {
            Some(n) => n,
            None => needs.entry(e as *const _).or_insert(book.need(e, ctx)?),
        };
        Ok(need.met(have, era))
    };
    loop {
        let before = (reached.len(), have.flags().len());
        for r in rooms {
            let room = r.file.room;
            for l in &r.file.link {
                let to = (l.to, l.to_part);
                if reached.contains(&(room, l.from))
                    && !reached.contains(&to)
                    && met(&l.expr, &have)?
                {
                    reached.insert(to);
                }
            }
            for f in &r.file.flag {
                let at = (room, part_of(f.part));
                if reached.contains(&at) && !have.flag(&f.word()) && met(&f.expr, &have)? {
                    have.set(&f.word());
                }
            }
            let held = (r.file.bean.iter().map(|b| (b.part, b.word(), &b.expr)))
                .chain(r.file.rupee.iter().map(|s| (s.part, s.word(), &s.expr)));
            for (part, word, expr) in held {
                let at = (room, part_of(part));
                if reached.contains(&at) && !have.flag(&word) && met(expr, &have)? {
                    have.set(&word);
                }
            }
        }
        if (reached.len(), have.flags().len()) == before {
            return Ok(reached);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};

    /// Two floors side by side and a third apart: a seed on the first
    /// takes both joined ones, and the one apart is in no part.
    #[test]
    fn a_seed_takes_the_floor_it_walks_to_and_no_further() {
        let m = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 0.0),
            quad(4.0, 0.0, 8.0, 4.0, 0.0),
            quad(20.0, 0.0, 24.0, 4.0, 0.0),
        ]);
        let graph = Graph::build(&m, &[], 0.0);
        let at = |x: f32| graph.locate([x, 0.0, 2.0]).unwrap().face;
        let b = (1, Key(1));
        let seeds = [Seed {
            face: at(1.0),
            part: b,
            head: 0.0,
        }];
        let parts = label(&graph, &seeds, None);
        assert_eq!(parts[at(1.0)], Some(b));
        assert_eq!(parts[at(7.0)], Some(b));
        assert_eq!(parts[at(22.0)], None);
        // On an area's map the biggest walk left is the room's own.
        let parts = label(&graph, &seeds, Some(1));
        assert_eq!(parts[at(22.0)], Some((1, MAIN)));
        assert_eq!(parts[at(7.0)], Some(b));
    }

    /// Two seeds on one floor split it by walking distance, and a
    /// numbered placement's guess loses to a part's own spot.
    #[test]
    fn the_nearest_seed_wins_and_a_guess_loses_ties() {
        let m = mesh(&[quad(0.0, 0.0, 20.0, 4.0, 0.0)]);
        let graph = Graph::build(&m, &[], 0.0);
        let face = graph.locate([1.0, 0.0, 2.0]).unwrap().face;
        let (a, b) = ((3, MAIN), (3, Key(1)));
        let seeds = [
            Seed {
                face,
                part: a,
                head: NUMBERED,
            },
            Seed {
                face,
                part: b,
                head: 0.0,
            },
        ];
        assert_eq!(label(&graph, &seeds, None)[face], Some(b));
    }

    /// A Water Temple part behind a `water:` rule is reached with every
    /// item at the level its rule names, not read as never.
    #[test]
    fn a_part_reached_at_any_water_level_counts() {
        needs_names!();
        let book = Book::load().unwrap();
        let map = crate::known::map::WATER_TEMPLE.get();
        let rooms = super::super::rooms_on(&book, map);
        let ctxs = Ctx::for_checks().at_levels(&book.places, map);
        assert_eq!(ctxs.len(), 3, "low, middle and high");
        let every = every_item(&book, &ctxs, &rooms).unwrap();
        let dragon = (8, MAIN);
        let levels = reached(&book, &ctxs, &rooms, &every, Era::Adult).unwrap();
        assert!(levels.contains(&dragon), "{levels:?}");
        // With no level set, the low water's rule never holds.
        let blind = reached(&book, &[Ctx::for_checks()], &rooms, &every, Era::Adult).unwrap();
        assert!(!blind.contains(&dragon), "{blind:?}");
    }
}
