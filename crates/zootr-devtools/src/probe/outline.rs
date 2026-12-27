//! The outline `zootr probe parts --rings` and `zootr probe zones --rings`
//! print, for `zootr logic zone` to draw: one ring round each stretch of
//! the floor picked.

use anyhow::{Context, Result};

use zootr_logic::shape::Rings;
use zootr_seed::map::join::joined;

/// A stretch of floor: a logic part's or a floor zone's.
pub(super) struct Piece<'a> {
    pub rings: &'a Rings,
    /// Its most central point.
    pub label: [f32; 3],
    /// Its floor, in m².
    pub area: f32,
    /// The map floor it's on, by its label. None on a map with one.
    pub floor: Option<&'a str>,
}

/// The rings of the pieces of `of` on `floor`.
fn rings_on<'a>(of: &[Piece<'a>], floor: Option<&str>) -> Vec<&'a Rings> {
    (of.iter().filter(|p| p.floor == floor))
        .map(|p| p.rings)
        .collect()
}

/// One outline round `picked`, as JSON: its rings, the label point of the
/// biggest piece and that piece's floor. The `rest` on that floor keep
/// their own ground where a gap closes.
pub(super) fn drawn<'a>(picked: &[Piece<'a>], rest: &[Piece<'a>]) -> Result<serde_json::Value> {
    let biggest = (picked.iter())
        .max_by(|a, b| a.area.total_cmp(&b.area))
        .context("no floor picked")?;
    let on_floor = |of: &[Piece<'a>]| rings_on(of, biggest.floor);
    let round =
        joined(&on_floor(picked), &on_floor(rest)).context("too little floor to outline")?;
    // A map with one floor names it as the dev map does.
    let floor = biggest.floor.unwrap_or("1F");
    Ok(serde_json::json!({ "at": biggest.label, "floor": floor, "rings": round }))
}

#[cfg(test)]
mod tests {
    use zootr_logic::shape::encloses;

    use super::*;

    /// The box from `a` to `b`.
    fn rect(a: [f32; 2], b: [f32; 2]) -> Rings {
        vec![vec![a, [b[0], a[1]], b, [a[0], b[1]]]]
    }

    fn piece<'a>(rings: &'a Rings, area: f32, floor: Option<&'a str>) -> Piece<'a> {
        let [x, z] = rings[0][0];
        Piece {
            rings,
            label: [x + 1.0, 7.0, z + 1.0],
            area,
            floor,
        }
    }

    /// Two pieces side by side are one outline, which leaves a third's
    /// ground out, and its spot is the bigger piece's.
    #[test]
    fn the_pieces_picked_are_outlined_as_one() {
        let (big, small) = (
            rect([0.0, 0.0], [10.0, 10.0]),
            rect([10.0, 0.0], [14.0, 10.0]),
        );
        let far = rect([30.0, 0.0], [40.0, 10.0]);
        let picked = [piece(&small, 40.0, None), piece(&big, 100.0, None)];
        let out = drawn(&picked, &[piece(&far, 100.0, None)]).unwrap();
        let rings: Rings = serde_json::from_value(out["rings"].clone()).unwrap();
        assert!(encloses(&rings, [5.0, 5.0]) && encloses(&rings, [12.0, 5.0]));
        assert!(!encloses(&rings, [35.0, 5.0]));
        assert_eq!(out["at"], serde_json::json!([1.0, 7.0, 1.0]));
        assert_eq!(out["floor"], "1F");
    }

    /// A piece on another floor than the biggest one's is left out.
    #[test]
    fn only_the_biggest_pieces_floor_is_outlined() {
        let (up, down) = (
            rect([0.0, 0.0], [10.0, 10.0]),
            rect([20.0, 0.0], [24.0, 4.0]),
        );
        let picked = [
            piece(&up, 100.0, Some("2F")),
            piece(&down, 16.0, Some("B1")),
        ];
        let out = drawn(&picked, &[]).unwrap();
        let rings: Rings = serde_json::from_value(out["rings"].clone()).unwrap();
        assert!(encloses(&rings, [5.0, 5.0]) && !encloses(&rings, [22.0, 2.0]));
        assert_eq!(out["floor"], "2F");
    }

    #[test]
    fn no_floor_picked_is_refused() {
        assert!(drawn(&[], &[]).is_err());
    }
}
