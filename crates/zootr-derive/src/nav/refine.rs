//! Finer faces where something stands on open floor: an overworld's
//! navmesh runs on under its rocks, one face spanning several, so a walk
//! from face to face would pass through them all at once.

use std::collections::HashMap;

use ounce_formats::vec3::dist;
use ounce_formats::{Edge, Face, NavMesh};

type Pair = (usize, usize);

fn pair(a: usize, b: usize) -> Pair {
    (a.min(b), a.max(b))
}

/// The faces and their corners as they split.
struct Split {
    vertices: Vec<[f32; 3]>,
    rings: Vec<Vec<usize>>,
    /// Each face's face in the mesh it was cut from.
    from: Vec<usize>,
    touched: Vec<bool>,
    /// The faces each edge rings, by its two corners.
    sides: HashMap<Pair, Vec<usize>>,
    middles: HashMap<Pair, usize>,
}

impl Split {
    fn edges(ring: &[usize]) -> impl Iterator<Item = Pair> + '_ {
        (0..ring.len()).map(|i| pair(ring[i], ring[(i + 1) % ring.len()]))
    }

    fn set(&mut self, f: usize, ring: Vec<usize>) {
        for p in Self::edges(&self.rings[f]) {
            if let Some(s) = self.sides.get_mut(&p) {
                s.retain(|&g| g != f);
            }
        }
        for p in Self::edges(&ring) {
            self.sides.entry(p).or_default().push(f);
        }
        self.rings[f] = ring;
        self.touched[f] = true;
    }

    fn add(&mut self, like: usize, ring: Vec<usize>) -> usize {
        let f = self.rings.len();
        self.rings.push(vec![]);
        self.from.push(self.from[like]);
        self.touched.push(true);
        self.set(f, ring);
        f
    }

    fn length(&self, (a, b): Pair) -> f32 {
        dist(self.vertices[a], self.vertices[b])
    }

    /// Triangle `f`'s longest edge.
    fn longest(&self, f: usize) -> Option<Pair> {
        let ring = &self.rings[f];
        (ring.len() == 3).then_some(())?;
        Self::edges(ring).max_by(|x, y| self.length(*x).total_cmp(&self.length(*y)))
    }

    /// The other triangle edge `e` rings.
    fn across(&self, e: Pair) -> Option<usize> {
        let mut faces = self.sides.get(&e)?.iter().copied();
        faces.find(|&g| self.rings[g].len() == 3 && self.longest(g) != Some(e))
    }

    fn corners(&self, f: usize) -> Vec<[f32; 3]> {
        self.rings[f].iter().map(|&v| self.vertices[v]).collect()
    }

    /// Face `f` as a fan of triangles from its first corner: `f` and the
    /// faces added.
    fn fan(&mut self, f: usize) -> Vec<usize> {
        let ring = self.rings[f].clone();
        let mut out = vec![f];
        self.set(f, vec![ring[0], ring[1], ring[2]]);
        for w in ring[2..].windows(2) {
            out.push(self.add(f, vec![ring[0], w[0], w[1]]));
        }
        out
    }

    /// Edge `a`-`b` cut at its middle in every face it rings: a triangle
    /// splits in two there, a bigger face takes the middle as a corner.
    /// The faces it changed.
    fn cut(&mut self, a: usize, b: usize) -> Vec<usize> {
        let (va, vb) = (self.vertices[a], self.vertices[b]);
        let m = *self.middles.entry(pair(a, b)).or_insert_with(|| {
            self.vertices
                .push(std::array::from_fn(|i| (va[i] + vb[i]) / 2.0));
            self.vertices.len() - 1
        });
        let mut changed = vec![];
        for g in self.sides.get(&pair(a, b)).cloned().unwrap_or_default() {
            let ring = self.rings[g].clone();
            let n = ring.len();
            let Some(i) = (0..n).find(|&i| pair(ring[i], ring[(i + 1) % n]) == pair(a, b)) else {
                continue;
            };
            let (p, q) = (ring[i], ring[(i + 1) % n]);
            if n == 3 {
                let c = ring[(i + 2) % 3];
                self.set(g, vec![p, m, c]);
                changed.push(self.add(g, vec![m, q, c]));
            } else {
                let mut ring = ring;
                ring.insert(i + 1, m);
                self.set(g, ring);
            }
            changed.push(g);
        }
        changed
    }
}

/// `mesh` with each face `wants` asks for (by its corners) cut until no
/// edge of it is longer than `size`, and each face's face in `mesh`.
/// Faces keep their order: each one's pieces stand where it stood.
pub fn refined(
    mesh: &NavMesh,
    wants: impl Fn(&[[f32; 3]]) -> bool,
    size: f32,
) -> (NavMesh, Vec<usize>) {
    let n = mesh.faces.len();
    let mut s = Split {
        vertices: mesh.vertices.clone(),
        rings: vec![vec![]; n],
        from: (0..n).collect(),
        touched: vec![false; n],
        sides: HashMap::new(),
        middles: HashMap::new(),
    };
    for f in 0..n {
        s.rings[f] = mesh.ring(f).iter().map(|e| e.a).collect();
        for p in Split::edges(&s.rings[f]) {
            s.sides.entry(p).or_default().push(f);
        }
    }
    let mut work: Vec<usize> = (0..n).filter(|&f| wants(&s.corners(f))).collect();
    work = work.into_iter().flat_map(|f| s.fan(f)).collect();
    while let Some(f) = work.pop() {
        if s.rings[f].len() != 3 || !wants(&s.corners(f)) {
            continue;
        }
        let Some(mut e) = s.longest(f).filter(|&e| s.length(e) > size) else {
            continue;
        };
        // Cut where the longest edges meet (Rivara): a triangle is only
        // ever cut across its longest edge, so none grows thin.
        while let Some(g) = s.across(e) {
            match s.longest(g) {
                Some(l) if s.length(l) > s.length(e) => e = l,
                _ => break,
            }
        }
        work.extend(s.cut(e.0, e.1));
        work.push(f);
    }
    let mut order: Vec<usize> = (0..s.rings.len()).collect();
    order.sort_by_key(|&f| s.from[f]);
    let mut new = vec![0; order.len()];
    for (i, &f) in order.iter().enumerate() {
        new[f] = i;
    }
    // An untouched face keeps what its edges faced; a cut one faces the
    // face sharing each edge's corners.
    let first_piece: HashMap<usize, usize> =
        (order.iter().rev()).map(|&f| (s.from[f], new[f])).collect();
    let mut out = NavMesh {
        vertices: s.vertices.clone(),
        faces: vec![],
        edges: vec![],
        ..*mesh
    };
    for &f in &order {
        let ring = &s.rings[f];
        out.faces.push(Face {
            start_edge: out.edges.len(),
            edges: ring.len(),
        });
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let shared = (s.sides.get(&pair(a, b)))
                .filter(|g| g.len() == 2)
                .and_then(|g| g.iter().find(|&&g| g != f))
                .map(|&g| new[g]);
            let across = match s.touched[f] {
                true => shared,
                false => mesh.ring(s.from[f])[i]
                    .across
                    .map(|g| shared.unwrap_or(first_piece[&g])),
            };
            out.edges.push(Edge { a, b, across });
        }
    }
    let from = order.iter().map(|&f| s.from[f]).collect();
    (out, from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};

    fn longest(mesh: &NavMesh, f: usize) -> f32 {
        (mesh.ring(f).iter())
            .map(|e| dist(mesh.vertices[e.a], mesh.vertices[e.b]))
            .fold(0.0, f32::max)
    }

    fn area(mesh: &NavMesh) -> f32 {
        (0..mesh.faces.len())
            .map(|f| {
                let r: Vec<[f32; 3]> = mesh.ring(f).iter().map(|e| mesh.vertices[e.a]).collect();
                let twice: f32 = (0..r.len())
                    .map(|i| {
                        let (p, q) = (r[i], r[(i + 1) % r.len()]);
                        p[0] * q[2] - q[0] * p[2]
                    })
                    .sum();
                twice.abs() / 2.0
            })
            .sum()
    }

    /// Two 4 m squares side by side, the left one asked for: it is cut
    /// fine, the right one keeps its shape, and every shared edge faces
    /// both ways.
    #[test]
    fn a_wanted_face_is_cut_fine_and_stays_joined() {
        let before = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0), quad(4.0, 0.0, 8.0, 4.0, 0.0)]);
        let left = |c: &[[f32; 3]]| c.iter().all(|v| v[0] <= 4.0);
        let (after, from) = refined(&before, left, 0.5);
        assert!((area(&after) - 32.0).abs() < 1e-3);
        assert_eq!(after.faces.len(), from.len());
        let right: Vec<usize> = (0..from.len()).filter(|&f| from[f] == 1).collect();
        assert_eq!(
            right,
            [after.faces.len() - 1],
            "the right square is last, whole"
        );
        for f in (0..after.faces.len()).filter(|&f| from[f] == 0) {
            assert!(
                longest(&after, f) <= 0.5,
                "face {f}: {}",
                longest(&after, f)
            );
        }
        for f in 0..after.faces.len() {
            for e in after.ring(f) {
                if let Some(g) = e.across {
                    let back = after.ring(g).iter().any(|o| o.a == e.b && o.b == e.a);
                    assert!(back, "face {f} faces {g}, which doesn't face it back");
                }
            }
        }
        // The right square takes the middles its left edge was cut at, and
        // faces a piece of the left one across each part of that edge.
        let r = right[0];
        assert!(after.ring(r).len() > 4);
        let joined = after.ring(r).iter().filter(|e| e.across.is_some()).count();
        assert_eq!(joined, after.ring(r).len() - 3);
    }

    #[test]
    fn a_mesh_nothing_wants_is_the_same() {
        let before = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0), quad(4.0, 0.0, 8.0, 4.0, 0.0)]);
        let (after, from) = refined(&before, |_| false, 0.5);
        assert_eq!(from, [0, 1]);
        assert_eq!(after.edges, before.edges);
    }
}
