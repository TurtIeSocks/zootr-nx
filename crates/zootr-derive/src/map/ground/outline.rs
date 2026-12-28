//! Paint made into a zone's outline (map in 3D spec, 4): its edges
//! straightened, along the zones beside it on their own corners, and on an
//! outline it changes only where the paint did.

use std::collections::{HashMap, HashSet, VecDeque};

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use ounce_formats::par_map;
use zootr_logic::shape::{Corners, Heights, Rings, area, crossings, encloses, nearest, on_border};
use zootr_seed::map::rooms::{GameRoom, Mask};
use zootr_seed::map::shown::State;

use super::gaps::Gap;
use super::paint::{CELL, Paint, Place, SAME, middle};
use super::{Ground, Level};

/// How far an outline may stray from the paint's edge, in m.
const STRAY: f32 = 0.5;
/// How many squares paint is drawn on under what it meets, so that
/// straightening its edge opens no gap between them.
const UNDER: i32 = 2;
/// A stretch or a hole under this, in m², is left out.
pub(super) const SPECK: f32 = 1.0;
/// Nearer than this, in m, a corner is on another or on a line: polygons
/// come back a little off.
const ON: f32 = 0.01;
/// A corner of the paint's own nearer than this to the one before it, in m,
/// says nothing new.
const CROWD: f32 = 0.15;
/// How far the ground may rise or fall by a corner, in m, and be the paint's
/// floor.
pub(super) const STEP: f32 = 1.5;
/// Less than this, in m², an outline doesn't grow by.
const NOTHING: f32 = 0.05;
/// How many corners are tried at most to keep a zone on its paint's floor.
const MORE: usize = 16;

/// A zone's outline, and the floor it's on.
pub type Zone = (Rings, Level);

/// What paint is saved as.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub rings: Rings,
    pub heights: Heights,
    /// Well inside it, on its floor.
    pub at: [f32; 3],
    /// How many painted squares it takes on another floor than the paint's.
    pub off: usize,
}

pub(super) type Cells = HashSet<Place>;

/// The four ways from a square to the next.
pub(super) const WAYS: [Place; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

pub(super) fn step(at: Place, by: Place, times: i32) -> Place {
    [0, 1].map(|k| at[k] + by[k] * times)
}

/// The squares up to [`UNDER`] straight on from `cells`, as far as they're
/// `on`.
pub(super) fn under(cells: &Cells, on: impl Fn(&Place) -> bool) -> Cells {
    let on = &on;
    (cells.iter())
        .flat_map(|at| WAYS.map(|by| (*at, by)))
        .flat_map(|(at, by)| (1..=UNDER).map(move |n| step(at, by, n)).take_while(on))
        .filter(|to| !cells.contains(to))
        .collect()
}

/// The squares whose middle lies in `rings`.
pub(super) fn cells_in(rings: &Rings) -> Cells {
    let zs = || rings.iter().flatten().map(|p| p[1]);
    let row = |z: f32| (z / CELL).floor() as i32;
    let (first, last) = (zs().fold(f32::MAX, f32::min), zs().fold(f32::MIN, f32::max));
    let mut out = Cells::new();
    if first > last {
        return out;
    }
    let column = |x: f32| (x / CELL - 0.5).ceil() as i32;
    for z in row(first)..=row(last) {
        for [a, b] in crossings(rings, middle([0, z])[1]).as_chunks::<2>().0 {
            out.extend((column(*a)..column(*b)).map(|x| [x, z]));
        }
    }
    out
}

/// `cells`' edge, straightened.
pub(super) fn traced(cells: &Cells) -> Rings {
    drawn(cells).map_or(vec![], |r| r.outline)
}

/// `cells` as a room, its label the square farthest from its edge.
fn drawn(cells: &Cells) -> Option<GameRoom> {
    let ends = |k: usize| {
        let of = || cells.iter().map(|c| c[k]);
        Some((of().min()? - 1, of().max()? + 2))
    };
    let ((left, right), (top, bottom)) = (ends(0)?, ends(1)?);
    let (width, height) = ((right - left) as usize, (bottom - top) as usize);
    let mut inside = vec![false; width * height];
    for [x, z] in cells {
        inside[(z - top) as usize * width + (x - left) as usize] = true;
    }
    let frame = [left as f32, top as f32, width as f32, height as f32].map(|n| n * CELL);
    (Mask::of_one(width, &inside).traced(frame, STRAY / CELL)).pop()
}

pub(super) fn overlay(a: &Rings, b: &Rings, rule: OverlayRule) -> Vec<Rings> {
    a.overlay(b, rule, FillRule::EvenOdd)
}

pub(super) fn with(a: &Rings, b: &Rings) -> Rings {
    overlay(a, b, OverlayRule::Union).concat()
}

fn without(a: &Rings, b: &Rings) -> Rings {
    overlay(a, b, OverlayRule::Difference).concat()
}

pub(super) fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether `p` lies on the lines of `rings`.
fn on_line(rings: &Rings, p: [f32; 2]) -> bool {
    on_border(rings, p).is_some_and(|q| far(q, p) <= ON)
}

/// The corners an outline keeps where it meets them: the zone's own before
/// the change, and the other zones'.
pub(super) struct Known<'a> {
    pub own: &'a Rings,
    pub others: Vec<&'a Rings>,
}

impl Known<'_> {
    fn all(&self) -> impl Iterator<Item = [f32; 2]> {
        let others = self.others.iter().flat_map(|r| r.iter().flatten());
        self.own.iter().flatten().chain(others).copied()
    }

    /// `ring` with each corner that is one of these on it exactly, and those
    /// its lines pass over put back.
    fn kept(&self, ring: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let mut out: Vec<([f32; 2], bool)> = vec![];
        for p in ring {
            let known = self.all().find(|k| far(*k, *p) <= ON);
            let last = out.last().copied();
            match (known, last) {
                (None, Some((q, _))) if far(q, *p) < CROWD => {}
                (Some(k), Some((q, false))) if far(q, k) < CROWD => {
                    out.pop();
                    out.push((k, true));
                }
                _ => out.push((known.unwrap_or(*p), known.is_some())),
            }
        }
        while let [first, .., last] = &out[..]
            && out.len() > 3
            && !last.1
            && far(first.0, last.0) < CROWD
        {
            out.pop();
        }
        self.passed(out.into_iter().map(|(p, _)| p).collect())
    }

    /// `ring` with each corner that is one of these on it exactly, those its
    /// lines pass over put back, and its own all kept.
    pub fn exact(&self, ring: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let known = |p: &[f32; 2]| self.all().find(|k| far(*k, *p) <= ON).unwrap_or(*p);
        let mut out: Vec<[f32; 2]> = ring.iter().map(known).collect();
        out.dedup();
        self.passed(out)
    }

    /// `ring` with the corners its lines pass over put back.
    fn passed(&self, ring: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
        let next = ring.iter().cycle().skip(1);
        (ring.iter().zip(next))
            .flat_map(|(a, b)| self.along(*a, *b))
            .collect()
    }

    /// `a`, then the corners the line on to `b` passes over.
    fn along(&self, a: [f32; 2], b: [f32; 2]) -> Vec<[f32; 2]> {
        let long = far(a, b);
        let half = [0, 1].map(|k| (a[k] + b[k]) / 2.0);
        let own = on_line(self.own, half);
        let line = vec![vec![a, b]];
        let mut over: Vec<[f32; 2]> = (self.own.iter().flatten().copied())
            .chain(
                (!own)
                    .then(|| self.others.iter().copied().flatten().flatten().copied())
                    .into_iter()
                    .flatten(),
            )
            .filter(|p| far(*p, a) > ON && far(*p, b) > ON)
            .filter(|p| far(*p, a) < long && far(*p, b) < long && on_line(&line, *p))
            .collect();
        over.push(a);
        over.sort_by(|p, q| far(*p, a).total_cmp(&far(*q, a)));
        over.dedup_by(|p, q| far(*p, *q) <= ON);
        over
    }

    /// `shapes` but for their specks, the widest and what was there before
    /// never being one.
    pub fn tidied(&self, shapes: Vec<Rings>) -> Rings {
        let widest = (shapes.iter().filter_map(|s| s.first()))
            .map(|r| area(r))
            .fold(0.0, f32::max);
        let whole = |r: &Vec<[f32; 2]>| {
            let was = |p: &[f32; 2]| self.own.iter().flatten().any(|k| far(*k, *p) <= ON);
            area(r) >= SPECK || area(r) == widest || r.iter().all(was)
        };
        (shapes.into_iter())
            .filter(|s| s.first().is_some_and(whole))
            .flat_map(|s| s.into_iter().filter(whole))
            .map(|r| self.kept(&r))
            .filter(|r| r.len() >= 3)
            .collect()
    }
}

/// The square `at` is the middle of.
pub(super) fn place_of([x, _, z]: [f32; 3]) -> Place {
    [x, z].map(|v| (v / CELL).floor() as i32)
}

/// Paint by its squares: how high each is.
pub(super) type Painted = HashMap<Place, f32>;

/// The height of the square of `painted` nearest `p`.
fn beside(painted: &Painted, p: [f32; 2]) -> Option<(Place, f32)> {
    let off = |at: &Place| (far(middle(*at), p), *at);
    (painted.iter())
        .min_by(|a, b| off(a.0).partial_cmp(&off(b.0)).expect("no NaN"))
        .map(|(at, y)| (*at, *y))
}

/// The rings of `painted`, which was `had` before.
fn rings_of(
    painted: &Painted,
    had: Option<&(Cells, Cells)>,
    own: &Rings,
    others: &[Zone],
) -> Rings {
    let none = (Cells::new(), Cells::new());
    let (inside, ground) = had.unwrap_or(&none);
    let added: Cells = (painted.keys().copied())
        .filter(|at| !inside.contains(at))
        .collect();
    let gone = gone(painted, inside, ground);
    let mut blob = &added | &under(&added, |at| inside.contains(at));
    let mut met: Vec<&Rings> = vec![];
    let mut cuts = vec![];
    for (rings, _) in others {
        let theirs = cells_in(rings);
        let meets = under(&added, |at| {
            theirs.contains(at) && !painted.contains_key(at) && !inside.contains(at)
        });
        if meets.is_empty() {
            continue;
        }
        blob.extend(meets);
        met.push(rings);
        // Over or under it, on a floor of its own, the paint stays.
        let over: Cells = added.intersection(&theirs).copied().collect();
        cuts.push(match over.is_empty() {
            true => rings.clone(),
            false => without(rings, &traced(&over)),
        });
    }
    let known = Known { own, others: met };
    let blob = (cuts.iter()).fold(traced(&blob), |blob, cut| without(&blob, cut));
    if added.is_empty() && gone.is_empty() {
        return own.clone();
    }
    let all = with(own, &blob);
    known.tidied(overlay(&all, &traced(&gone), OverlayRule::Difference))
}

/// The squares taken off a zone: what of its `ground` isn't `painted`, and
/// what of its `inside` with no ground, or just past its edge, is nearest to
/// that.
fn gone(painted: &Painted, inside: &Cells, ground: &Cells) -> Cells {
    let (kept, mut out): (Vec<Place>, Cells) = {
        let (kept, out): (Vec<Place>, Vec<Place>) =
            ground.iter().partition(|at| painted.contains_key(*at));
        (kept, out.into_iter().collect())
    };
    if out.is_empty() {
        return out;
    }
    let mut seen: Cells = ground.iter().chain(painted.keys()).copied().collect();
    let mut next: VecDeque<(Place, i32)> = (kept.iter().chain(&out)).map(|at| (*at, 0)).collect();
    while let Some((at, past)) = next.pop_front() {
        for to in WAYS.map(|by| step(at, by, 1)) {
            let past = if inside.contains(&to) { 0 } else { past + 1 };
            if past > UNDER || !seen.insert(to) {
                continue;
            }
            if out.contains(&at) {
                out.insert(to);
            }
            next.push_back((to, past));
        }
    }
    out
}

/// What `gap` lays on `own`, right up to the lines of those of `others` it
/// meets, and which those are. None for a gap with nothing in it.
pub(super) fn laid<'a>(
    own: &Rings,
    gap: &Gap,
    others: &[&'a Rings],
) -> Option<(Rings, Vec<&'a Rings>)> {
    let added: Cells = gap.squares.iter().map(|p| place_of(p.at)).collect();
    let from = &added | &gap.touching;
    if from.is_empty() {
        return None;
    }
    let inside = cells_in(own);
    let mut blob = &from | &under(&from, |at| inside.contains(at));
    let mut met = vec![];
    for rings in others {
        let theirs = cells_in(rings);
        let meets = under(&from, |at| theirs.contains(at));
        if !meets.is_empty() || !from.is_disjoint(&theirs) {
            blob.extend(meets);
            met.push(*rings);
        }
    }
    let mut blob = (met.iter()).fold(traced(&blob), |blob, cut| without(&blob, cut));
    if !gap.filled.is_empty() {
        let whole = &gap.filled | &under(&gap.filled, |at| inside.contains(at));
        blob = with(&blob, &traced(&whole));
    }
    Some((blob, met))
}

/// `own` with what `gap` gives it. None if that's what it was.
fn widened(own: &Rings, gap: &Gap, others: &[&Rings]) -> Option<Rings> {
    let (blob, met) = laid(own, gap, others)?;
    let more: f32 = (overlay(&blob, own, OverlayRule::Difference).iter())
        .map(|s| area(&s[0]) - s[1..].iter().map(|r| area(r)).sum::<f32>())
        .sum();
    if more < NOTHING {
        return None;
    }
    let known = Known { own, others: met };
    let mut rings = known.tidied(overlay(own, &blob, OverlayRule::Union));
    if !gap.filled.is_empty() {
        // What's left of a hole between its line and the squares.
        rings.retain(|r| area(r) >= CELL * CELL);
    }
    Some(rings)
}

impl Ground {
    /// The ground of the zone `rings` draw on `level` in `state`, as paint.
    pub fn painted(&self, rings: &Rings, level: &Level, state: &(impl State + Sync)) -> Vec<Paint> {
        let mut places: Vec<Place> = cells_in(rings).into_iter().collect();
        places.sort_unstable();
        let made = par_map(&places, |at| {
            let (y, triangle) = *self.meant(middle(*at), level, state).first()?;
            Some(self.square(*at, y, triangle))
        });
        made.into_iter().flatten().collect()
    }

    /// The outline of paint on `squares`, by their middles. It was zone
    /// `had` before, and meets `others`.
    pub fn outline(
        &self,
        squares: &[[f32; 3]],
        had: Option<&Zone>,
        others: &[Zone],
        state: &(impl State + Sync),
    ) -> Option<Outline> {
        let painted: Painted = squares.iter().map(|p| (place_of(*p), p[1])).collect();
        let was = had.map(|(rings, level)| {
            let ground = self.painted(rings, level, state);
            let ground = ground.iter().map(|p| place_of(p.at)).collect();
            (cells_in(rings), ground)
        });
        let none = vec![];
        let own = had.map_or(&none, |h| &h.0);
        let rings = rings_of(&painted, was.as_ref(), own, others);
        self.stood_on(&painted, rings, had.as_slice(), state)
    }

    /// How high each square of `zone` is, by its place.
    pub(super) fn heights(&self, (rings, level): &Zone, state: &(impl State + Sync)) -> Painted {
        let made = self.painted(rings, level, state);
        made.iter().map(|p| (place_of(p.at), p.at[1])).collect()
    }

    /// The outline of `had` with what `gap` gives it, right up to `others`'
    /// own lines there. A hole is filled whole: a zone that lies in one is on
    /// another floor. None if that's what it was.
    pub(super) fn grown(
        &self,
        had: &Zone,
        gap: &Gap,
        others: &[&Rings],
        state: &(impl State + Sync),
    ) -> Option<Outline> {
        let rings = widened(&had.0, gap, others)?;
        let mut painted = self.heights(had, state);
        painted.extend(gap.squares.iter().map(|p| (place_of(p.at), p.at[1])));
        self.stood_on(&painted, rings, &[had], state)
    }

    /// `rings` round `painted` as an outline, on its floor. They were the
    /// zones `had` before.
    pub(super) fn stood_on(
        &self,
        painted: &Painted,
        rings: Rings,
        had: &[&Zone],
        state: &(impl State + Sync),
    ) -> Option<Outline> {
        let height = |p: [f32; 2]| {
            if let Some((_, level)) = had.iter().find(|(own, _)| on_line(own, p)) {
                return Some(match level {
                    Level::Corners(c) => c.at(p),
                    _ => self.stand(p, level, state),
                });
            }
            let (_, y) = beside(painted, p)?;
            let floors = self.meant(p, &Level::Near(y), state);
            let floor = floors.first().filter(|f| (f.0 - y).abs() <= STEP);
            Some(floor.map_or(y, |f| f.0))
        };
        let heights = (rings.iter())
            .map(|r| r.iter().map(|p| height(*p)).collect())
            .collect::<Option<Heights>>()?;
        let (rings, heights, off) = self.steadied(painted, rings, heights, state)?;
        let cells: Cells = painted.keys().copied().collect();
        let (at, y) = beside(painted, drawn(&cells)?.label)?;
        let [x, z] = middle(at);
        Some(Outline {
            rings,
            heights,
            at: [x, y, z],
            off,
        })
    }

    /// An outline with the corners added that keep it on `painted`'s floor
    /// where there are several, and how many squares are on another still.
    fn steadied(
        &self,
        painted: &Painted,
        mut rings: Rings,
        mut heights: Heights,
        state: &(impl State + Sync),
    ) -> Option<(Rings, Heights, usize)> {
        let all: Vec<(Place, f32)> = painted.iter().map(|(at, y)| (*at, *y)).collect();
        let floors = par_map(&all, |(at, y)| {
            let p = middle(*at);
            let floors: Vec<(f32, ())> = (self.stood(p, state, |_, _| false).iter())
                .map(|f| (f.0, ()))
                .collect();
            // What's painted over a hole may be on none.
            let on = floors.iter().any(|f| (f.0 - y).abs() <= SAME);
            (on && floors.len() > 1 && encloses(&rings, p)).then_some((p, *y, floors))
        });
        let several: Vec<_> = floors.into_iter().flatten().collect();
        let wrong = |rings: &Rings, heights: &Heights| -> Option<Vec<([f32; 2], f32)>> {
            let corners = Corners::of(rings, heights)?;
            let misses = |(p, y, floors): &&([f32; 2], f32, Vec<(f32, ())>)| {
                let floor = nearest(floors, corners.at(*p));
                floor.is_none_or(|f| (f.0 - y).abs() > SAME)
            };
            let missed = several.iter().filter(misses);
            Some(missed.map(|(p, y, _)| (*p, *y)).collect())
        };
        let mut off = wrong(&rings, &heights)?;
        let mut tried: Vec<[f32; 2]> = vec![];
        for _ in 0..MORE {
            // The nearest to the edge that no corner is by.
            let spot = |(p, y): &([f32; 2], f32)| {
                let q = on_border(&rings, *p)?;
                let mut corners = rings.iter().flatten().chain(&tried);
                corners
                    .all(|c| far(*c, q) > 2.0 * CELL)
                    .then_some((far(*p, q), q, *y))
            };
            let first = (off.iter().filter_map(spot)).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, q, y)) = first else { break };
            tried.push(q);
            let y = nearest(&by_height(self.level(q, &Level::Near(y), state)), y)
                .filter(|f| (f.0 - y).abs() <= STEP)
                .map_or(y, |f| f.0);
            let (mut more, mut high) = (rings.clone(), heights.clone());
            let (ring, i) = edge_at(&rings, q)?;
            more[ring].insert(i + 1, q);
            high[ring].insert(i + 1, y);
            let left = wrong(&more, &high)?;
            if left.len() < off.len() {
                (rings, heights, off) = (more, high, left);
            }
        }
        Some((rings, heights, off.len()))
    }
}

fn by_height(floors: Vec<f32>) -> Vec<(f32, ())> {
    floors.into_iter().map(|y| (y, ())).collect()
}

/// The ring and the place in it of the line `p` lies on.
fn edge_at(rings: &Rings, p: [f32; 2]) -> Option<(usize, usize)> {
    let edges = rings.iter().enumerate().flat_map(|(r, ring)| {
        let next = ring.iter().cycle().skip(1);
        (ring.iter().zip(next).enumerate()).map(move |(i, (a, b))| ((r, i), *a, *b))
    });
    let off = |a, b| on_border(&vec![vec![a, b]], p).map_or(f32::MAX, |q| far(q, p));
    edges
        .min_by(|x, y| off(x.1, x.2).total_cmp(&off(y.1, y.2)))
        .map(|e| e.0)
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Presence;

    use super::super::tests::{ground, slab};
    use super::super::{Dab, Edge, Wet};
    use super::*;
    use crate::nav::mesh::Wall;

    const ALWAYS: fn(Option<&Presence>) -> bool = |_| true;

    fn fill(g: &Ground, from: [f32; 3], zones: &[Zone], dab: Option<Dab>) -> Vec<[f32; 3]> {
        let edge = Edge {
            step: 0.5,
            wet: Wet::Shore,
            zones,
            area: &|_| None,
        };
        let made = g.paint(from, &edge, dab, &ALWAYS);
        made.into_iter().map(|p| p.at).collect()
    }

    fn rect([left, top]: [f32; 2], [right, bottom]: [f32; 2]) -> Vec<[f32; 2]> {
        vec![[left, top], [right, top], [right, bottom], [left, bottom]]
    }

    fn zone(ring: Vec<[f32; 2]>) -> Zone {
        let heights = vec![vec![100.0; ring.len()]];
        let rings = vec![ring];
        let corners = Corners::of(&rings, &heights).unwrap();
        (rings, Level::Corners(corners))
    }

    fn sorted(ring: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let mut ring = ring.to_vec();
        ring.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ring
    }

    #[test]
    fn a_plateau_filled_is_its_own_edge() {
        let g = ground(vec![slab("floor", 100.0, None)], vec![]);
        let made = g.outline(&fill(&g, [1.2, 100.0, 5.2], &[], None), None, &[], &ALWAYS);
        let made = made.unwrap();
        assert_eq!(made.rings.len(), 1);
        assert_eq!(
            sorted(&made.rings[0]),
            sorted(&rect([0.0, 0.0], [10.0, 10.0]))
        );
        assert_eq!(made.heights, [[100.0; 4]]);
        assert_eq!(made.off, 0);
        assert!((made.at[0] - 5.0).abs() < 1.0 && made.at[1] == 100.0);
    }

    /// The other zone's border slants, and has a corner on the way.
    #[test]
    fn paint_beside_a_zone_takes_its_corners() {
        let g = ground(vec![slab("floor", 100.0, None)], vec![]);
        let other = zone(vec![
            [4.0, 0.0],
            [5.3, 4.1],
            [6.2, 10.0],
            [10.0, 10.0],
            [10.0, 0.0],
        ]);
        let zones = [other];
        let squares = fill(&g, [1.2, 100.0, 5.2], &zones, None);
        let made = g.outline(&squares, None, &zones, &ALWAYS).unwrap();
        let shared = [[4.0, 0.0], [5.3, 4.1], [6.2, 10.0]];
        assert_eq!(made.rings.len(), 1, "{made:?}");
        for c in shared {
            assert!(made.rings[0].contains(&c), "{c:?} of {:?}", made.rings);
        }
        assert_eq!(made.rings[0].len(), 5, "{:?}", made.rings);
    }

    #[test]
    fn a_change_leaves_the_corners_away_from_it() {
        let g = ground(vec![slab("floor", 100.0, None)], vec![]);
        // One of its corners is on a straight line.
        let had = zone(vec![
            [1.13, 1.27],
            [4.41, 1.27],
            [8.83, 1.27],
            [6.7, 6.1],
            [1.21, 5.9],
        ]);
        let mut squares: Vec<[f32; 3]> = (g.painted(&had.0, &had.1, &ALWAYS).iter())
            .map(|p| p.at)
            .collect();
        let same = g.outline(&squares, Some(&had), &[], &ALWAYS).unwrap();
        assert_eq!(same.rings, had.0);
        // A dab past its far corner.
        let to = [1.6, 6.4];
        let dab = Dab { to, radius: 1.0 };
        for p in fill(&g, [1.6, 100.0, 6.4], &[], Some(dab)) {
            if !squares.contains(&p) {
                squares.push(p);
            }
        }
        let more = g.outline(&squares, Some(&had), &[], &ALWAYS).unwrap();
        for c in &had.0[0][..4] {
            assert!(more.rings[0].contains(c), "{c:?} of {:?}", more.rings);
        }
        assert!(encloses(&more.rings, [1.6, 6.9]) && !encloses(&had.0, [1.6, 6.9]));
        // Its left third rubbed off.
        squares.retain(|p| p[0] > 3.5);
        let less = g.outline(&squares, Some(&had), &[], &ALWAYS).unwrap();
        for c in &had.0[0][1..4] {
            assert!(less.rings[0].contains(c), "{c:?} of {:?}", less.rings);
        }
        assert!(!encloses(&less.rings, [2.5, 3.0]) && encloses(&less.rings, [4.0, 3.0]));
    }

    #[test]
    fn small_holes_are_filled_and_big_ones_stay() {
        let g = ground(vec![slab("floor", 100.0, None)], vec![]);
        let holed = |size: f32| {
            let mut squares = fill(&g, [1.2, 100.0, 5.2], &[], None);
            squares.retain(|p| (p[0] - 4.75).abs() > size || (p[2] - 4.75).abs() > size);
            g.outline(&squares, None, &[], &ALWAYS).unwrap().rings.len()
        };
        assert_eq!((holed(0.1), holed(1.1)), (1, 2));
    }

    /// The paint runs under a bridge that crosses it whole.
    #[test]
    fn paint_under_a_bridge_stays_on_its_floor() {
        let bridge = Wall {
            triangles: vec![
                [[4.0, 103.0, 0.0], [4.0, 103.0, 10.0], [6.0, 103.0, 10.0]],
                [[4.0, 103.0, 0.0], [6.0, 103.0, 10.0], [6.0, 103.0, 0.0]],
            ],
            ..slab("bridge", 103.0, None)
        };
        let g = ground(vec![slab("bed", 100.0, None), bridge], vec![]);
        let squares = fill(&g, [1.2, 100.0, 5.2], &[], None);
        let made = g.outline(&squares, None, &[], &ALWAYS).unwrap();
        assert_eq!((made.off, made.rings[0].len()), (0, 4));
        assert_eq!(made.heights, [[100.0; 4]]);
    }

    /// The zones drawn by hand on Zora's River.
    fn hand_zones() -> Vec<Zone> {
        let book = zootr_logic::rules::Book::load().unwrap();
        let river = zootr_game::known::map::ZORA_RIVER_CHILD;
        (crate::nav::bounds::rooms_on(&book, river).iter())
            .flat_map(|r| &r.file.part)
            .filter(|p| !p.outline.is_empty())
            .map(|p| {
                // One drawn before heights were kept is as high as its spot.
                let flat = p.outline.iter().map(|r| vec![p.at.0[1]; r.len()]);
                let heights = match p.heights.is_empty() {
                    true => flat.collect(),
                    false => p.heights.clone(),
                };
                let corners = Corners::of(&p.outline, &heights).unwrap();
                (p.outline.clone(), Level::Corners(corners))
            })
            .collect()
    }

    /// But for its straightened edge, the river filled is what its zone
    /// takes, under bridges and over grottos. A zone painted as it is stays
    /// as it was drawn.
    #[test]
    fn zoras_rivers_water_filled_is_what_its_zone_takes() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let river = zootr_game::known::map::ZORA_RIVER_CHILD;
        let g = Ground::of(&romfs, river, None).unwrap();
        let state = zootr_seed::map::shown::Shown::new_file(true);
        let mut zones = hand_zones();
        for zone in &zones {
            let squares = g.painted(&zone.0, &zone.1, &state);
            let squares: Vec<_> = squares.iter().map(|p| p.at).collect();
            let made = g.outline(&squares, Some(zone), &[], &state).unwrap();
            assert_eq!((&made.rings, made.off), (&zone.0, 0));
        }
        // Its own water's zones aside, it meets the rest.
        zones.retain(|z| !encloses(&z.0, [-10.3, 4.0]));
        let edge = Edge {
            step: 0.5,
            wet: Wet::Shore,
            zones: &zones,
            area: &|_| None,
        };
        let made = g.paint([-10.3, 100.5, 4.0], &edge, None, &state);
        let squares: Vec<[f32; 3]> = made.iter().map(|p| p.at).collect();
        let made = g.outline(&squares, None, &zones, &state).unwrap();
        assert!(squares.len() > 1000 && made.off <= 4, "{}", made.off);
        let corners = Corners::of(&made.rings, &made.heights).unwrap();
        let taken = g.painted(&made.rings, &Level::Corners(corners), &state);
        let set = |of: &mut dyn Iterator<Item = [f32; 3]>| -> HashSet<[i32; 3]> {
            of.map(|p| p.map(|v| (v / SAME).round() as i32)).collect()
        };
        let (was, is) = (
            set(&mut squares.iter().copied()),
            set(&mut taken.iter().map(|p| p.at)),
        );
        let differ = was.symmetric_difference(&is).count();
        assert!(differ * 20 < was.len(), "{differ} of {}", was.len());
    }
}
