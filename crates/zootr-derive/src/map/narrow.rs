//! The spots a wide statue would shut: with one there, what's left of its
//! room's floor falls in two (enemy souls spec, "What Link sees").

use std::collections::{HashMap, HashSet};

use ounce_formats::vec3::flat;

use super::plan::Plan;

/// How far from the middle of the widest statue Link's own middle stays: a
/// Peahat's body, 1.5 m, and Link's, which the navmesh keeps off walls.
const WIDEST: f32 = 1.8;

/// How far apart the floor is read, in metres.
const STEP: f32 = 0.2;

/// How much higher the next reading may be on one floor.
const RISE: f32 = 1.2;

/// The floor a spot is over: how far beside it, and how far below or above.
/// One with none, over a pit or in the water, has no way to shut.
const BESIDE: f32 = 1.5;
const BELOW: f32 = 8.0;

/// A piece of floor smaller than this, in square metres, is a corner cut
/// off, and leads nowhere.
const PIECE: f32 = 1.0;

type Cell = (i32, i32, usize);

/// A room's floor, read every [`STEP`]: the heights over each point.
pub struct Floor(HashMap<(i32, i32), Vec<f32>>);

impl Floor {
    /// The floor of `plan`'s dungeon room `room`.
    pub fn of(plan: &Plan, room: u32) -> Self {
        let mut read: HashMap<_, Vec<f32>> = HashMap::new();
        for face in plan.faces.iter().filter(|f| f.dungeon_room == Some(room)) {
            let ring: Vec<_> = face.ring.iter().map(|&v| plan.vertices[v]).collect();
            let y = ring.iter().map(|p| p[1]).sum::<f32>() / ring.len() as f32;
            let [across, along] = [0, 2].map(|axis| {
                let at = |p: &[f32; 3]| p[axis] / STEP;
                let low = ring.iter().map(at).fold(f32::MAX, f32::min);
                let high = ring.iter().map(at).fold(f32::MIN, f32::max);
                low.floor() as i32..=high.ceil() as i32
            });
            for i in across {
                for k in along.clone().filter(|&k| inside(&ring, point(i, k))) {
                    read.entry((i, k)).or_default().push(y);
                }
            }
        }
        Self(read)
    }

    /// Whether the widest statue `at` would cut this floor in two.
    pub fn narrow_at(&self, at: [f32; 3]) -> bool {
        let all: HashSet<Cell> = (self.0.iter())
            .flat_map(|(&(i, k), ys)| (0..ys.len()).map(move |n| (i, k, n)))
            .collect();
        let off = |c: &Cell| flat(point(c.0, c.1), at);
        let under = |c: &&Cell| off(c) < BESIDE && (-BELOW..BESIDE).contains(&(self.y(c) - at[1]));
        let gap = |c: &Cell| (self.y(c) - at[1]).abs() + off(c);
        let nearest = (all.iter().filter(under)).min_by(|a, b| gap(a).total_cmp(&gap(b)));
        let Some(&start) = nearest else {
            return false;
        };
        let mut left = self.piece(start, &mut all.clone());
        left.retain(|c| off(c) > WIDEST);
        let mut pieces = 0;
        while let Some(&start) = left.iter().next() {
            let piece = self.piece(start, &mut left);
            pieces += usize::from(piece.len() as f32 * STEP * STEP > PIECE);
        }
        pieces > 1
    }

    fn y(&self, &(i, k, n): &Cell) -> f32 {
        self.0[&(i, k)][n]
    }

    /// Everywhere in `left` Link walks to from `start`, taken out of it.
    fn piece(&self, start: Cell, left: &mut HashSet<Cell>) -> HashSet<Cell> {
        let mut found = HashSet::new();
        let mut next: Vec<Cell> = left.take(&start).into_iter().collect();
        while let Some(cell) = next.pop() {
            found.insert(cell);
            let (i, k, _) = cell;
            for (i, k) in [(i + 1, k), (i - 1, k), (i, k + 1), (i, k - 1)] {
                let floors = self.0.get(&(i, k)).map_or(0, Vec::len);
                let level = |c: &Cell| (self.y(c) - self.y(&cell)).abs() < RISE;
                let beside = (0..floors).map(|n| (i, k, n)).filter(level);
                next.extend(beside.filter_map(|c| left.take(&c)));
            }
        }
        found
    }
}

fn point(i: i32, k: i32) -> [f32; 3] {
    [i as f32 * STEP, 0.0, k as f32 * STEP]
}

/// Whether `p` is in the convex face `ring`, seen from above.
fn inside(ring: &[[f32; 3]], p: [f32; 3]) -> bool {
    let sides = ring.iter().zip(ring.iter().cycle().skip(1));
    let turns = sides.map(|(a, b)| (b[0] - a[0]) * (p[2] - a[2]) - (b[2] - a[2]) * (p[0] - a[0]));
    let (mut left, mut right) = (false, false);
    for turn in turns {
        left |= turn > 1e-6;
        right |= turn < -1e-6;
    }
    !(left && right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::plan::Face;

    /// A hall `wide` across and 20 m long.
    fn hall(wide: f32) -> Floor {
        let half = wide / 2.0;
        let plan = Plan {
            map: String::new(),
            vertices: vec![
                [-half, 0.0, 0.0],
                [half, 0.0, 0.0],
                [half, 0.0, 20.0],
                [-half, 0.0, 20.0],
            ],
            floors: Vec::new(),
            faces: vec![Face {
                ring: vec![0, 1, 2, 3],
                room: 0,
                dungeon_room: Some(1),
                floor: 0,
            }],
            placed: Vec::new(),
            locks: Vec::new(),
            centers: Vec::new(),
            joins: Vec::new(),
        };
        Floor::of(&plan, 1)
    }

    #[test]
    fn a_statue_shuts_a_hall_no_wider_than_it() {
        assert!(hall(3.0).narrow_at([0.0, 0.0, 10.0]));
        assert!(!hall(6.0).narrow_at([0.0, 0.0, 10.0]));
        // Its far end is no way on.
        assert!(!hall(3.0).narrow_at([0.0, 0.0, 19.5]));
        // Hung high over it, and under it.
        assert!(hall(3.0).narrow_at([0.0, 5.0, 10.0]));
        assert!(!hall(3.0).narrow_at([0.0, -5.0, 10.0]));
    }
}
