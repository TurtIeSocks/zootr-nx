//! Zones made one (auto paint spec, 3): their ground together, with the
//! slivers between them. Two that don't touch stay two shapes.

use i_overlay::core::overlay_rule::OverlayRule;
use zootr_logic::shape::Rings;
use zootr_seed::map::shown::State;

use super::outline::{Known, Painted, SPECK, cells_in, laid, overlay, place_of};
use super::paint::{CELL, Place, SAME};
use super::{Ground, Grower, Holes, Outline, Zone};

/// No hole is filled.
const NONE: Holes = Holes {
    under: 0.0,
    things: &[],
    float: 0.0,
};

/// Whether zone `a` has ground of its own over that of `b`.
fn over(a: &Painted, b: &Painted) -> bool {
    let above = |(at, y): &(&Place, &f32)| b.get(*at).is_some_and(|low| *y - low > SAME);
    a.iter().filter(above).count() as f32 * CELL * CELL >= SPECK
}

impl Ground {
    /// Two of `zones` by their places among them, of which the first lies
    /// over the other.
    pub fn stacked(&self, zones: &[Zone], state: &(impl State + Sync)) -> Option<[usize; 2]> {
        let painted: Vec<Painted> = zones.iter().map(|z| self.heights(z, state)).collect();
        (0..zones.len())
            .flat_map(|a| (0..zones.len()).map(move |b| [a, b]))
            .find(|[a, b]| over(&painted[*a], &painted[*b]))
    }

    /// The outline of `zones` as one, with the free ground up to `wide` m
    /// across between them, and none of `others`' on their floor.
    pub fn joined(
        &self,
        zones: Vec<Zone>,
        others: &[Zone],
        wide: f32,
        state: &(impl State + Sync),
    ) -> Option<Outline> {
        let mut painted = Painted::new();
        for zone in &zones {
            painted.extend(self.heights(zone, state));
        }
        let grows = |zone| Grower { zone, grows: true };
        let zones: Vec<Grower> = zones.into_iter().map(grows).collect();
        let mut gap = super::gaps::Gap::default();
        for one in self.gaps(&zones, wide, &NONE, state) {
            gap.squares.extend(one.squares);
            gap.touching.extend(one.touching);
        }
        let theirs: Vec<Painted> = others.iter().map(|z| self.heights(z, state)).collect();
        gap.squares.retain(|p| {
            let at = place_of(p.at);
            let taken = |of: &Painted| of.get(&at).is_some_and(|y| (y - p.at[1]).abs() <= SAME);
            !theirs.iter().any(taken)
        });
        // One the gap still has squares in lies on another floor.
        let beside: Vec<&Rings> = (others.iter().map(|z| &z.0))
            .filter(|rings| {
                let cells = cells_in(rings);
                !gap.squares.iter().any(|p| cells.contains(&place_of(p.at)))
            })
            .collect();

        let had: Vec<&Zone> = zones.iter().map(|z| &z.zone).collect();
        let lines: Rings = had.iter().flat_map(|z| z.0.iter().cloned()).collect();
        let known = |others| Known {
            own: &lines,
            others,
        };
        let shapes = (had.iter()).fold(vec![], |all: Vec<Rings>, z| {
            overlay(&all.concat(), &z.0, OverlayRule::Union)
        });
        // Lines the zones share leave one shape with no hole of its own.
        let whole = gap.squares.is_empty() && shapes.len() == 1 && shapes[0].len() == 1;
        let own = shapes.concat();
        let rings = match laid(&own, &gap, &beside).filter(|_| !whole) {
            Some((blob, met)) => known(met).tidied(overlay(&own, &blob, OverlayRule::Union)),
            None => known(vec![]).tidied(shapes),
        };
        painted.extend(gap.squares.iter().map(|p| (place_of(p.at), p.at[1])));
        self.stood_on(&painted, rings, &had, state)
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Presence;
    use zootr_logic::shape::area;

    use super::super::Level;
    use super::super::tests::{ground, slab};
    use super::*;

    const ALWAYS: fn(Option<&Presence>) -> bool = |_| true;

    /// A 10 m square, and a bridge over its middle.
    fn yard() -> Ground {
        ground(
            vec![
                slab("Fake_Floor", 0.0, None),
                slab("Fake_Bridge", 8.0, None),
            ],
            vec![],
        )
    }

    /// From `l` to `r`, all the way across, on the floor `y` high.
    fn strip(l: f32, r: f32, y: f32) -> Zone {
        let ring = vec![[l, 0.0], [r, 0.0], [r, 10.0], [l, 10.0]];
        (vec![ring], Level::Near(y))
    }

    fn joined(zones: &[Zone], others: &[Zone]) -> Outline {
        let made = yard().joined(zones.to_vec(), others, 3.0, &ALWAYS);
        made.unwrap()
    }

    fn sizes(made: &Outline) -> Vec<f32> {
        made.rings.iter().map(|r| area(r).round()).collect()
    }

    /// Two that share a line are one shape, on their own corners.
    #[test]
    fn zones_that_share_a_line_are_one_shape() {
        let made = joined(&[strip(0.0, 4.0, 0.0), strip(4.0, 10.0, 0.0)], &[]);
        assert_eq!(sizes(&made), [100.0]);
        for corner in [[0.0, 0.0], [0.0, 10.0], [10.0, 0.0], [10.0, 10.0]] {
            assert!(made.rings[0].contains(&corner), "{made:?}");
        }
        assert!(made.heights[0].iter().all(|y| *y == 0.0));
        assert_eq!(made.off, 0);
    }

    /// The sliver between them is filled, a hair's one too.
    #[test]
    fn a_sliver_between_them_is_filled() {
        for left in [2.0, 3.6, 3.999] {
            let made = joined(&[strip(0.0, left, 0.0), strip(4.0, 10.0, 0.0)], &[]);
            assert_eq!(sizes(&made), [100.0], "from {left}");
        }
    }

    /// Those too far apart stay two shapes, and what another zone has
    /// between them stays its own.
    #[test]
    fn zones_apart_stay_two_shapes() {
        let ends = [strip(0.0, 2.0, 0.0), strip(8.0, 10.0, 0.0)];
        assert_eq!(sizes(&joined(&ends, &[])), [20.0, 20.0]);
        let near = [strip(0.0, 4.0, 0.0), strip(6.0, 10.0, 0.0)];
        assert_eq!(sizes(&joined(&near, &[strip(4.0, 6.0, 0.0)])), [40.0, 40.0]);
        // On the bridge, it's in nobody's way.
        assert_eq!(sizes(&joined(&near, &[strip(4.0, 6.0, 8.0)])), [100.0]);
    }

    /// One over another isn't one zone with it.
    #[test]
    fn one_over_another_is_told() {
        let over = |zones: &[Zone]| yard().stacked(zones, &ALWAYS);
        let (low, high) = (strip(0.0, 6.0, 0.0), strip(4.0, 10.0, 8.0));
        assert_eq!(
            over(&[low.clone(), strip(6.0, 10.0, 0.0), high]),
            Some([2, 0])
        );
        assert_eq!(over(&[low, strip(5.0, 10.0, 0.0)]), None);
    }
}
