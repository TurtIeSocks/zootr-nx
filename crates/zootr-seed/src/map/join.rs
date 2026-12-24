//! Floor zones joined into one outline (draw the logic spec, 3): drawn on
//! a grid, small gaps closed, and traced as the dungeon rooms are.

use zootr_logic::shape::{Rings, crossings};

use super::rooms::Mask;

/// A cell's side, in m.
const CELL: f32 = 0.25;
/// Gaps under twice this, in m, are closed. The navmesh keeps off what
/// stands on the floor, so a chest by a wall cuts a notch it would stand
/// outside of: of 344 checks in seven maps, 248 stand inside their room's
/// zones joined as they are, 274 with this, and 281 with twice it.
const REACH: f32 = 1.0;
/// How far an outline may stray from the cells' edges, in m. The navmesh's
/// edges are teeth: within 0.19 m the seven maps' rooms took 22,000 corners,
/// within this 5,500, too few to crowd the map, with 278 checks inside.
const STRAY: f32 = 0.5;
/// A stretch or a hole under this, in m², is a sliver, as a floor zone is.
const SPECK: f32 = 1.0;

/// A grid of cells over a part of the map.
struct Grid {
    left: f32,
    top: f32,
    width: usize,
    height: usize,
}

impl Grid {
    /// The grid over `zones`, with room round them to close a gap in.
    fn over(zones: &[&Rings]) -> Option<Self> {
        let corners = || zones.iter().flat_map(|z| z.iter().flatten());
        corners().next()?;
        let [left, top] =
            [0, 1].map(|i| corners().map(|p| p[i]).fold(f32::MAX, f32::min) - 2.0 * REACH);
        let [right, bottom] =
            [0, 1].map(|i| corners().map(|p| p[i]).fold(f32::MIN, f32::max) + 2.0 * REACH);
        let cells = |from: f32, to: f32| ((to - from) / CELL).ceil() as usize;
        Some(Grid {
            left,
            top,
            width: cells(left, right),
            height: cells(top, bottom),
        })
    }

    /// The cells whose middle lies in one of `zones`.
    fn cells(&self, zones: &[&Rings]) -> Vec<bool> {
        let mut out = vec![false; self.width * self.height];
        let column = |x: f32| {
            let at = ((x - self.left) / CELL - 0.5).ceil();
            (at.max(0.0) as usize).min(self.width)
        };
        for zone in zones {
            for (row, line) in out.chunks_mut(self.width).enumerate() {
                let z = self.top + (row as f32 + 0.5) * CELL;
                for [a, b] in crossings(zone, z).as_chunks::<2>().0 {
                    line[column(*a)..column(*b)].fill(true);
                }
            }
        }
        out
    }

    /// `cells` and every cell within [`REACH`] of them.
    fn grown(&self, cells: &[bool]) -> Vec<bool> {
        let far = (REACH / CELL) as i32;
        let round: Vec<(i32, i32)> = (-far..=far)
            .flat_map(|y| (-far..=far).map(move |x| (x, y)))
            .filter(|(x, y)| x * x + y * y <= far * far)
            .collect();
        let at = |x: i32, y: i32| {
            let on = (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y);
            on.then(|| y as usize * self.width + x as usize)
        };
        let mut out = cells.to_vec();
        for i in (0..cells.len()).filter(|&i| cells[i]) {
            let (x, y) = ((i % self.width) as i32, (i / self.width) as i32);
            // A cell with none missing beside it adds nothing its
            // neighbours don't.
            let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            if beside
                .iter()
                .all(|(a, b)| at(x + a, y + b).is_none_or(|n| cells[n]))
            {
                continue;
            }
            for n in round.iter().filter_map(|(a, b)| at(x + a, y + b)) {
                out[n] = true;
            }
        }
        out
    }
}

/// One outline round `zones`: a ring round each stretch and each hole.
/// Gaps under twice [`REACH`] are closed, but where one of `others` lies,
/// and so are slivers, but for the widest ring.
/// None where there's too little floor to outline.
pub fn joined(zones: &[&Rings], others: &[&Rings]) -> Option<Rings> {
    let grid = Grid::over(zones)?;
    let not = |cells: Vec<bool>| cells.into_iter().map(|c| !c).collect::<Vec<_>>();
    let picked = grid.cells(zones);
    let taken = grid.cells(others);
    let closed = not(grid.grown(&not(grid.grown(&picked))));
    let inside: Vec<bool> = (0..picked.len())
        .map(|i| picked[i] || closed[i] && !taken[i])
        .collect();
    let frame = [
        grid.left,
        grid.top,
        grid.width as f32 * CELL,
        grid.height as f32 * CELL,
    ];
    let room = (Mask::of_one(grid.width, &inside).traced(frame, STRAY / CELL)).pop()?;
    let widest = (room.outline.iter().map(|r| area(r))).fold(0.0, f32::max);
    let rings: Rings = (room.outline.into_iter())
        .filter(|r| r.len() >= 3 && (area(r) >= SPECK || area(r) == widest))
        .collect();
    (!rings.is_empty()).then_some(rings)
}

/// The floor `ring` encloses, in m².
fn area(ring: &[[f32; 2]]) -> f32 {
    let next = ring.iter().cycle().skip(1);
    let twice: f32 = (ring.iter().zip(next))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum();
    twice.abs() / 2.0
}

#[cfg(test)]
mod tests {
    use zootr_logic::shape::encloses;

    use super::*;

    /// A box from `a` to `b`.
    fn rect(a: [f32; 2], b: [f32; 2]) -> Rings {
        vec![vec![a, [b[0], a[1]], b, [a[0], b[1]]]]
    }

    /// Two zones side by side are one outline, with no line between them.
    #[test]
    fn zones_side_by_side_join_into_one_ring() {
        let (west, east) = (rect([0.0, 0.0], [5.0, 5.0]), rect([5.0, 0.0], [10.0, 5.0]));
        let both = joined(&[&west, &east], &[]).unwrap();
        assert_eq!(both.len(), 1, "{both:?}");
        assert!(both[0].len() <= 8, "a box in few corners: {both:?}");
        assert!(encloses(&both, [5.0, 2.5]) && !encloses(&both, [11.0, 2.5]));
    }

    /// A ledge over a pool, both picked, stays inside.
    #[test]
    fn a_zone_over_another_cuts_no_hole() {
        let (pool, ledge) = (rect([0.0, 0.0], [9.0, 9.0]), rect([3.0, 3.0], [6.0, 6.0]));
        let both = joined(&[&pool, &ledge], &[]).unwrap();
        assert!(encloses(&both, [4.5, 4.5]), "{both:?}");
    }

    /// The notch a chest by a wall cuts is closed. A wide hole is kept,
    /// and so is a thin zone nobody picked.
    #[test]
    fn a_small_gap_closes_unless_another_zone_lies_in_it() {
        let notched = vec![vec![
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 1.5],
            [5.5, 1.5],
            [5.5, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [0.0, 10.0],
        ]];
        let shut = joined(&[&notched], &[]).unwrap();
        assert!(encloses(&shut, [4.75, 1.0]), "{shut:?}");
        let stream = rect([4.0, 0.0], [5.5, 1.5]);
        let kept = joined(&[&notched], &[&stream]).unwrap();
        assert!(!encloses(&kept, [4.75, 0.75]), "{kept:?}");
        let mut wide = rect([0.0, 0.0], [12.0, 12.0]);
        wide.extend(rect([4.0, 4.0], [8.0, 8.0]));
        assert!(!encloses(&joined(&[&wide], &[]).unwrap(), [6.0, 6.0]));
    }

    /// Nothing to outline, and too little of it.
    #[test]
    fn no_floor_makes_no_outline() {
        assert_eq!(joined(&[], &[]), None);
        assert_eq!(joined(&[&rect([0.0, 0.0], [0.1, 0.1])], &[]), None);
    }

    /// Teeth along an edge thin out, and a hole too small to be floor
    /// closes, unless it's all there is.
    #[test]
    fn teeth_and_specks_go() {
        let mut saw = vec![[0.0, 10.0], [0.0, 0.0]];
        saw.extend((0..80u8).map(|i| [f32::from(i) * 0.25, f32::from(i % 2) * 0.25]));
        saw.extend([[20.0, 0.0], [20.0, 10.0]]);
        let teeth = joined(&[&vec![saw]], &[]).unwrap();
        assert!(teeth[0].len() <= 8, "{teeth:?}");
        let mut holed = rect([0.0, 0.0], [10.0, 10.0]);
        holed.extend(rect([4.0, 4.0], [7.0, 7.0]));
        let sliver = rect([1.0, 1.0], [1.75, 1.75]);
        holed.extend(sliver.clone());
        assert_eq!(joined(&[&holed], &[&sliver]).unwrap().len(), 2);
        let little = rect([0.0, 0.0], [0.9, 0.9]);
        assert_eq!(joined(&[&little], &[]).unwrap().len(), 1);
    }
}
