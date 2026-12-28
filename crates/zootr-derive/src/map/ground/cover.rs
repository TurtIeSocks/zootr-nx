//! What of a zone lies under another floor, which a map seen from above
//! can't show (map in 3D spec, 4).

use ounce_formats::par_map;
use zootr_logic::shape::{Rings, area};
use zootr_seed::map::shown::State;

use super::outline::{Cells, SPECK, cells_in, traced, under};
use super::paint::{Place, SAME, middle};
use super::{Ground, Level};

impl Ground {
    /// Where another floor lies over the zone `rings` draw on `level` in
    /// `state`, a little past its edge too. A tree's top is none, and nor is
    /// one from `top` of the zone's height up: another picture shows it.
    pub fn covered(
        &self,
        rings: &Rings,
        level: &Level,
        top: impl Fn(f32) -> f32 + Sync,
        state: &(impl State + Sync),
    ) -> Rings {
        let inside = cells_in(rings);
        let places: Vec<Place> = inside.iter().copied().collect();
        let over = par_map(&places, |at| {
            let spot = middle(*at);
            let y = self.meant(spot, level, state).first()?.0;
            let ends = top(y);
            (self.stood(spot, state, |_, _| false).iter())
                .any(|(h, _, piece)| (y + SAME..ends).contains(h) && !piece.is_tree())
                .then_some(*at)
        });
        let over: Cells = over.into_iter().flatten().collect();
        let past = under(&over, |at| !inside.contains(at));
        let mut made = traced(&(&over | &past));
        made.retain(|r| area(r) >= SPECK);
        made
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Presence;

    use super::super::tests::{ground, slab};
    use super::*;
    use crate::nav::mesh::Wall;

    const ALWAYS: fn(Option<&Presence>) -> bool = |_| true;

    /// `slab` from 4 m to 6 m across.
    fn bridge(name: &str, y: f32) -> Wall {
        let mut wall = slab(name, y, None);
        for p in wall.triangles.iter_mut().flatten() {
            p[0] = 4.0 + p[0] / 5.0;
        }
        wall
    }

    #[test]
    fn a_zone_is_covered_where_a_floor_is_over_it() {
        let whole = vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]];
        let covered = |over: Wall, top: f32, y: f32| {
            let g = ground(vec![slab("FakeFloor", 100.0, None), over], vec![]);
            g.covered(&whole, &Level::Near(y), |_| top, &ALWAYS)
        };
        let made = covered(bridge("FakeBridge", 105.0), f32::MAX, 100.0);
        assert_eq!(made.len(), 1);
        let xs = || made[0].iter().map(|p| p[0]);
        let zs = || made[0].iter().map(|p| p[1]);
        assert_eq!(xs().fold(f32::MAX, f32::min), 4.0);
        assert_eq!(xs().fold(f32::MIN, f32::max), 6.0);
        assert!(zs().fold(f32::MAX, f32::min) < 0.0 && zs().fold(f32::MIN, f32::max) > 10.0);

        let none: Rings = vec![];
        let tree = bridge("Land_FakeField_Tree_A_01", 105.0);
        assert_eq!(covered(tree, f32::MAX, 100.0), none);
        assert_eq!(
            covered(bridge("FakeBridge", 105.0), 104.0, 100.0),
            none,
            "the next floor's picture has it"
        );
        assert_eq!(
            covered(slab("FakeBridge", 105.0, None), f32::MAX, 105.0),
            none
        );
    }
}
