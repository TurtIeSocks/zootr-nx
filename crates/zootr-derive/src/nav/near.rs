//! Triangles by where they lie, so a line is tested against the few near
//! it instead of every one a level has. A tree of boxes: each bounds its
//! triangles, and a line looks only inside the boxes its own bounds touch.

use ounce_formats::par_join;
use ounce_formats::vec3::add;

use super::floors::Tri;

/// How far past its triangles' corners a box reaches, in m: far more than
/// a test on a triangle rounds by, so none a test would find is left out.
const PAD: f32 = 0.05;
/// The most triangles a box holds before it splits in two.
const LEAF: usize = 4;
/// The deepest the tree gets: each split halves a box's triangles, and
/// their count fits in 32 bits.
const DEPTH: usize = 32;
/// The fewest triangles a box's two halves are built at once for: under
/// it, starting a thread costs more than the half does.
const APART: usize = 1 << 14;

/// A box: a leaf with `len` triangles from `at` on, or with none, a
/// branch whose two halves are the boxes `at` and `at + 1`.
#[derive(Clone, Copy, Debug, Default)]
struct Node {
    lo: [f32; 3],
    hi: [f32; 3],
    at: u32,
    len: u32,
}

/// Triangles in a tree of boxes.
#[derive(Clone, Debug, Default)]
pub struct Near {
    nodes: Vec<Node>,
    /// The triangles, each leaf's together, and where each stood in the
    /// list they came in.
    triangles: Vec<Tri>,
    ids: Vec<u32>,
}

/// The lowest and highest of `points` on each axis.
fn bounds<'p>(points: impl Iterator<Item = &'p [f32; 3]>) -> ([f32; 3], [f32; 3]) {
    points.fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), v| {
        (
            std::array::from_fn(|i| lo[i].min(v[i])),
            std::array::from_fn(|i| hi[i].max(v[i])),
        )
    })
}

impl Near {
    /// The tree of `triangles`.
    pub fn of(triangles: impl Iterator<Item = Tri>) -> Self {
        let given: Vec<Tri> = triangles.collect();
        let boxes: Vec<_> = given.iter().map(|t| bounds(t.iter())).collect();
        let lay = Lay {
            middles: boxes.iter().map(|(lo, hi)| add(*lo, *hi)).collect(),
            boxes,
        };
        let mut order: Vec<u32> = (0..given.len() as u32).collect();
        let mut nodes = match given.len() {
            0 => vec![],
            n => vec![Node::default(); count(n)],
        };
        if let Some((root, under)) = nodes.split_first_mut() {
            *root = lay.split(&mut order, 0, 1, under);
        }
        Self {
            nodes,
            triangles: order.iter().map(|&i| given[i as usize]).collect(),
            ids: order,
        }
    }

    /// Whether `hit` holds for any triangle the line from `a` to `b` may
    /// pass through, given with its place in the list the tree was built
    /// from: each one whose box the line's bounds touch, in no set order.
    ///
    /// A line straight up or down is taken as endlessly long. Standing in
    /// an upright triangle's plane it crosses that plane nowhere, and
    /// [`through`](super::mesh::through) answers by how its sums round,
    /// the same however far over or under the triangle the line is. Every
    /// triangle in the line's column is given, so those answers stay what
    /// testing every triangle gives. Without it Ganon's Castle gains a
    /// Hover Boots link between rooms 1 and 5, which already link with no
    /// item, off one wall triangle's rounding.
    pub fn any(&self, a: [f32; 3], b: [f32; 3], mut hit: impl FnMut(usize, &Tri) -> bool) -> bool {
        let (lo, hi) = reach(a, b);
        let mut found = false;
        self.leaves(lo, hi, |node| {
            found = self.in_leaf(node, &mut hit);
            found
        });
        found
    }

    /// The boxes the bounds of `lines`, taken together, touch: what each
    /// of them is then looked up in ([`Among::any`]), from one walk down
    /// the tree for them all. Lines that lie close together (the rays
    /// round a spot, a triangle's edges) share most of the way down.
    pub fn among(&self, lines: &[[[f32; 3]; 2]]) -> Among<'_> {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for [a, b] in lines {
            let (from, to) = reach(*a, *b);
            for i in 0..3 {
                lo[i] = lo[i].min(from[i]);
                hi[i] = hi[i].max(to[i]);
            }
        }
        let mut leaves = vec![];
        self.leaves(lo, hi, |node| {
            leaves.push(*node);
            false
        });
        Among { near: self, leaves }
    }

    /// Each leaf whose box the bounds from `lo` to `hi` touch, until
    /// `stop` says so of one.
    fn leaves(&self, lo: [f32; 3], hi: [f32; 3], mut stop: impl FnMut(&Node) -> bool) {
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = [0u32; DEPTH + 1];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let node = &self.nodes[stack[top] as usize];
            if node.apart(lo, hi) {
                continue;
            }
            if node.len == 0 {
                stack[top] = node.at;
                stack[top + 1] = node.at + 1;
                top += 2;
            } else if stop(node) {
                return;
            }
        }
    }

    /// Whether `hit` holds for any triangle of the leaf `node`.
    fn in_leaf(&self, node: &Node, hit: &mut impl FnMut(usize, &Tri) -> bool) -> bool {
        let mut i = node.at as usize;
        let end = i + node.len as usize;
        while i < end {
            if hit(self.ids[i] as usize, &self.triangles[i]) {
                return true;
            }
            i += 1;
        }
        false
    }
}

impl Node {
    /// Whether the bounds from `lo` to `hi` stay clear of it.
    fn apart(&self, lo: [f32; 3], hi: [f32; 3]) -> bool {
        hi[0] < self.lo[0]
            || lo[0] > self.hi[0]
            || hi[1] < self.lo[1]
            || lo[1] > self.hi[1]
            || hi[2] < self.lo[2]
            || lo[2] > self.hi[2]
    }
}

/// The bounds a line from `a` to `b` looks within: its own, or for one
/// straight up or down, its whole column ([`Near::any`]).
fn reach(a: [f32; 3], b: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let mut lo = [
        f32::MAX.min(a[0]).min(b[0]),
        f32::MAX.min(a[1]).min(b[1]),
        f32::MAX.min(a[2]).min(b[2]),
    ];
    let mut hi = [
        f32::MIN.max(a[0]).max(b[0]),
        f32::MIN.max(a[1]).max(b[1]),
        f32::MIN.max(a[2]).max(b[2]),
    ];
    if a[0] == b[0] && a[2] == b[2] {
        (lo[1], hi[1]) = (f32::MIN, f32::MAX);
    }
    (lo, hi)
}

/// The leaves of a tree that some lines' bounds touch together
/// ([`Near::among`]).
pub struct Among<'n> {
    near: &'n Near,
    leaves: Vec<Node>,
}

impl Among<'_> {
    /// [`Near::any`] for the line from `a` to `b`, one of the lines these
    /// leaves were found for: the same triangles are given, those of each
    /// leaf the line's own bounds touch.
    pub fn any(&self, a: [f32; 3], b: [f32; 3], mut hit: impl FnMut(usize, &Tri) -> bool) -> bool {
        let (lo, hi) = reach(a, b);
        let mut i = 0;
        while i < self.leaves.len() {
            let node = &self.leaves[i];
            if !node.apart(lo, hi) && self.near.in_leaf(node, &mut hit) {
                return true;
            }
            i += 1;
        }
        false
    }
}

/// How many boxes the tree of `n` triangles has.
fn count(n: usize) -> usize {
    match n {
        0..=LEAF => 1,
        _ => 1 + count(n / 2) + count(n - n / 2),
    }
}

/// What a tree is laid out by: each triangle's own box, and twice its
/// middle (its box's two corners, summed).
struct Lay {
    boxes: Vec<([f32; 3], [f32; 3])>,
    middles: Vec<[f32; 3]>,
}

impl Lay {
    /// The box of the triangles `order` names, the first of them at
    /// `first` in the tree's order: a leaf, or a branch split at the
    /// middle one along the axis their middles spread furthest on.
    ///
    /// `under` is the room for the boxes under it, which starts at `base`
    /// in the tree: a branch's two halves first, then all of the first
    /// half's, then all of the second's. Each half's room is known before
    /// it's built ([`count`]), so two big halves are built at once.
    fn split(&self, order: &mut [u32], first: usize, base: usize, under: &mut [Node]) -> Node {
        if order.len() <= LEAF {
            let own = order.iter().map(|&i| self.boxes[i as usize]);
            let (lo, hi) = own.fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), own| {
                (
                    std::array::from_fn(|k| lo[k].min(own.0[k] - PAD)),
                    std::array::from_fn(|k| hi[k].max(own.1[k] + PAD)),
                )
            });
            return Node {
                lo,
                hi,
                at: first as u32,
                len: order.len() as u32,
            };
        }
        let middle = |i: &u32| &self.middles[*i as usize];
        let (from, to) = bounds(order.iter().map(middle));
        let axis = (0..3)
            .max_by(|&i, &j| (to[i] - from[i]).total_cmp(&(to[j] - from[j])))
            .unwrap_or(0);
        let (half, big) = (order.len() / 2, order.len() >= APART);
        order.select_nth_unstable_by(half, |i, j| middle(i)[axis].total_cmp(&middle(j)[axis]));
        let (left, right) = order.split_at_mut(half);
        let (halves, rest) = under.split_at_mut(2);
        let (under_left, under_right) = rest.split_at_mut(count(half) - 1);
        let second = base + 2 + under_left.len();
        let mut one = || self.split(left, first, base + 2, under_left);
        let mut other = || self.split(right, first + half, second, under_right);
        let (one, other) = if big {
            par_join(one, other)
        } else {
            (one(), other())
        };
        halves.copy_from_slice(&[one, other]);
        // A branch's box is its halves' together: the lowest and highest
        // of the same padded corners as every triangle under it gives.
        Node {
            lo: std::array::from_fn(|k| one.lo[k].min(other.lo[k])),
            hi: std::array::from_fn(|k| one.hi[k].max(other.hi[k])),
            at: base as u32,
            len: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mesh::through;
    use super::*;

    /// Numbers from a seed, the same each run: a 64-bit xorshift.
    struct Dice(u64);

    impl Dice {
        /// The next number, from 0 up to 1.
        fn roll(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }

        /// A point within `size` of `near` on each axis.
        fn point(&mut self, near: [f32; 3], size: f32) -> [f32; 3] {
            near.map(|c| c + (self.roll() - 0.5) * 2.0 * size)
        }
    }

    /// Triangles of every size strewn through a 100 m cube: slivers, walls
    /// and floors on the axes, and corners that meet.
    fn strewn(dice: &mut Dice, count: usize) -> Vec<Tri> {
        (0..count)
            .map(|i| {
                let at = dice.point([0.0; 3], 50.0);
                let size = [0.01, 0.5, 3.0, 40.0][i % 4];
                let mut t = [(); 3].map(|_| dice.point(at, size));
                match i % 7 {
                    // Flat on an axis: a floor, or a wall.
                    0 => t = t.map(|v| [v[0], at[1], v[2]]),
                    1 => t = t.map(|v| [at[0], v[1], v[2]]),
                    // Corners on whole metres, which lines start from too.
                    2 => t = t.map(|v| v.map(f32::round)),
                    _ => {}
                }
                t
            })
            .collect()
    }

    #[test]
    fn a_line_finds_through_the_tree_what_it_finds_testing_every_triangle() {
        let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
        for count in [0, 1, 3, 4, 5, 9, 700] {
            let triangles = strewn(&mut dice, count);
            let near = Near::of(triangles.iter().copied());
            for i in 0..4000 {
                let a = dice.point([0.0; 3], 55.0).map(|c| match i % 3 {
                    0 => c.round(),
                    _ => c,
                });
                let b = match i % 5 {
                    // Straight down, as a fall is tested.
                    0 => [a[0], a[1] - dice.roll() * 30.0, a[2]],
                    // Level, as a walk is.
                    1 => [a[0] + dice.roll() * 4.0, a[1], a[2] - dice.roll() * 4.0],
                    2 => dice.point(a, 60.0),
                    _ => dice.point(a, 3.0),
                };
                let every: Vec<usize> = (0..triangles.len())
                    .filter(|&j| through(a, b, &triangles[j]))
                    .collect();
                let mut found = vec![];
                near.any(a, b, |j, t| {
                    assert_eq!(*t, triangles[j]);
                    if through(a, b, t) {
                        found.push(j);
                    }
                    false
                });
                found.sort_unstable();
                assert_eq!(found, every, "{count} triangles, from {a:?} to {b:?}");
                let first = near.any(a, b, |_, t| through(a, b, t));
                assert_eq!(first, !every.is_empty());
            }
        }
    }

    /// The rays round a spot, a triangle's edges, a line straight down:
    /// looked up together, each is given the triangles it is alone, to
    /// the last one.
    #[test]
    fn lines_looked_up_together_are_each_given_what_they_are_alone() {
        let mut dice = Dice(0x0A11_706E_74E5);
        for count in [0, 1, 5, 9, 700, 6000] {
            let triangles = strewn(&mut dice, count);
            let near = Near::of(triangles.iter().copied());
            for i in 0..600 {
                let o = dice.point([0.0; 3], 55.0);
                let far = [0.5, 2.0, 30.0][i % 3];
                let mut lines: Vec<[[f32; 3]; 2]> = (0..1 + i % 8)
                    .map(|_| [dice.point(o, far), dice.point(o, far)])
                    .collect();
                lines.push([o, [o[0], o[1] - dice.roll() * 30.0, o[2]]]);
                let among = near.among(&lines);
                for [a, b] in lines {
                    type Hit<'a> = &'a mut dyn FnMut(usize, &Tri) -> bool;
                    let given = |any: &dyn Fn(Hit) -> bool| {
                        let mut given = vec![];
                        any(&mut |j, t| {
                            assert_eq!(*t, triangles[j]);
                            given.push(j);
                            false
                        });
                        given.sort_unstable();
                        given
                    };
                    let alone = given(&|hit| near.any(a, b, hit));
                    let together = given(&|hit| among.any(a, b, hit));
                    assert_eq!(together, alone, "{count} triangles, from {a:?} to {b:?}");
                    let crossed = |_, t: &Tri| through(a, b, t);
                    assert_eq!(among.any(a, b, crossed), near.any(a, b, crossed));
                }
            }
        }
    }

    #[test]
    fn a_line_up_from_over_an_upright_triangle_finds_it_however_far_under() {
        let mut dice = Dice(0xD1CE);
        // Corners a 1024th of a metre apart at the least, as the game's are.
        let fine = |v: [f32; 3]| v.map(|c| (c * 1024.0).round() / 1024.0);
        let (mut apart, mut seen) = (0, 0);
        for _ in 0..4000 {
            // An upright wall's half: its top edge level, a corner under one end.
            let p = fine(dice.point([0.0; 3], 50.0));
            let r = fine([p[0] + dice.roll() * 3.0, p[1], p[2] - dice.roll() * 3.0]);
            let q = fine([r[0], r[1] - dice.roll() * 3.0, r[2]]);
            let wall = [p, q, r];
            let near = Near::of([wall].into_iter());
            // Up from a metre over the middle of its top edge.
            let a = [(p[0] + r[0]) / 2.0, p[1] + 1.0, (p[2] + r[2]) / 2.0];
            let b = [a[0], a[1] + dice.roll(), a[2]];
            let every = through(a, b, &wall);
            assert_eq!(
                near.any(a, b, |_, t| through(a, b, t)),
                every,
                "{wall:?} {a:?} {b:?}"
            );
            seen += 1;
            apart += usize::from(every);
        }
        // Some of them do read as crossed, a metre clear of the wall: the
        // case is real, and the tree keeps it.
        assert!(apart > 0, "none of {seen} lines read as crossing");
    }

    #[test]
    fn each_triangle_keeps_its_place_and_sits_in_one_leaf_of_a_box_that_holds_it() {
        let mut dice = Dice(7);
        // A few, and enough that the halves are built at once.
        for count in [333, 3 * APART + 1] {
            let triangles = strewn(&mut dice, count);
            let near = Near::of(triangles.iter().copied());
            let mut ids = near.ids.clone();
            ids.sort_unstable();
            assert_eq!(ids, (0..count as u32).collect::<Vec<u32>>());
            assert!(near.nodes.iter().all(|n| n.len as usize <= LEAF));
            // From the top down: each box once, each inside the one over
            // it, each leaf's triangles inside it and in the tree's order.
            let (mut boxes, mut next, mut stack) = (0, 0, vec![(0, [f32::MIN; 3], [f32::MAX; 3])]);
            while let Some((at, lo, hi)) = stack.pop() {
                let node = near.nodes[at];
                boxes += 1;
                assert!((0..3).all(|k| node.lo[k] >= lo[k] && node.hi[k] <= hi[k]));
                if node.len == 0 {
                    // The first half last, so it's the next one looked at.
                    stack.push((node.at as usize + 1, node.lo, node.hi));
                    stack.push((node.at as usize, node.lo, node.hi));
                    continue;
                }
                assert_eq!(node.at, next, "leaves hold the triangles in order");
                next += node.len;
                for i in node.at..node.at + node.len {
                    let t = near.triangles[i as usize];
                    assert_eq!(t, triangles[near.ids[i as usize] as usize]);
                    let inside =
                        |v: &[f32; 3]| (0..3).all(|k| v[k] > node.lo[k] && v[k] < node.hi[k]);
                    assert!(t.iter().all(inside));
                }
            }
            assert_eq!((boxes, next as usize), (near.nodes.len(), count));
        }
    }
}
