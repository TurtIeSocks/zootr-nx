//! Which floor a zone's tint covers: its own, and none its outline only
//! passes over or under.

use zootr_seed::map::shown::State;

use super::outline::{Painted, STEP, WAYS, Zone, place_of, step};
use super::paint::middle;
use super::{Ground, Level};

/// How high each square of a zone's own ground is. None where the zone has
/// no corners to say how high it is, so any floor it takes is its own.
pub(super) struct Owned(Option<Painted>);

impl Owned {
    /// Whether the floor `y` high at `spot` is the own ground of the zone on
    /// `level`.
    pub(super) fn has(&self, level: &Level, spot: [f32; 2], y: f32) -> bool {
        let Some(high) = &self.0 else {
            return true;
        };
        let near = |at: f32| (at - y).abs() <= STEP;
        let there = high.get(&place_of([spot[0], y, spot[1]]));
        near(level.middle(spot)) || there.is_some_and(|at| near(*at))
    }
}

impl Ground {
    /// What of `zone` is its own ground: what's as high as its corners give,
    /// and what goes on from that, as a hill in it does. An island's top in a
    /// river's zone is the only floor there, and still not the river's.
    pub(super) fn owned(&self, zone: &Zone, state: &(impl State + Sync)) -> Owned {
        let level = &zone.1;
        if !matches!(level, Level::Corners(_)) {
            return Owned(None);
        }
        let all = self.heights(zone, state);
        let near = |at, y: f32| (level.middle(middle(at)) - y).abs() <= STEP;
        let mut high: Painted = (all.iter())
            .filter(|(at, y)| near(**at, **y))
            .map(|(at, y)| (*at, *y))
            .collect();
        let mut next: Vec<_> = high.iter().map(|(at, y)| (*at, *y)).collect();
        while let Some((at, y)) = next.pop() {
            for to in WAYS.map(|by| step(at, by, 1)) {
                if let Some(up) = all.get(&to)
                    && (up - y).abs() <= STEP
                    && high.insert(to, *up).is_none()
                {
                    next.push((to, *up));
                }
            }
        }
        Owned(Some(high))
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Presence;
    use zootr_logic::shape::{Corners, Rings};

    use super::super::tests::ground;
    use super::*;
    use crate::nav::floors::Tri;
    use crate::nav::mesh::Wall;

    const ALWAYS: fn(Option<&Presence>) -> bool = |_| true;

    /// Floor from `left` to `right` on x and 0 to 10 on z, `from` high at one
    /// end and `to` at the other.
    fn floor([left, right]: [f32; 2], [from, to]: [f32; 2]) -> Vec<Tri> {
        let [a, b] = [[left, from, 0.0], [left, from, 10.0]];
        let [c, d] = [[right, to, 10.0], [right, to, 0.0]];
        vec![[a, b, c], [a, c, d]]
    }

    /// How high a zone at 100 m all round is tinted on `parts`.
    fn tinted(parts: Vec<Vec<Tri>>) -> f32 {
        let g = ground(vec![Wall::new("floor", parts.concat())], vec![]);
        let rings: Rings = vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]];
        let corners = Corners::of(&rings, &vec![vec![100.0; 4]]).unwrap();
        let made = g.drape(&rings, &Level::Corners(corners), &ALWAYS);
        let ys = made.triangles.iter().flatten().map(|p| p[1]);
        ys.fold(0.0, f32::max)
    }

    #[test]
    fn an_islands_top_isnt_the_zones_round_it_and_a_hills_is() {
        let flat = |x: [f32; 2]| floor(x, [100.0; 2]);
        let island = vec![
            flat([0.0, 4.0]),
            floor([4.0, 6.0], [108.0; 2]),
            flat([6.0, 10.0]),
        ];
        assert_eq!(tinted(island), 100.0);
        let hill = vec![
            floor([0.0, 5.0], [100.0, 104.0]),
            floor([5.0, 10.0], [104.0, 100.0]),
        ];
        assert!(tinted(hill) > 103.5);
    }
}
