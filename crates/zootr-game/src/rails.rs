//! The curve a map's rail draws. Reading the rails is `zootr-raw`'s.

use ounce_formats::vec3::dist;
pub use zootr_raw::rails::*;

/// How many pieces a leg is cut into to measure its curve.
const PIECES: usize = 64;

/// `rail` as the game draws it, a point every `step` m along it from its
/// first.
pub fn curve(rail: &Rail, step: f32) -> Vec<[f32; 3]> {
    let mut out: Vec<[f32; 3]> = rail.points.first().copied().into_iter().collect();
    let (mut walked, mut next) = (0.0, step);
    for [last, p] in pieces(rail) {
        let piece = dist(last, p);
        while piece > 0.0 && walked + piece >= next {
            let t = (next - walked) / piece;
            out.push(std::array::from_fn(|a| last[a] + (p[a] - last[a]) * t));
            next += step;
        }
        walked += piece;
    }
    out
}

/// `rail`'s curve as straight pieces end to end: each leg a cubic Bézier
/// through its ends' controls (a straight line where they have none), the
/// closing leg too if it loops.
pub fn pieces(rail: &Rail) -> impl Iterator<Item = [[f32; 3]; 2]> + '_ {
    let n = rail.points.len();
    let closing = usize::from(rail.closed && n > 1);
    let control = move |i: usize, side: usize| {
        (rail.controls.get(i).and_then(|c| c[side])).unwrap_or(rail.points[i])
    };
    (0..n.saturating_sub(1) + closing).flat_map(move |i| {
        let j = (i + 1) % n;
        let ends = [rail.points[i], control(i, 1), control(j, 0), rail.points[j]];
        let at = move |k: usize| bezier(&ends, k as f32 / PIECES as f32);
        (0..PIECES).map(move |k| [at(k), at(k + 1)])
    })
}

fn bezier([a, b, c, d]: &[[f32; 3]; 4], t: f32) -> [f32; 3] {
    let u = 1.0 - t;
    std::array::from_fn(|i| {
        u * u * u * a[i] + 3.0 * u * u * t * b[i] + 3.0 * u * t * t * c[i] + t * t * t * d[i]
    })
}

#[cfg(test)]
mod tests {
    use oot_api::Placement;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::map;

    fn spaced(curve: &[[f32; 3]], step: f32) -> bool {
        curve
            .windows(2)
            .all(|w| (dist(w[0], w[1]) - step).abs() < 0.01)
    }

    /// A rail with no controls runs straight from point to point, and back
    /// to its first when it loops.
    #[test]
    fn a_rail_without_controls_is_drawn_straight() {
        let rail = Rail {
            closed: true,
            points: vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 3.0]],
            controls: vec![],
        };
        let curve = curve(&rail, 0.5);
        assert_eq!(curve.len(), 25, "12 m of rail, a point every 0.5 m");
        assert!(spaced(&curve, 0.5));
        assert_eq!(curve[0], [0.0, 0.0, 0.0]);
        assert!(dist(curve[8], [4.0, 0.0, 0.0]) < 0.01);
        assert!(dist(curve[14], [4.0, 0.0, 3.0]) < 0.01);
        assert!(curve.iter().all(|p| p[1] == 0.0));
    }

    /// A leg between points with controls bows out along them, as the game
    /// draws it: a quarter turn from (0, 0, 0) to (4, 0, 4) through the
    /// corner (4, 0, 0) passes well off the straight line between them.
    #[test]
    fn a_rail_with_controls_is_drawn_along_its_curve() {
        let k = 4.0 * 0.5523;
        let rail = Rail {
            closed: false,
            points: vec![[0.0, 0.0, 0.0], [4.0, 0.0, 4.0]],
            controls: vec![
                [None, Some([k, 0.0, 0.0])],
                [Some([4.0, 0.0, 4.0 - k]), None],
            ],
        };
        let curve = curve(&rail, 0.5);
        assert!(spaced(&curve, 0.5));
        // A quarter circle of radius 4 m: 6.3 m long.
        assert_eq!(curve.len(), 13);
        let centre = [0.0, 0.0, 4.0];
        assert!(curve.iter().all(|p| (dist(*p, centre) - 4.0).abs() < 0.01));
    }

    /// The Shadow Temple's Huge Pit lift rides a rail from the corridor at
    /// 73.2 m down to the hall at 63.1 m.
    #[test]
    fn a_lift_names_the_rail_it_rides() {
        let Some(romfs) = dev_dump() else { return };
        let (rails, riders) = rails_in(&romfs, map::SHADOW_TEMPLE).unwrap();
        let lift = (riders
            .iter()
            .find(|r| r.hash == Placement::ShadowTempleHugePitLift))
        .unwrap();
        let ys: Vec<f32> = rails[&lift.rails[0]].points.iter().map(|p| p[1]).collect();
        assert!(
            matches!(ys[..], [a, b] if (a - 73.2).abs() < 0.1 && (b - 63.1).abs() < 0.1),
            "{ys:?}"
        );
    }

    /// The Colossus bean leaf's rail rises straight from the soil, then
    /// curves along each point's controls: its third point's lead in from
    /// the west and out to the north-east.
    #[test]
    fn a_rail_point_carries_its_bezier_controls() {
        let Some(romfs) = dev_dump() else { return };
        let (rails, _) = rails_in(&romfs, map::DESERT_COLOSSUS_ADULT).unwrap();
        let rail = &rails[&16282284974642341230];
        assert_eq!(rail.controls.len(), rail.points.len());
        assert_eq!(rail.controls[1], [None, None]);
        let [Some(lead_in), Some(lead_out)] = rail.controls[2] else {
            panic!("{:?}", rail.controls[2]);
        };
        assert!(dist(lead_in, [-150.69, 98.80, 17.61]) < 0.01, "{lead_in:?}");
        assert!(
            dist(lead_out, [-138.18, 104.21, 26.85]) < 0.01,
            "{lead_out:?}"
        );
    }
}
