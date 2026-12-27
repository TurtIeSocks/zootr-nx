//! How high each corner of an outline is as it's saved (map in 3D spec, 5):
//! one that was there keeps to its floor, and a new one goes on the highest.

use super::outline::OnMap;
use super::place::slide;
use crate::shape::{Heights, Rings, encloses, nearest};

/// About how high each corner of an outline is, none for one nobody knows.
pub type Known = Vec<Vec<Option<f32>>>;

/// `first`, with what it doesn't know of a corner taken from `second`.
/// Either may know none, and be empty.
pub(super) fn either(first: &Known, second: &Known) -> Known {
    if first.is_empty() || second.is_empty() {
        return [first, second][usize::from(first.is_empty())].clone();
    }
    (first.iter().zip(second))
        .map(|(a, b)| a.iter().zip(b).map(|(a, b)| a.or(*b)).collect())
        .collect()
}

/// Each of `to`'s corners' height in `had`, the heights of `from`'s: a
/// corner moved keeps its own, and a new one has none.
pub(super) fn carried(from: &Rings, had: &Heights, to: &Rings) -> Known {
    let own = |i: usize| had[i].iter().copied().map(Some).collect();
    if slide(from, to).is_some() {
        return (0..to.len()).map(own).collect();
    }
    let kept = |i: usize, ring: &[[f32; 2]]| ring.iter().filter(|c| from[i].contains(c)).count();
    (to.iter().enumerate())
        .map(|(n, ring)| {
            let most = (0..from.len()).max_by_key(|i| (kept(*i, ring), *i == n));
            match most {
                Some(i) if kept(i, ring) > 0 => along(&from[i], &had[i], ring),
                Some(_) if from.len() == to.len() && from[n].len() == ring.len() => own(n),
                _ => vec![None; ring.len()],
            }
        })
        .collect()
}

/// [`carried`] for one ring, which has some of `from`'s corners where they
/// were. Between two of those, as many corners as there were are the same
/// ones moved.
fn along(from: &[[f32; 2]], had: &[f32], to: &[[f32; 2]]) -> Vec<Option<f32>> {
    let same: Vec<(usize, usize)> = (to.iter().enumerate())
        .filter_map(|(i, c)| Some((i, from.iter().position(|f| f == c)?)))
        .collect();
    let mut out = vec![None; to.len()];
    let next = same.iter().cycle().skip(1);
    for (&(i, k), &(j, l)) in same.iter().zip(next) {
        out[i] = Some(had[k]);
        // How many corners lie between, on past the ring's end and round.
        let between = |a: usize, b: usize, len: usize| (b + len - a - 1) % len;
        let (new, old) = (between(i, j, to.len()), between(k, l, from.len()));
        if new == old {
            for step in 1..=new {
                out[(i + step) % to.len()] = Some(had[(k + step) % from.len()]);
            }
        }
    }
    out
}

/// The height of each corner of `rings` on `map`: on the floor nearest the
/// one it `had`, or for a new one on the highest of the floor labelled
/// `floor`. A new one's floor is read just [`inside`] the outline, and so
/// is one's with no floor near its height. One off every floor goes with the corner nearest it, or is at
/// `spot`, the zone's own spot's height.
pub(super) fn settled(
    map: &impl OnMap,
    rings: &Rings,
    had: &[Vec<Option<f32>>],
    floor: &str,
    spot: f32,
) -> Heights {
    let find = |ring: &[[f32; 2]], i: usize, had: Option<f32>| {
        let (p, within) = (ring[i], inside(rings, ring, i));
        let (at, near) = (map.floors(p), map.floors(within));
        let y = match had {
            Some(y) => y,
            None => {
                let labelled = |y: &&f32| map.label(**y).is_none_or(|l| l == floor);
                let shown = |floors: &[f32]| floors.iter().find(labelled).copied();
                (shown(&near).or_else(|| shown(&at)))
                    .or_else(|| near.first().or(at.first()).copied())?
            }
        };
        let own = nearest(&by_height(&at), y).filter(|f| (f.0 - y).abs() <= STEP);
        let all = || nearest(&by_height(&[at.as_slice(), &near].concat()), y);
        Some(own.or_else(all).map_or(y, |f| f.0))
    };
    let found: Vec<Vec<Option<f32>>> = (rings.iter().zip(had))
        .map(|(r, had)| (0..r.len()).map(|i| find(r, i, had[i])).collect())
        .collect();
    let known: Vec<([f32; 2], f32)> = (rings.iter().flatten())
        .zip(found.iter().flatten())
        .filter_map(|(p, y)| Some((*p, (*y)?)))
        .collect();
    let beside = |p: &[f32; 2]| {
        let far = |q: &[f32; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
        (known.iter())
            .min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)))
            .map_or(spot, |k| k.1)
    };
    let ring = |(r, found): (&Vec<[f32; 2]>, Vec<Option<f32>>)| {
        (r.iter().zip(found))
            .map(|(p, y)| super::outline::near(y.unwrap_or_else(|| beside(p))))
            .collect()
    };
    rings.iter().zip(found).map(ring).collect()
}

/// How far in from a corner the floor it's drawn round is looked for, in m:
/// one round a ledge often lies on the ground just past its rim.
const IN: f32 = 1.0;

/// How far the ground may rise or fall over that, in m, and be one floor.
const STEP: f32 = 1.5;

/// A spot in the outline just by corner `i` of `ring`, one of its `rings`:
/// the corner itself where it's too narrow there.
fn inside(rings: &Rings, ring: &[[f32; 2]], i: usize) -> [f32; 2] {
    let (p, n) = (ring[i], ring.len());
    let to = |q: [f32; 2]| {
        let [x, z] = [q[0] - p[0], q[1] - p[1]];
        let long = x.hypot(z).max(f32::EPSILON);
        [x / long, z / long]
    };
    let (a, b) = (to(ring[(i + n - 1) % n]), to(ring[(i + 1) % n]));
    // Halfway between its two edges, or square to them where they're one
    // straight line.
    let half = [a[0] + b[0], a[1] + b[1]];
    let long = half[0].hypot(half[1]);
    let way = if long > 0.1 {
        half.map(|n| n / long)
    } else {
        [-b[1], b[0]]
    };
    [IN, -IN, IN / 2.0, -IN / 2.0]
        .map(|far| [p[0] + way[0] * far, p[1] + way[1] * far])
        .into_iter()
        .find(|q| encloses(rings, *q))
        .unwrap_or(p)
}

/// `floors` as [`nearest`] takes them.
pub(super) fn by_height(floors: &[f32]) -> Vec<(f32, ())> {
    floors.iter().map(|y| (*y, ())).collect()
}

#[cfg(test)]
mod tests {
    use super::super::outline::tests::Fake;
    use super::*;

    const RING: [[f32; 2]; 4] = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];

    fn had() -> Heights {
        vec![vec![1.0, 2.0, 3.0, 4.0]]
    }

    fn after(change: impl FnOnce(&mut Vec<[f32; 2]>)) -> Vec<Option<f32>> {
        let mut ring = RING.to_vec();
        change(&mut ring);
        carried(&vec![RING.to_vec()], &had(), &vec![ring]).remove(0)
    }

    #[test]
    fn a_corner_keeps_its_height_as_others_come_and_go() {
        let all = [Some(1.0), Some(2.0), Some(3.0), Some(4.0)];
        assert_eq!(after(|_| {}), all);
        assert_eq!(after(|r| r[2] = [9.0, 9.0]), all);
        // The last one, on past the ring's end.
        assert_eq!(after(|r| r[3] = [-1.0, 9.0]), all);
        // Moved whole, one place of it onto another's.
        assert_eq!(after(|r| r.iter_mut().for_each(|c| c[0] += 4.0)), all);
        assert_eq!(
            after(|r| r.insert(1, [2.0, -1.0])),
            [all[0], None, all[1], all[2], all[3]]
        );
        assert_eq!(after(|r| r.truncate(3)), [all[0], all[1], all[2]]);
        // Each on its own, as one ring's all are new.
        let new = carried(&vec![], &vec![], &vec![RING.to_vec()]);
        assert_eq!(new, [[None; 4]]);
    }

    #[test]
    fn a_corner_goes_on_its_floor_and_a_new_one_on_the_highest_shown() {
        let map = Fake::bridge();
        let ring = vec![RING.to_vec()];
        let on = |had: Option<f32>, floor: &str| settled(&map, &ring, &[vec![had; 4]], floor, 7.0);
        assert_eq!(on(Some(101.0), "1F"), [[100.0; 4]]);
        assert_eq!(on(Some(109.0), "1F"), [[110.0; 4]]);
        assert_eq!(on(None, "2F"), [[110.0; 4]]);
        assert_eq!(on(None, "1F"), [[100.0; 4]]);
        // Drawn just past the rim, on the ground under it or on none.
        let past = vec![vec![
            [-20.5, -20.5],
            [20.5, -20.5],
            [20.5, 20.5],
            [-20.5, 20.5],
        ]];
        for had in [None, Some(109.0)] {
            let made = settled(&map, &past, &[vec![had; 4]], "2F", 7.0);
            assert_eq!(made, [[110.0; 4]]);
        }
        // Off the floor: the corner beside it, its own, or the spot's.
        let off = vec![vec![[0.0, 0.0], [90.0, 80.0], [90.0, 90.0]]];
        let made = settled(&map, &off, &[vec![None, None, Some(50.0)]], "2F", 7.0);
        assert_eq!(made, [[110.0, 50.0, 50.0]]);
        let none = vec![vec![[90.0, 0.0], [95.0, 0.0], [90.0, 90.0]]];
        assert_eq!(
            settled(&map, &none, &[vec![None; 3]], "2F", 7.0),
            [[7.0; 3]]
        );
    }
}
