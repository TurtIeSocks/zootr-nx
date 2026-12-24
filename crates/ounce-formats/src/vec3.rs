//! Sums on points and directions in the world, `[x, y, z]`.

#[inline]
pub fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

#[inline]
pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

#[inline]
pub fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    a.map(|x| x * s)
}

#[inline]
pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn length(v: [f32; 3]) -> f32 {
    v[0].hypot(v[1]).hypot(v[2])
}

/// How far apart `a` and `b` are, height included.
pub fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    flat(a, b).hypot(a[1] - b[1])
}

/// How far apart `a` and `b` are seen from above, ignoring height.
pub fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// The area of the triangle `a`, `b`, `c` seen from above.
pub fn flat_area(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() / 2.0
}

/// `a` scaled to length 1: not a number for a zero vector, so callers
/// that can meet one check first.
pub fn normalized(a: [f32; 3]) -> [f32; 3] {
    scale(a, 1.0 / dot(a, a).sqrt())
}

/// The lowest and the highest of `points` on each of their axes, however
/// many. With no points the lowest is over the highest.
pub fn bounds<const N: usize>(points: impl IntoIterator<Item = [f32; N]>) -> ([f32; N], [f32; N]) {
    let none = ([f32::MAX; N], [f32::MIN; N]);
    points.into_iter().fold(none, |(lo, hi), p| {
        (
            std::array::from_fn(|i| lo[i].min(p[i])),
            std::array::from_fn(|i| hi[i].max(p[i])),
        )
    })
}

/// The 8 corners of the box from `lo` to `hi`, x turning over first.
pub fn corners(lo: [f32; 3], hi: [f32; 3]) -> [[f32; 3]; 8] {
    std::array::from_fn(|c| std::array::from_fn(|i| if c >> i & 1 == 0 { lo[i] } else { hi[i] }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: [f32; 3] = [1.0, 0.0, 0.0];
    const Y: [f32; 3] = [0.0, 1.0, 0.0];
    const Z: [f32; 3] = [0.0, 0.0, 1.0];

    #[test]
    fn sums_work_per_axis() {
        assert_eq!(add([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), [5.0, 7.0, 9.0]);
        assert_eq!(sub([4.0, 5.0, 6.0], [1.0, 2.0, 3.0]), [3.0; 3]);
        assert_eq!(scale([1.0, -2.0, 3.0], 2.0), [2.0, -4.0, 6.0]);
        assert_eq!(dot([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), 32.0);
    }

    #[test]
    fn a_distance_counts_height_and_a_flat_one_does_not() {
        let (a, b) = ([1.0, 2.0, 3.0], [4.0, 14.0, 7.0]);
        assert_eq!([dist(a, b), dist(b, a)], [13.0; 2]);
        assert_eq!([flat(a, b), flat(b, a)], [5.0; 2]);
        let corners = [[0.0, 1.0, 0.0], [4.0, 9.0, 0.0], [0.0, -2.0, 3.0]];
        let [a, b, c] = corners;
        assert_eq!([flat_area(a, b, c), flat_area(a, c, b)], [6.0; 2]);
    }

    #[test]
    fn bounds_hold_every_point_and_corners_span_them() {
        let (lo, hi) = bounds([[1.0, -2.0, 3.0], [-1.0, 5.0, 3.0], [0.0; 3]]);
        assert_eq!((lo, hi), ([-1.0, -2.0, 0.0], [1.0, 5.0, 3.0]));
        let all = corners(lo, hi);
        assert_eq!((all[0], all[1], all[7]), (lo, [1.0, -2.0, 0.0], hi));
        assert_eq!(bounds(all), (lo, hi));
        let (lo, hi) = bounds::<3>([]);
        assert!(lo[0] > hi[0]);
        let flat = bounds([[1.0, -2.0], [-1.0, 5.0]]);
        assert_eq!(flat, ([-1.0, -2.0], [1.0, 5.0]));
    }

    #[test]
    fn cross_follows_the_right_hand() {
        assert_eq!(cross(X, Y), Z);
        assert_eq!(cross(Y, Z), X);
        assert_eq!(cross(Z, X), Y);
        assert_eq!(cross(Y, X), [0.0, 0.0, -1.0]);
    }

    #[test]
    fn length_and_normalized_agree() {
        assert_eq!(length([3.0, 4.0, 12.0]), 13.0);
        let n = normalized([3.0, 4.0, 12.0]);
        assert!((length(n) - 1.0).abs() < 1e-6);
        assert!((n[0] - 3.0 / 13.0).abs() < 1e-6);
    }
}
