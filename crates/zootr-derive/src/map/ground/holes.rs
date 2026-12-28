//! The holes in a zone, filled: the ground at the foot of a pillar or a rock
//! is too steep to paint, and still the zone's (auto paint spec, 2).

use std::collections::{HashMap, HashSet, VecDeque};

use zootr_seed::map::shown::State;

use super::auto::Patch;
use super::outline::{Cells, SPECK, STEP, WAYS, cells_in, step};
use super::paint::{CELL, Paint, Place, middle};
use super::{Ground, Zone};

/// How far over a thing its floor may be, in m: some are sunk in it.
const SUNK: f32 = 0.5;

/// A square, and how high the zone is there.
type High = (Place, f32);

/// Which holes are filled.
#[derive(Clone, Copy)]
pub struct Holes<'a> {
    /// Those smaller than this, in m².
    pub under: f32,
    /// Where the map's checks, switches and exits are: one on another floor
    /// keeps a hole open.
    pub things: &'a [[f32; 3]],
    /// How deep Link floats, in m.
    pub float: f32,
}

/// The free squares `cells` go all round, each stretch of them by itself.
fn enclosed(cells: &Cells) -> Vec<Vec<Place>> {
    let ends = |k: usize| {
        let of = || cells.iter().map(|c| c[k]);
        Some((of().min()? - 1, of().max()? + 1))
    };
    let (Some((left, right)), Some((top, bottom))) = (ends(0), ends(1)) else {
        return vec![];
    };
    let width = (right - left + 1) as usize;
    let at = |[x, z]: Place| (z - top) as usize * width + (x - left) as usize;
    let mut seen = vec![false; width * (bottom - top + 1) as usize];
    cells.iter().for_each(|c| seen[at(*c)] = true);
    let mut stretch = |from: Place| {
        let mut found = vec![];
        if !std::mem::replace(&mut seen[at(from)], true) {
            found.push(from);
        }
        let mut i = 0;
        while let Some(&here) = found.get(i) {
            i += 1;
            for to in WAYS.map(|by| step(here, by, 1)) {
                let [x, z] = to;
                let within = (left..=right).contains(&x) && (top..=bottom).contains(&z);
                if within && !std::mem::replace(&mut seen[at(to)], true) {
                    found.push(to);
                }
            }
        }
        found
    };
    // All round the outside first: what's left is inside.
    stretch([left, top]);
    (top..=bottom)
        .flat_map(|z| (left..=right).map(move |x| [x, z]))
        .map(stretch)
        .filter(|hole| !hole.is_empty())
        .collect()
}

impl Ground {
    /// The ground of the holes in a zone on `cells` that `holes` says to
    /// fill, as high as the zone is round them: `y` gives that. One that
    /// holds a square `taken` stays.
    pub(super) fn filled(
        &self,
        cells: &Cells,
        y: impl Fn(Place) -> Option<f32>,
        taken: impl Fn(&Place) -> bool,
        holes: &Holes,
        state: &(impl State + Sync),
    ) -> Vec<Paint> {
        let most = (holes.under / (CELL * CELL)).ceil() as usize;
        (enclosed(cells).into_iter())
            .filter(|hole| hole.len() < most && !hole.iter().any(&taken))
            .filter_map(|hole| {
                let (round, high) = levels(&hole, cells, &y);
                (!round.is_empty() && self.fills(&round, &high, holes, state)).then_some(high)
            })
            .flatten()
            .map(|(at, y)| self.laid(at, y, state))
            .collect()
    }

    /// Whether the hole of the squares `high`, by how high the zone is
    /// there, is the zone's: `round` it are the zone's own.
    fn fills(&self, round: &[High], high: &[High], holes: &Holes, state: &impl State) -> bool {
        let deep = |[x, z]: [f32; 2], y: f32| {
            (self.over([x, y, z], state).first()).map_or(0.0, |w| w.deep)
        };
        let swims = |(at, y): &High| deep(middle(*at), *y) >= holes.float;
        let afloat = round.iter().filter(|r| swims(r)).count() * 2 > round.len();
        // Swum where the zone is walked, or the other way round.
        let other = |(at, y): &&High| {
            let p = middle(*at);
            self.stood(p, state, |_, _| false).iter().any(|(f, ..)| {
                let deep = deep(p, *f);
                match afloat {
                    true => *f >= y - STEP && deep < holes.float,
                    false => deep >= holes.float && (f + deep - y).abs() <= STEP,
                }
            })
        };
        let odd = high.iter().filter(other).count();
        if odd as f32 * CELL * CELL >= SPECK {
            return false;
        }
        let place = |[x, _, z]: &[f32; 3]| [*x, *z].map(|v| (v / CELL).floor() as i32);
        let level: HashMap<Place, f32> = high.iter().copied().collect();
        !holes.things.iter().any(|thing| {
            let Some(y) = level.get(&place(thing)) else {
                return false;
            };
            let floors = self.stood([thing[0], thing[2]], state, |_, _| false);
            let under = floors.iter().find(|f| f.0 <= thing[1] + SUNK);
            under.is_some_and(|f| (f.0 - y).abs() > STEP)
        })
    }

    /// `patches` with their holes filled. One with nothing on it that lies in
    /// another's hole goes with that; one that holds something, or a zone of
    /// `zones`, keeps the hole.
    pub(super) fn mended(
        &self,
        mut patches: Vec<Patch>,
        zones: &[Zone],
        holes: &Holes,
        state: &(impl State + Sync),
    ) -> Vec<Patch> {
        let place = |p: &Paint| [p.at[0], p.at[2]].map(|v| (v / CELL).floor() as i32);
        let drawn: Cells = zones.iter().flat_map(|z| cells_in(&z.0)).collect();
        let mut on: HashMap<Place, Vec<usize>> = HashMap::new();
        for (i, p) in patches.iter().enumerate() {
            for square in &p.squares {
                on.entry(place(square)).or_default().push(i);
            }
        }
        let mut gone = vec![false; patches.len()];
        for i in 0..patches.len() {
            if gone[i] {
                continue;
            }
            let high: HashMap<Place, f32> = (patches[i].squares.iter())
                .map(|p| (place(p), p.at[1]))
                .collect();
            let cells: Cells = high.keys().copied().collect();
            let others = |at: &Place| on.get(at).into_iter().flatten().filter(|j| !gone[**j]);
            let taken =
                |at: &Place| drawn.contains(at) || others(at).any(|j| patches[*j].holds > 0);
            let made = self.filled(&cells, |at| high.get(&at).copied(), taken, holes, state);
            let filled: Cells = made.iter().map(place).collect();
            let within: HashSet<usize> = filled.iter().flat_map(others).copied().collect();
            for j in within {
                gone[j] = patches[j]
                    .squares
                    .iter()
                    .all(|p| filled.contains(&place(p)));
            }
            patches[i].squares.extend(made);
        }
        let mut gone = gone.into_iter();
        patches.retain(|_| !gone.next().unwrap_or(false));
        patches
    }
}

/// The squares of `cells` round `hole`, and those of the hole, each as high
/// as the nearest one round it.
fn levels(
    hole: &[Place],
    cells: &Cells,
    y: &impl Fn(Place) -> Option<f32>,
) -> (Vec<High>, Vec<High>) {
    let inside: Cells = hole.iter().copied().collect();
    let mut round: Vec<High> = (hole.iter())
        .flat_map(|at| WAYS.map(|by| step(*at, by, 1)))
        .filter(|at| cells.contains(at))
        .filter_map(|at| Some((at, y(at)?)))
        .collect();
    round.sort_by_key(|r| r.0);
    round.dedup_by_key(|r| r.0);
    let mut next: VecDeque<High> = round.iter().copied().collect();
    let (mut seen, mut high) = (Cells::new(), vec![]);
    while let Some((at, y)) = next.pop_front() {
        for to in WAYS.map(|by| step(at, by, 1)) {
            if inside.contains(&to) && seen.insert(to) {
                high.push((to, y));
                next.push_back((to, y));
            }
        }
    }
    (round, high)
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Presence;
    use zootr_logic::shape::{Rings, area};

    use super::super::tests::{ground, slab, water};
    use super::super::{Grower, Level, Paint};
    use super::*;
    use crate::nav::mesh::Wall;
    use crate::nav::sheets::Sheet;

    const ALWAYS: fn(Option<&Presence>) -> bool = |_| true;

    fn square([left, top]: [f32; 2], size: f32) -> Vec<[f32; 2]> {
        let (right, bottom) = (left + size, top + size);
        vec![[left, top], [right, top], [right, bottom], [left, bottom]]
    }

    /// The ten metres square of floor at 100 m, but for the hole from 4 to 6.
    fn holed() -> Rings {
        vec![square([0.0, 0.0], 10.0), square([4.0, 4.0], 2.0)]
    }

    /// `w`, a slab, but only from 4 to 6 on both axes.
    fn small(mut w: Wall) -> Wall {
        for p in w.triangles.iter_mut().flatten() {
            (p[0], p[2]) = (4.0 + p[0] / 5.0, 4.0 + p[2] / 5.0);
        }
        w
    }

    fn pool(top: f32) -> Sheet {
        let mut w = water(top, None);
        for p in w.triangles.iter_mut().flatten() {
            (p[0], p[2]) = (4.0 + p[0] / 5.0, 4.0 + p[2] / 5.0);
        }
        w
    }

    /// Whether the hole in [`holed`] on `g` is filled, one `under` 10 m2
    /// being so, with `things` on the map and zone `other` beside it.
    fn closes(g: &Ground, under: f32, things: &[[f32; 3]], other: Option<Rings>) -> bool {
        let holes = Holes {
            under,
            things,
            float: 1.0,
        };
        let zones: Vec<Grower> = ([holed()].into_iter().chain(other))
            .enumerate()
            .map(|(i, rings)| Grower {
                zone: (rings, Level::Near(100.0)),
                grows: i == 0,
            })
            .collect();
        let gaps = g.gaps(&zones, 1.0, &holes, &ALWAYS);
        let made = g.closed(&zones, &gaps, &ALWAYS).remove(0);
        made.is_some_and(|o| {
            assert_eq!(o.off, 0);
            o.rings.len() == 1 && (area(&o.rings[0]) - 100.0).abs() < 0.1
        })
    }

    fn bed() -> Wall {
        slab("bed", 100.0, None)
    }

    #[test]
    fn a_hole_round_a_pillar_fills_by_its_size() {
        let g = ground(vec![bed(), small(slab("pillar", 104.0, None))], vec![]);
        assert!(closes(&g, 10.0, &[], None));
        assert!(!closes(&g, 4.0, &[], None), "it's 4 m2");
        assert!(!closes(&g, 0.0, &[], None));
    }

    #[test]
    fn a_hole_with_a_zone_in_it_stays() {
        let g = ground(vec![bed()], vec![]);
        let within = vec![square([4.5, 4.5], 1.0)];
        assert!(!closes(&g, 10.0, &[], Some(within)));
        assert!(closes(&g, 10.0, &[], Some(vec![square([20.0, 0.0], 5.0)])));
    }

    /// A thing on the zone's own floor joins it. One on a ledge keeps the
    /// hole, and one in the air is on no other floor.
    #[test]
    fn a_hole_with_a_thing_on_a_ledge_stays() {
        let g = ground(vec![bed(), small(slab("ledge", 103.0, None))], vec![]);
        assert!(!closes(&g, 10.0, &[[5.0, 103.1, 5.0]], None));
        assert!(closes(&g, 10.0, &[[5.0, 100.1, 5.0]], None));
        assert!(closes(&g, 10.0, &[[5.0, 102.0, 5.0]], None));
        assert!(closes(&g, 10.0, &[[8.0, 103.1, 8.0]], None), "it's outside");
    }

    /// A pond on land stays out, and a rock in the water.
    #[test]
    fn a_hole_of_the_other_kind_stays() {
        let bottom = small(slab("bottom", 97.0, None));
        let pond = ground(vec![bed(), bottom], vec![pool(100.0)]);
        assert!(!closes(&pond, 10.0, &[], None));
        let rock = small(slab("rock", 102.0, None));
        let lake = ground(vec![bed(), rock], vec![water(102.0, None)]);
        assert!(!closes(&lake, 10.0, &[], None));
        let sunk = ground(vec![bed()], vec![water(102.0, None)]);
        assert!(closes(&sunk, 10.0, &[], None));
    }

    fn patch(squares: impl Iterator<Item = Place>, y: f32, holds: usize) -> Patch {
        Patch {
            squares: squares
                .map(|at| {
                    let [x, z] = middle(at);
                    Paint {
                        at: [x, y, z],
                        corners: [y; 4],
                    }
                })
                .collect(),
            water: false,
            holds,
        }
    }

    /// A draft takes one with nothing on it in its hole, and leaves one that
    /// holds something.
    #[test]
    fn a_draft_takes_an_empty_one_in_its_hole() {
        let g = ground(vec![bed(), small(slab("top", 104.0, None))], vec![]);
        let holes = Holes {
            under: 10.0,
            things: &[],
            float: 1.0,
        };
        let all = || (0..20).flat_map(|z| (0..20).map(move |x| [x, z]));
        let top = |[x, z]: &Place| (8..12).contains(x) && (8..12).contains(z);
        let of = |holds: usize| {
            let round = patch(all().filter(|at| !top(at)), 100.0, 1);
            let made = vec![round, patch(all().filter(top), 104.0, holds)];
            let made = g.mended(made, &[], &holes, &ALWAYS);
            made.iter().map(|p| p.squares.len()).collect::<Vec<_>>()
        };
        assert_eq!(of(0), [400]);
        assert_eq!(of(2), [384, 16]);
    }
}
