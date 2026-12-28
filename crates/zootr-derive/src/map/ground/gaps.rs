//! The gaps between a map's zones, closed: of two zones, the one with the
//! rougher edge grows up to the other's own line, so they share it.

use std::collections::{HashMap, HashSet, VecDeque};

use zootr_logic::shape::{Corners, Rings, on_border};
use zootr_seed::map::shown::State;

use super::holes::Floor;
use super::outline::{Cells, Painted, WAYS, cells_in, far, step};
use super::paint::{CELL, Place, middle};
use super::{Ground, Holes, Level, Outline, Paint, Zone};

/// How far off the line from one zone to the next a square lies at most, in
/// m, to be between them: under a square, or a gap would swell at its ends.
const OFF: f32 = 0.9 * CELL;

/// A zone that may grow, or only be met.
pub struct Grower {
    pub zone: Zone,
    pub grows: bool,
}

/// What a zone takes to meet those beside it.
#[derive(Default)]
pub struct Gap {
    /// The free ground it takes.
    pub squares: Vec<Paint>,
    /// Its own squares and the others' where they touch: what's between
    /// those is less than a square wide.
    pub(super) touching: Cells,
    /// Those of its squares that fill holes in it.
    pub(super) filled: Cells,
}

/// The nearest square of a zone to a free one, and how high it is.
#[derive(Clone, Copy)]
struct Near {
    zone: usize,
    from: Place,
    y: f32,
}

/// The two nearest zones of each free square, the nearest first.
type Nearest = HashMap<Place, Vec<Near>>;

/// How many corners `rings` have for each m of their lines.
fn rough(rings: &Rings) -> f32 {
    let long = |r: &Vec<[f32; 2]>| -> f32 {
        let next = r.iter().cycle().skip(1);
        r.iter().zip(next).map(|(a, b)| far(*a, *b)).sum()
    };
    let corners: usize = rings.iter().map(Vec::len).sum();
    corners as f32 / rings.iter().map(long).sum::<f32>().max(CELL)
}

/// Whether a square lies in a gap no wider than `wide` between `a` and `b`,
/// with nothing `taken` straight across.
fn between(at: Place, a: &Near, b: &Near, wide: f32, taken: &Cells) -> bool {
    let [p, q, r] = [at, a.from, b.from].map(middle);
    let across = far(q, r);
    let steps = (across / CELL).ceil() as i32 * 2;
    let on_way = |n: i32| {
        let part = n as f32 / steps as f32;
        [0, 1].map(|k| ((q[k] + (r[k] - q[k]) * part) / CELL).floor() as i32)
    };
    let free = |to: Place| to == a.from || to == b.from || !taken.contains(&to);
    across - CELL <= wide
        && on_border(&vec![vec![q, r]], p).is_some_and(|on| far(on, p) <= OFF)
        && (1..steps).all(|n| free(on_way(n)))
}

/// The free squares up to `most` off the zones, with what they're near.
fn nearest(
    theirs: &[Cells],
    taken: &Cells,
    painted: &[Painted],
    zones: &[Grower],
    most: i32,
) -> Nearest {
    let mut next = VecDeque::new();
    for (zone, cells) in theirs.iter().enumerate() {
        let any = painted[zone].values().next().copied();
        for &from in cells {
            if WAYS.iter().all(|by| taken.contains(&step(from, *by, 1))) {
                continue;
            }
            let level = match &zones[zone].zone.1 {
                Level::Corners(c) => Some(c.at(middle(from))),
                _ => any,
            };
            let y = painted[zone].get(&from).copied().or(level);
            next.extend(y.map(|y| (from, Near { zone, from, y }, 0)));
        }
    }
    // By place, so that the same zones always come out the same.
    next.make_contiguous()
        .sort_by_key(|(at, n, _)| (*at, n.zone));
    let mut out = Nearest::new();
    while let Some((at, near, off)) = next.pop_front() {
        if off == most {
            continue;
        }
        for to in WAYS.map(|by| step(at, by, 1)) {
            if taken.contains(&to) {
                continue;
            }
            let known = out.entry(to).or_default();
            if known.len() < 2 && known.iter().all(|n| n.zone != near.zone) {
                known.push(near);
                next.push_back((to, near, off + 1));
            }
        }
    }
    out
}

/// The free squares in pockets with zones all round, nowhere farther than
/// half of `wide` from one: each pocket by itself.
fn pockets(near: &Nearest, taken: &Cells, wide: f32) -> Vec<Vec<Place>> {
    let mut all: Vec<&Place> = near.keys().collect();
    all.sort_unstable();
    let mut seen = Cells::new();
    let mut out = vec![];
    for &from in all {
        if !seen.insert(from) {
            continue;
        }
        let (mut pocket, mut i, mut closed) = (vec![from], 0, true);
        while let Some(&at) = pocket.get(i) {
            i += 1;
            closed &= near[&at]
                .first()
                .is_some_and(|n| far(middle(n.from), middle(at)) <= wide / 2.0 + CELL);
            for to in WAYS.map(|by| step(at, by, 1)) {
                if taken.contains(&to) {
                    continue;
                }
                closed &= near.contains_key(&to);
                if near.contains_key(&to) && seen.insert(to) {
                    pocket.push(to);
                }
            }
        }
        if closed {
            out.push(pocket);
        }
    }
    out
}

impl Ground {
    /// What each of `zones` takes to close the gaps up to `wide` m across,
    /// whatever lies between them, and to fill its own `holes`. Ground wider
    /// than that stays free, and an edge that faces none stays as it is.
    pub fn gaps(
        &self,
        zones: &[Grower],
        wide: f32,
        holes: &Holes,
        state: &(impl State + Sync),
    ) -> Vec<Gap> {
        let theirs: Vec<Cells> = zones.iter().map(|z| cells_in(&z.zone.0)).collect();
        let taken: Cells = theirs.iter().flatten().copied().collect();
        let painted: Vec<Painted> = zones.iter().map(|z| self.heights(&z.zone, state)).collect();
        let roughs: Vec<f32> = zones.iter().map(|z| rough(&z.zone.0)).collect();
        let grower = |of: &mut dyn Iterator<Item = usize>| {
            of.filter(|i| zones[*i].grows)
                .max_by(|a, b| roughs[*a].total_cmp(&roughs[*b]).then(b.cmp(a)))
        };
        let near = nearest(
            &theirs,
            &taken,
            &painted,
            zones,
            (wide / CELL).ceil() as i32 + 1,
        );
        let mut won: HashMap<Place, usize> = HashMap::new();
        for (at, known) in &near {
            if let [a, b] = &known[..]
                && between(*at, a, b, wide, &taken)
            {
                let whose = grower(&mut [a.zone, b.zone].into_iter());
                won.extend(whose.map(|i| (*at, i)));
            }
        }
        for pocket in pockets(&near, &taken, wide) {
            let round = pocket.iter().flat_map(|at| &near[at]).map(|n| n.zone);
            let round: HashSet<usize> = round.collect();
            // One zone all round has a hole there, not a gap.
            if round.len() > 1
                && let Some(whose) = grower(&mut round.into_iter())
            {
                for at in pocket {
                    won.entry(at).or_insert(whose);
                }
            }
        }
        let mut out: Vec<Gap> = zones.iter().map(|_| Gap::default()).collect();
        let mut won: Vec<(Place, usize)> = won.into_iter().collect();
        won.sort_unstable();
        for (at, whose) in won {
            let known = &near[&at];
            let y = (known.iter().find(|n| n.zone == whose))
                .unwrap_or(&known[0])
                .y;
            out[whose].squares.push(self.laid(at, y, state));
        }
        for (i, zone) in zones.iter().enumerate().filter(|(_, z)| z.grows) {
            let y = |at: Place| match &zone.zone.1 {
                Level::Corners(c) => (painted[i].get(&at).copied()).or(Some(c.at(middle(at)))),
                _ => painted[i].get(&at).copied(),
            };
            let others = |at: Place, floor: Floor| {
                let mut ys = (painted.iter().enumerate()).filter(|(j, _)| *j != i);
                ys.any(|(_, of)| of.get(&at).is_some_and(|y| floor.shares(*y)))
            };
            for (paint, _) in self.filled(&theirs[i], y, others, holes, state) {
                let at = [paint.at[0], paint.at[2]].map(|v| (v / CELL).floor() as i32);
                out[i].filled.insert(at);
                out[i].squares.push(paint);
            }
        }
        let mut owners: HashMap<Place, Vec<usize>> = HashMap::new();
        for (i, cells) in theirs.iter().enumerate() {
            cells
                .iter()
                .for_each(|at| owners.entry(*at).or_default().push(i));
        }
        for (at, a) in &owners {
            for to in WAYS.map(|by| step(*at, by, 1)) {
                let (&[a], Some(&[b])) = (&a[..], owners.get(&to).map(|b| &b[..])) else {
                    continue;
                };
                if a != b
                    && let Some(whose) = grower(&mut [a, b].into_iter())
                {
                    out[whose].touching.extend([*at, to]);
                }
            }
        }
        out
    }

    /// A square of paint near `y`, flat where no floor is.
    pub(super) fn laid(&self, at: Place, y: f32, state: &(impl State + Sync)) -> Paint {
        let [x, z] = middle(at);
        let floors = self.meant([x, z], &Level::Near(y), state);
        match floors
            .first()
            .filter(|f| (f.0 - y).abs() <= super::outline::STEP)
        {
            Some((y, triangle)) => self.square(at, *y, *triangle),
            None => Paint {
                at: [x, y, z],
                corners: [y; 4],
            },
        }
    }

    /// The outline of each of `zones` with what `gaps` gives it, each
    /// meeting the ones before it as they are now. None for one that stays
    /// as it is.
    pub fn closed(
        &self,
        zones: &[Grower],
        gaps: &[Gap],
        state: &(impl State + Sync),
    ) -> Vec<Option<Outline>> {
        let mut now: Vec<Zone> = zones.iter().map(|z| z.zone.clone()).collect();
        (gaps.iter().enumerate())
            .map(|(i, gap)| {
                let others: Vec<&Rings> = (now.iter().enumerate())
                    .filter(|(j, _)| *j != i)
                    .map(|(_, z)| &z.0)
                    .collect();
                let made = self.grown(&now[i], gap, &others, state)?;
                if let Some(corners) = Corners::of(&made.rings, &made.heights) {
                    now[i] = (made.rings.clone(), Level::Corners(corners));
                }
                Some(made)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Presence;
    use zootr_logic::shape::area;

    use super::super::tests::{ground, slab};
    use super::*;

    const ALWAYS: fn(Option<&Presence>) -> bool = |_| true;
    const NONE: Holes = Holes {
        under: 0.0,
        things: &[],
        float: 1.0,
    };

    /// The zones of a 10 m square that `rings` draw, once gaps of `wide` are
    /// closed.
    fn grown(rings: [(Rings, bool); 2], wide: f32) -> Vec<Option<Outline>> {
        let g = ground(vec![slab("Fake_Floor", 0.0, None)], vec![]);
        let zones = rings.map(|(rings, grows)| Grower {
            zone: (rings, Level::Near(0.0)),
            grows,
        });
        g.closed(&zones, &g.gaps(&zones, wide, &NONE, &ALWAYS), &ALWAYS)
    }

    /// From one side of the square to the other.
    fn strip(l: f32, r: f32) -> Rings {
        vec![vec![[l, 0.0], [r, 0.0], [r, 10.0], [l, 10.0]]]
    }

    /// The same, with corners on its right side it doesn't need.
    fn jagged(l: f32, r: f32) -> Rings {
        let mut ring = strip(l, r).remove(0);
        ring.splice(2..2, [[r - 0.6, 3.0], [r, 5.0], [r - 0.6, 7.0]]);
        vec![ring]
    }

    fn size(o: &Option<Outline>) -> f32 {
        o.as_ref().map_or(0.0, |o| area(&o.rings[0]))
    }

    /// The rougher zone grows up to the other's line, which stays, and keeps
    /// its own far side.
    #[test]
    fn the_rougher_zone_takes_the_others_line() {
        let made = grown([(jagged(0.0, 4.0), true), (strip(6.0, 10.0), true)], 3.0);
        assert!((size(&made[0]) - 60.0).abs() < 0.1, "{:?}", made[0]);
        assert_eq!(made[1], None);
        let ring = &made[0].as_ref().unwrap().rings[0];
        for corner in [[0.0, 0.0], [0.0, 10.0], [6.0, 0.0], [6.0, 10.0]] {
            assert!(ring.contains(&corner), "{ring:?}");
        }
    }

    /// One that may not grow is met where it is.
    #[test]
    fn a_zone_that_stays_is_met() {
        let made = grown([(jagged(0.0, 4.0), false), (strip(5.0, 10.0), true)], 3.0);
        assert_eq!(made[0], None);
        assert!(size(&made[1]) > 60.0, "{:?}", made[1]);
    }

    /// A gap narrower than a square closes too.
    #[test]
    fn a_sliver_closes() {
        let made = grown([(jagged(0.0, 4.0), true), (strip(4.2, 10.0), true)], 3.0);
        assert!((size(&made[0]) - 42.0).abs() < 0.1, "{:?}", made[0]);
    }

    /// Ground wider than a gap stays free, and the zones as they are.
    #[test]
    fn wide_ground_stays_free() {
        let made = grown([(strip(0.0, 2.0), true), (strip(8.0, 10.0), true)], 3.0);
        assert_eq!(made, [None, None]);
    }

    /// Zones that share a line already stay as they are.
    #[test]
    fn zones_that_meet_stay() {
        let made = grown([(strip(0.0, 4.0), true), (strip(4.0, 10.0), true)], 3.0);
        assert_eq!(made, [None, None]);
    }
}
