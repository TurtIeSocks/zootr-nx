//! A zone cut in two along a line (auto paint spec, 4): each half on the
//! zone's own corners, and the two on the same ones along the cut.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::slice::FloatSlice;
use zootr_logic::shape::{Rings, area, encloses};
use zootr_seed::map::shown::State;

use super::outline::{Known, cells_in, far, overlay};
use super::{Ground, Outline, Zone};

/// How far past the zone's edge the line's ends reach, in m.
const PAST: f32 = 0.5;
/// A piece under this, in m², is no piece: a line along an edge shaves off
/// ones nobody drew.
const SHAVED: f32 = 0.05;

/// Why a line doesn't cut a zone in two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Uncut {
    /// It leaves the zone whole.
    Whole,
    /// It makes this many pieces.
    Pieces(usize),
    /// A piece has too little ground to outline.
    Little,
}

/// A shape's ground, in m²: its first ring's, less its holes'.
fn size(shape: &Rings) -> f32 {
    let holes: f32 = shape.iter().skip(1).map(|r| area(r)).sum();
    shape.first().map_or(0.0, |r| area(r)) - holes
}

/// `end` of a line that comes from `before`, or where going straight on
/// takes it just past the edge of `rings` when it stops inside.
fn past(rings: &Rings, before: [f32; 2], end: [f32; 2]) -> [f32; 2] {
    let long = far(before, end);
    if long == 0.0 || !encloses(rings, end) {
        return end;
    }
    let on = [0, 1].map(|k| (end[k] - before[k]) / long);
    // How far along the way on it meets the edge from `a` to `b`.
    let meets = |(a, b): (&[f32; 2], &[f32; 2])| {
        let edge = [b[0] - a[0], b[1] - a[1]];
        let to = [a[0] - end[0], a[1] - end[1]];
        let turn = on[0] * edge[1] - on[1] * edge[0];
        let along = (to[0] * edge[1] - to[1] * edge[0]) / turn;
        let up = (to[0] * on[1] - to[1] * on[0]) / turn;
        (turn != 0.0 && along >= 0.0 && (0.0..=1.0).contains(&up)).then_some(along)
    };
    let edges = (rings.iter()).flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)));
    let out = edges.filter_map(meets).min_by(f32::total_cmp);
    let out = out.unwrap_or_default() + PAST;
    [0, 1].map(|k| end[k] + on[k] * out)
}

/// `line` with its two ends past the edge of `rings`.
fn reaching(rings: &Rings, line: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = line.to_vec();
    if let [first, second, ..] = *line {
        out[0] = past(rings, second, first);
    }
    if let [.., before, last] = *line {
        let end = out.len() - 1;
        out[end] = past(rings, before, last);
    }
    out
}

/// The two halves of `rings` along `line`, the bigger first, with the
/// shapes it doesn't touch.
fn halves(rings: &Rings, line: &[[f32; 2]]) -> Result<[Vec<Rings>; 2], Uncut> {
    let line = reaching(rings, line);
    let mut whole = vec![];
    let mut cut: Vec<Vec<Rings>> = vec![];
    for shape in overlay(rings, &vec![], OverlayRule::Union) {
        let mut pieces: Vec<Rings> = shape.slice_by(&line, FillRule::EvenOdd);
        pieces.retain(|p| size(p) >= SHAVED);
        match pieces.len() {
            0 | 1 => whole.push(shape),
            _ => cut.push(pieces),
        }
    }
    let pieces = cut.iter().map(Vec::len).sum();
    let two = cut.pop().ok_or(Uncut::Whole)?;
    let Ok([a, b]) = <[Rings; 2]>::try_from(two) else {
        return Err(Uncut::Pieces(pieces));
    };
    if pieces > 2 {
        return Err(Uncut::Pieces(pieces));
    }
    let (big, small) = if size(&a) >= size(&b) { (a, b) } else { (b, a) };
    whole.insert(0, big);
    Ok([whole, vec![small]])
}

impl Ground {
    /// The outlines of `zone`'s two halves along `line`, x and z, whose ends
    /// reach past its edge by themselves. The bigger is first, with the
    /// zone's shapes the line doesn't touch.
    pub fn cut(
        &self,
        zone: &Zone,
        line: &[[f32; 2]],
        state: &(impl State + Sync),
    ) -> Result<[Outline; 2], Uncut> {
        let [big, small] = halves(&zone.0, line)?;
        let painted = self.heights(zone, state);
        let known = Known {
            own: &zone.0,
            others: vec![],
        };
        let half = |shapes: Vec<Rings>| {
            let rings: Rings = (shapes.concat().iter()).map(|r| known.exact(r)).collect();
            let cells = cells_in(&rings);
            let mut own = painted.clone();
            own.retain(|at, _| cells.contains(at));
            self.stood_on(&own, rings, &[zone], state)
                .ok_or(Uncut::Little)
        };
        Ok([half(big)?, half(small)?])
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Presence;

    use super::super::Level;
    use super::super::tests::{ground, slab};
    use super::*;

    const ALWAYS: fn(Option<&Presence>) -> bool = |_| true;

    fn ring(l: f32, t: f32, r: f32, b: f32) -> Vec<[f32; 2]> {
        vec![[l, t], [r, t], [r, b], [l, b]]
    }

    fn cut(rings: Rings, line: &[[f32; 2]]) -> Result<[Outline; 2], Uncut> {
        let yard = ground(vec![slab("Fake_Floor", 0.0, None)], vec![]);
        yard.cut(&(rings, Level::Near(0.0)), line, &ALWAYS)
    }

    fn sizes(made: &Outline) -> Vec<f32> {
        made.rings.iter().map(|r| area(r).round()).collect()
    }

    /// Two clicks inside are enough, the bigger half comes first, and the
    /// two are on the same corners along the cut.
    #[test]
    fn a_line_cuts_a_zone_in_two() {
        let made = cut(vec![ring(0.0, 0.0, 10.0, 10.0)], &[[3.0, 4.0], [3.0, 6.0]]);
        let [big, small] = made.unwrap();
        assert_eq!((sizes(&big), sizes(&small)), (vec![70.0], vec![30.0]));
        for corner in [[3.0, 0.0], [3.0, 10.0]] {
            assert!(big.rings[0].contains(&corner), "{big:?}");
            assert!(small.rings[0].contains(&corner), "{small:?}");
        }
        assert!(small.rings[0].contains(&[0.0, 0.0]), "{small:?}");
        assert!(small.heights[0].iter().all(|y| *y == 0.0));
        assert!(small.at[0] < 3.0 && big.at[0] > 3.0);
    }

    /// A line with a corner in it is the border as drawn.
    #[test]
    fn the_cut_keeps_its_corners() {
        let line = [[5.0, 1.0], [7.0, 5.0], [5.0, 9.0]];
        let [big, small] = cut(vec![ring(0.0, 0.0, 10.0, 10.0)], &line).unwrap();
        for half in [&big, &small] {
            let on = |p: &[f32; 2]| far(*p, [7.0, 5.0]) < 0.01;
            assert!(half.rings[0].iter().any(on), "{half:?}");
        }
        let shared = |p: &&[f32; 2]| small.rings[0].contains(p);
        assert_eq!(big.rings[0].iter().filter(shared).count(), 3);
    }

    /// Shapes the line doesn't touch are the bigger half's.
    #[test]
    fn a_shape_out_of_the_way_goes_with_the_bigger_half() {
        let two = vec![ring(0.0, 0.0, 4.0, 10.0), ring(6.0, 0.0, 10.0, 10.0)];
        let [big, small] = cut(two, &[[1.0, 3.0], [3.0, 3.0]]).unwrap();
        assert_eq!((sizes(&big), sizes(&small)), (vec![28.0, 40.0], vec![12.0]));
    }

    /// One that leaves it whole, or makes more than two of it, says so.
    #[test]
    fn a_line_that_doesnt_make_two_is_refused() {
        let square = || vec![ring(0.0, 0.0, 10.0, 10.0)];
        let why = |rings, line: &[[f32; 2]]| cut(rings, line).unwrap_err();
        assert_eq!(why(square(), &[[12.0, 0.0], [12.0, 10.0]]), Uncut::Whole);
        // In through one side and out by it, twice.
        let zigzag = [
            [-1.0, 1.0],
            [5.0, 2.0],
            [-1.0, 3.0],
            [5.0, 8.0],
            [-1.0, 9.0],
        ];
        assert_eq!(why(square(), &zigzag), Uncut::Pieces(3));
        let two = vec![ring(0.0, 0.0, 4.0, 10.0), ring(6.0, 0.0, 10.0, 10.0)];
        assert_eq!(why(two, &[[-1.0, 3.0], [11.0, 3.0]]), Uncut::Pieces(4));
        // Only to the hole in its middle.
        let ringed = vec![ring(0.0, 0.0, 10.0, 10.0), ring(4.0, 4.0, 6.0, 6.0)];
        assert_eq!(why(ringed.clone(), &[[1.0, 5.0], [3.0, 5.0]]), Uncut::Whole);
        let across = cut(ringed, &[[1.0, 5.0], [9.0, 5.0]]).unwrap();
        assert_eq!(across.map(|h| sizes(&h)), [[48.0], [48.0]]);
    }
}
