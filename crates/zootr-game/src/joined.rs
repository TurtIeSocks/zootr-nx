//! Tables made of others as the crate compiles.

/// `a` then `b`, `N` long in all.
pub const fn joined<T: Copy, const N: usize>(a: &[T], b: &[T]) -> [T; N] {
    assert!(a.len() + b.len() == N);
    let mut out = [a[0]; N];
    let mut i = 0;
    while i < N {
        out[i] = if i < a.len() { a[i] } else { b[i - a.len()] };
        i += 1;
    }
    out
}

/// Each of `a` in a row of its own.
pub const fn alone<T: Copy, const N: usize>(a: [T; N]) -> [[T; 1]; N] {
    let mut out = [[a[0]]; N];
    let mut i = 0;
    while i < N {
        out[i] = [a[i]];
        i += 1;
    }
    out
}
