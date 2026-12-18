//! A note's glass body. Each glyph is a distance field, its heads, stems
//! and flag or beam melted into one, and its body a rounded pebble of
//! glass over the field's inside: flat in the middle, curving down to a
//! thin rim where the field is zero. Marching squares cut the inside into
//! cells, each a convex polygon, so the front and back are fans over them
//! and meet at the rim: one closed shell, with no outline to trace.
//!
//! The space is the medallion's: the face toward +z, centred on the
//! origin, so the poses that stand a medallion up stand a note up alike.
//! A glyph is drawn in the medallion's square, then grown by [`SCALE`].

use std::collections::HashMap;

use ounce_formats::vec3::{cross, dot, normalized, scale, sub};
use ounce_formats::{Lod, Vertex, pack};

/// A note's shape: the six child songs are a single eighth note, the six
/// warp songs a beamed pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Single,
    Beamed,
}

pub const GLYPHS: [Glyph; 2] = [Glyph::Single, Glyph::Beamed];

/// Half the glass's thickness where it's flat, and how far in from the
/// rim it rounds to that.
const DEPTH: f32 = 0.046;
const ROUND: f32 = 0.038;
/// The grid's step at each level of detail, finest first: three, as the
/// heart piece's glass has.
const STEPS: [f32; 3] = [0.006, 0.010, 0.016];
/// How far the grid reaches from the origin each way: past any glyph.
const REACH: f32 = 0.21;
/// How far the parts melt into one another where they meet.
const MELT: f32 = 0.018;
/// The half width of the space the glass's maps span, and the part of
/// them the heart piece's glass maps onto (`probe model`).
pub const SPAN: f32 = 0.18;
const UV_LO: [f32; 2] = [0.02, 0.03];
const UV_HI: [f32; 2] = [0.48, 0.46];
/// How much larger than the medallion's square a note stands: the
/// medallion's 0.36 made a note small beside other items, and the
/// maintainer's playtests settled on twice it.
pub const SCALE: f32 = 2.0;
/// How far a grown note stands above its model's origin, in m: centred
/// on it, the get window held it low on Link (the maintainer's playtest).
/// The heights table reads the lifted hull, so a note in the world still
/// rests where it did.
pub const LIFT: f32 = 0.06;

/// A note head: an ellipse, its radii and its tilt up toward its stem.
const HEAD: [f32; 2] = [0.078, 0.058];
const SMALL_HEAD: [f32; 2] = [0.068, 0.050];
const TILT: f32 = 25.0 * std::f32::consts::PI / 180.0;
/// Where each glyph's heads sit.
const SINGLE_HEAD: [f32; 2] = [-0.045, -0.105];
const BEAMED_HEADS: [[f32; 2]; 2] = [[-0.100, -0.115], [0.075, -0.085]];
/// How much of a head's shorter radius half the icon etched on it spans.
const ICON: f32 = 0.95;
const STEM: f32 = 0.037;
/// Half the beam's width.
const BEAM: f32 = 0.029;

impl Glyph {
    /// The signed distance from `p` to the glyph's edge, less than zero
    /// inside.
    fn field(self, p: [f32; 2]) -> f32 {
        match self {
            Glyph::Single => {
                let head = SINGLE_HEAD;
                let right = head[0] + reach(HEAD);
                let top = 0.165;
                let flag = bezier(
                    [
                        [right - STEM / 2.0, top],
                        [right + 0.004, 0.100],
                        [right + 0.080, 0.085],
                        [right + 0.060, -0.005],
                    ],
                    [0.024, 0.010],
                );
                [
                    ellipse(p, head, HEAD),
                    rect(p, [right - STEM, head[1]], [right, top]),
                    stroke(p, &flag),
                ]
                .into_iter()
                .reduce(melt)
                .unwrap_or(f32::MAX)
            }
            Glyph::Beamed => {
                let heads = BEAMED_HEADS;
                let tops = [0.125, 0.155];
                let rights = heads.map(|h| h[0] + reach(SMALL_HEAD));
                let beam = band(
                    p,
                    [rights[0] - STEM, tops[0] - BEAM],
                    [rights[1], tops[1] - BEAM],
                    BEAM,
                );
                let parts = (0..2).flat_map(|k| {
                    [
                        ellipse(p, heads[k], SMALL_HEAD),
                        // Stopped inside the beam, whose top slopes past
                        // a square stem's corner.
                        rect(
                            p,
                            [rights[k] - STEM, heads[k][1]],
                            [rights[k], tops[k] - BEAM],
                        ),
                    ]
                });
                parts.chain([beam]).reduce(melt).unwrap_or(f32::MAX)
            }
        }
    }

    /// The glass at each level of detail, finest first, centred on the
    /// origin as the finest level's bounds put it.
    pub fn lods(self) -> Vec<Lod> {
        let mut levels: Vec<Lod> = STEPS.iter().map(|&s| shell(|p| self.field(p), s)).collect();
        let mid = mid(&levels[0]);
        for v in levels.iter_mut().flat_map(|l| l.vertices.iter_mut()) {
            v.position[0] -= mid[0];
            v.position[1] -= mid[1];
            v.uv = uv(v.position);
            v.position = scale(v.position, SCALE);
            v.position[1] += LIFT;
        }
        levels
    }

    /// Where the songbook icon is etched on the glass's maps: one square
    /// on each head.
    pub fn etches(self) -> Vec<Etch> {
        let mid = mid(&shell(|p| self.field(p), STEPS[0]));
        let heads = match self {
            Glyph::Single => vec![(SINGLE_HEAD, HEAD)],
            Glyph::Beamed => BEAMED_HEADS.map(|h| (h, SMALL_HEAD)).to_vec(),
        };
        let units = [0, 1].map(|k| (UV_HI[k] - UV_LO[k]) / (2.0 * SPAN));
        heads
            .into_iter()
            .map(|(head, radii)| Etch {
                centre: uv([head[0] - mid[0], head[1] - mid[1], 0.0]),
                half: units.map(|u| ICON * radii[1] * u),
            })
            .collect()
    }
}

/// A square on the glass's maps where an icon is etched: its centre and
/// half its width and height, in texture units.
#[derive(Clone, Copy, Debug)]
pub struct Etch {
    pub centre: [f32; 2],
    pub half: [f32; 2],
}

/// The middle of the finest level's outline, which every level is
/// centred on.
fn mid(lod: &Lod) -> [f32; 2] {
    let (lo, hi) = bounds(lod);
    [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
}

/// How far a tilted head reaches right of its centre.
fn reach(r: [f32; 2]) -> f32 {
    (r[0] * TILT.cos()).hypot(r[1] * TILT.sin())
}

/// The smooth minimum of two distances: their union, melted at the seam.
fn melt(a: f32, b: f32) -> f32 {
    let h = (MELT - (a - b).abs()).max(0.0) / MELT;
    a.min(b) - h * h * MELT / 4.0
}

/// The distance to an ellipse of radii `r` about `c`, tilted [`TILT`]: a
/// close bound near its edge, which is all the glass reads.
fn ellipse(p: [f32; 2], c: [f32; 2], r: [f32; 2]) -> f32 {
    let (s, k) = TILT.sin_cos();
    let d = [p[0] - c[0], p[1] - c[1]];
    let q = [k * d[0] + s * d[1], -s * d[0] + k * d[1]];
    let k0 = (q[0] / r[0]).hypot(q[1] / r[1]);
    let k1 = (q[0] / (r[0] * r[0])).hypot(q[1] / (r[1] * r[1]));
    if k1 == 0.0 {
        return -r[0].min(r[1]);
    }
    k0 * (k0 - 1.0) / k1
}

/// The distance to the box from `lo` to `hi`.
fn rect(p: [f32; 2], lo: [f32; 2], hi: [f32; 2]) -> f32 {
    let d = [
        (lo[0] - p[0]).max(p[0] - hi[0]),
        (lo[1] - p[1]).max(p[1] - hi[1]),
    ];
    d[0].max(0.0).hypot(d[1].max(0.0)) + d[0].max(d[1]).min(0.0)
}

/// The distance to the band of half width `half` along `a` to `b`, cut
/// square at both ends.
fn band(p: [f32; 2], a: [f32; 2], b: [f32; 2], half: f32) -> f32 {
    let along = [b[0] - a[0], b[1] - a[1]];
    let length = along[0].hypot(along[1]);
    let u = [along[0] / length, along[1] / length];
    let d = [p[0] - a[0], p[1] - a[1]];
    let local = [d[0] * u[0] + d[1] * u[1], -d[0] * u[1] + d[1] * u[0]];
    rect(local, [0.0, -half], [length, half])
}

/// A tapering stroke: each point along it with its radius.
type Stroke = Vec<([f32; 2], f32)>;

/// The cubic curve through `points`, in segments, its radius running from
/// `radii`'s first to its second.
fn bezier(points: [[f32; 2]; 4], radii: [f32; 2]) -> Stroke {
    const SEGMENTS: usize = 16;
    (0..=SEGMENTS)
        .map(|i| {
            let t = i as f32 / SEGMENTS as f32;
            let w = [
                (1.0 - t).powi(3),
                3.0 * (1.0 - t).powi(2) * t,
                3.0 * (1.0 - t) * t * t,
                t.powi(3),
            ];
            let at = |a: usize| (0..4).map(|k| w[k] * points[k][a]).sum::<f32>();
            ([at(0), at(1)], radii[0] + (radii[1] - radii[0]) * t)
        })
        .collect()
}

/// The distance to a stroke: to the nearest of its tapered capsules.
fn stroke(p: [f32; 2], stroke: &Stroke) -> f32 {
    (stroke.windows(2))
        .map(|w| {
            let ((a, ra), (b, rb)) = (w[0], w[1]);
            let ba = [b[0] - a[0], b[1] - a[1]];
            let pa = [p[0] - a[0], p[1] - a[1]];
            let t =
                ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1])).clamp(0.0, 1.0);
            (pa[0] - ba[0] * t).hypot(pa[1] - ba[1] * t) - (ra + (rb - ra) * t)
        })
        .fold(f32::MAX, f32::min)
}

/// Where a point lies on the glass's maps, seen from the front.
fn uv(p: [f32; 3]) -> [f32; 2] {
    [
        UV_LO[0] + (p[0] + SPAN) / (2.0 * SPAN) * (UV_HI[0] - UV_LO[0]),
        UV_LO[1] + (SPAN - p[1]) / (2.0 * SPAN) * (UV_HI[1] - UV_LO[1]),
    ]
}

/// The way out of `field` at `p`, flat.
fn gradient(field: &impl Fn([f32; 2]) -> f32, p: [f32; 2]) -> [f32; 2] {
    const EPS: f32 = 1e-4;
    let dx = field([p[0] + EPS, p[1]]) - field([p[0] - EPS, p[1]]);
    let dy = field([p[0], p[1] + EPS]) - field([p[0], p[1] - EPS]);
    let length = dx.hypot(dy);
    if length == 0.0 {
        return [0.0, 0.0];
    }
    [dx / length, dy / length]
}

/// A vertex at `position` facing `normal`, its tangent along x as far as
/// the normal allows, `side` its handedness. Its UV is set once the glyph
/// is centred.
fn vertex(position: [f32; 3], normal: [f32; 3], side: f32) -> Vertex {
    let normal = normalized(normal);
    let flat = |axis: [f32; 3]| sub(axis, scale(normal, dot(axis, normal)));
    let mut tangent = flat([1.0, 0.0, 0.0]);
    if dot(tangent, tangent) < 1e-6 {
        tangent = cross([0.0, 0.0, 1.0], normal);
    }
    let tangent = normalized(tangent);
    Vertex {
        position,
        uv: [0.0; 2],
        normal: pack([normal[0], normal[1], normal[2], 1.0]),
        tangent: pack([tangent[0], tangent[1], tangent[2], side]),
    }
}

/// A point of a cell's polygon: a grid corner inside the glyph, or where
/// the rim crosses a grid edge (`true` for one running along x).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Point {
    Corner(usize, usize),
    Edge(usize, usize, bool),
}

/// The glass over `field`'s inside, on a grid of step `step`.
fn shell(field: impl Fn([f32; 2]) -> f32, step: f32) -> Lod {
    let n = (2.0 * REACH / step).ceil() as usize + 1;
    let at = |i: usize, j: usize| [-REACH + i as f32 * step, -REACH + j as f32 * step];
    let values: Vec<f32> = (0..n * n).map(|k| field(at(k % n, k / n))).collect();
    let value = |i: usize, j: usize| values[j * n + i];
    let inside = |i: usize, j: usize| value(i, j) < 0.0;
    let mut lod = Lod::default();
    // Each point's front and back vertex: one on the rim, where they meet.
    let mut made: HashMap<Point, (u16, u16)> = HashMap::new();
    let mut ids = |point: Point, lod: &mut Lod| -> (u16, u16) {
        *made.entry(point).or_insert_with(|| {
            let mut push = |v: Vertex| {
                lod.vertices.push(v);
                (lod.vertices.len() - 1) as u16
            };
            match point {
                Point::Corner(i, j) => {
                    let p = at(i, j);
                    let t = (-value(i, j) / ROUND).min(1.0);
                    let rise = (1.0 - (1.0 - t).powi(2)).sqrt();
                    let g = gradient(&field, p);
                    let lean = DEPTH * (1.0 - t);
                    let up = ROUND * rise;
                    let front = push(vertex(
                        [p[0], p[1], DEPTH * rise],
                        [lean * g[0], lean * g[1], up],
                        1.0,
                    ));
                    let back = push(vertex(
                        [p[0], p[1], -DEPTH * rise],
                        [lean * g[0], lean * g[1], -up],
                        -1.0,
                    ));
                    (front, back)
                }
                Point::Edge(i, j, along_x) => {
                    let (k, l) = if along_x { (i + 1, j) } else { (i, j + 1) };
                    let (a, b) = (value(i, j), value(k, l));
                    let t = a / (a - b);
                    let (pa, pb) = (at(i, j), at(k, l));
                    let p = [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t];
                    let g = gradient(&field, p);
                    let rim = push(vertex([p[0], p[1], 0.0], [g[0], g[1], 0.0], 1.0));
                    (rim, rim)
                }
            }
        })
    };
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            // Counterclockwise from the front, each with the edge after it.
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let edges = [
                Point::Edge(i, j, true),
                Point::Edge(i + 1, j, false),
                Point::Edge(i, j + 1, true),
                Point::Edge(i, j, false),
            ];
            let mut polygon = Vec::with_capacity(6);
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                if inside(a.0, a.1) {
                    polygon.push(Point::Corner(a.0, a.1));
                }
                if inside(a.0, a.1) != inside(b.0, b.1) {
                    polygon.push(edges[k]);
                }
            }
            if polygon.len() < 3 {
                continue;
            }
            // Every point is on the square's edge, in order round it: a
            // convex polygon, so a fan covers it.
            let made: Vec<(u16, u16)> = polygon.iter().map(|p| ids(*p, &mut lod)).collect();
            for k in 1..made.len() - 1 {
                let (a, b, c) = (made[0], made[k], made[k + 1]);
                lod.indices.extend([a.0, b.0, c.0]);
                lod.indices.extend([a.1, c.1, b.1]);
            }
        }
    }
    lod
}

fn bounds(lod: &Lod) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for v in &lod.vertices {
        for k in 0..3 {
            lo[k] = lo[k].min(v.position[k]);
            hi[k] = hi[k].max(v.position[k]);
        }
    }
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::unpack;
    use std::collections::BTreeMap;

    /// Each edge of `lod`'s triangles, either way round, and how many use it.
    fn edges(lod: &Lod) -> BTreeMap<(u16, u16), usize> {
        let mut out = BTreeMap::new();
        for t in lod.indices.chunks(3) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *out.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        out
    }

    #[test]
    fn each_level_is_one_closed_shell() {
        for glyph in GLYPHS {
            for (level, lod) in glyph.lods().iter().enumerate() {
                assert!(!lod.indices.is_empty(), "{glyph:?} {level}");
                let open: Vec<_> = edges(lod).into_iter().filter(|(_, n)| *n != 2).collect();
                assert!(open.is_empty(), "{glyph:?} {level}: {open:?}");
            }
        }
    }

    #[test]
    fn every_glyph_fits_its_grown_square_above_the_lift() {
        let (span, depth) = (SPAN * SCALE, DEPTH * SCALE * (1.0 + 1e-6));
        for glyph in GLYPHS {
            for lod in glyph.lods() {
                let (lo, hi) = bounds(&lod);
                for (k, lift) in [(0, 0.0), (1, LIFT)] {
                    let (lo, hi) = (lo[k] - lift, hi[k] - lift);
                    assert!(lo > -span && hi < span, "{glyph:?}: {lo} {hi}");
                }
                assert!(
                    lo[2] >= -depth && hi[2] <= depth,
                    "{glyph:?}: {lo:?} {hi:?}"
                );
            }
        }
    }

    /// The grid reaches past every glyph, so no shell is cut off at its
    /// border.
    #[test]
    fn the_grid_reaches_past_every_glyph() {
        for glyph in GLYPHS {
            for k in 0..=100 {
                let t = -REACH + 2.0 * REACH * k as f32 / 100.0;
                for p in [[t, -REACH], [t, REACH], [-REACH, t], [REACH, t]] {
                    assert!(glyph.field(p) > 0.0, "{glyph:?} at {p:?}");
                }
            }
        }
    }

    #[test]
    fn each_glyph_is_one_piece() {
        for glyph in GLYPHS {
            let lod = &glyph.lods()[0];
            let mut parent: Vec<usize> = (0..lod.vertices.len()).collect();
            fn root(parent: &mut [usize], k: usize) -> usize {
                let mut k = k;
                while parent[k] != k {
                    parent[k] = parent[parent[k]];
                    k = parent[k];
                }
                k
            }
            for t in lod.indices.chunks(3) {
                for k in 1..3 {
                    let (a, b) = (
                        root(&mut parent, t[0] as usize),
                        root(&mut parent, t[k] as usize),
                    );
                    parent[a] = b;
                }
            }
            let roots: std::collections::BTreeSet<usize> =
                (0..parent.len()).map(|k| root(&mut parent, k)).collect();
            assert_eq!(roots.len(), 1, "{glyph:?}");
        }
    }

    /// The two glyphs differ at a glance: the beamed pair is the wider.
    #[test]
    fn the_beamed_pair_is_wider_than_the_single_note() {
        let width = |g: Glyph| {
            let (lo, hi) = bounds(&g.lods()[0]);
            hi[0] - lo[0]
        };
        assert!(width(Glyph::Beamed) > width(Glyph::Single) * 1.2);
    }

    /// Each front triangle faces +z and each back one -z, wound as their
    /// normals say, so the glass shows from both sides.
    #[test]
    fn triangles_wind_the_way_their_normals_face() {
        for glyph in GLYPHS {
            let lod = &glyph.lods()[0];
            for t in lod.indices.chunks(3) {
                let p: [[f32; 3]; 3] =
                    std::array::from_fn(|k| lod.vertices[t[k] as usize].position);
                let face = cross(sub(p[1], p[0]), sub(p[2], p[0]));
                let normal: [f32; 3] = t
                    .iter()
                    .map(|k| unpack(lod.vertices[*k as usize].normal))
                    .fold([0.0; 3], |s, n| [s[0] + n[0], s[1] + n[1], s[2] + n[2]]);
                if dot(face, face) > 1e-12 {
                    assert!(dot(face, normal) > 0.0, "{glyph:?}: {p:?}");
                }
            }
        }
    }

    /// Each icon sits on its head, within the glass's maps.
    #[test]
    fn each_etch_sits_on_a_head_within_the_maps() {
        for glyph in GLYPHS {
            let etches = glyph.etches();
            assert_eq!(etches.len(), if glyph == Glyph::Beamed { 2 } else { 1 });
            for e in etches {
                for k in 0..2 {
                    let (lo, hi) = (e.centre[k] - e.half[k], e.centre[k] + e.half[k]);
                    assert!(UV_LO[k] <= lo && hi <= UV_HI[k], "{glyph:?}: {e:?}");
                }
            }
        }
    }

    #[test]
    fn uvs_stay_on_the_glass_maps() {
        for glyph in GLYPHS {
            for v in glyph.lods().iter().flat_map(|l| l.vertices.iter()) {
                for k in 0..2 {
                    assert!((UV_LO[k]..=UV_HI[k]).contains(&v.uv[k]), "{:?}", v.uv);
                }
            }
        }
    }
}
