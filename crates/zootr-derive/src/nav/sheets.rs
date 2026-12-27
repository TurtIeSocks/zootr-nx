//! The water the game draws, by its surface: Zora's River slopes, so the top
//! of its plane's box is over dry banks. Its river pieces and wet floors
//! hold no plane Link swims in ([`water::waters`]), so they're only here.

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_game::placed::Placement;
use zootr_game::world::Presence;

use super::kinds;
use super::mesh::height_in;
use super::shape::{cached, place};
use super::water::{self, Bounds, Triangles};

/// A placed water's surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub name: String,
    /// Its surface in the world: its model's, or its box's top where the
    /// model's can't be read.
    pub triangles: Triangles,
    /// How far under its surface it reaches, in m.
    pub deep: f32,
    /// `None` when it's always there.
    pub presence: Option<Presence>,
}

impl Sheet {
    /// The water placed as `placed`, whose model spans `bounds` and draws
    /// `triangles`: none when they can't be read.
    pub fn of(placed: &Placement, (lo, hi): Bounds, triangles: &Triangles) -> Self {
        let corner = |x: f32, z: f32| [x, hi[1], z];
        let [a, b, c, d] = [
            corner(lo[0], lo[2]),
            corner(hi[0], lo[2]),
            corner(hi[0], hi[2]),
            corner(lo[0], hi[2]),
        ];
        let top = [[a, b, c], [a, c, d]];
        let drawn = match triangles.is_empty() {
            true => &top[..],
            false => triangles,
        };
        Self {
            name: placed.name.clone(),
            triangles: (drawn.iter())
                .map(|t| t.map(|c| place(c, &placed.pose)))
                .collect(),
            deep: (hi[1] - lo[1]) * placed.pose.scale[1].abs(),
            presence: placed.presence.clone(),
        }
    }

    /// How high its surface is at (x, z), where it spreads that far.
    pub fn surface(&self, x: f32, z: f32) -> Option<f32> {
        (self.triangles.iter())
            .filter_map(|t| height_in(t, x, z))
            .max_by(f32::total_cmp)
    }
}

/// The waters among `placed`, whatever the flags: each says which shows it.
/// Each actor's model is read once.
pub fn sheets(romfs: &Romfs, placed: &[Placement]) -> Result<Vec<Sheet>> {
    let mut models: HashMap<&str, Option<(Bounds, Triangles)>> = HashMap::new();
    let mut out = vec![];
    for p in placed.iter().filter(|p| drawn(&p.name)) {
        let model = cached(&mut models, p.name.as_str(), || {
            water::volume(romfs, &p.name)
        })?;
        out.extend(model.as_ref().map(|(b, t)| Sheet::of(p, *b, t)));
    }
    Ok(out)
}

/// Whether a placement named `name` draws water with a volume: a plane
/// Link swims in, or a river's or a wet floor's own piece, which holds no
/// plane.
fn drawn(name: &str) -> bool {
    kinds::water(name)
        || ["RiverRail", "ShallowWater"]
            .iter()
            .any(|w| name.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::water::tests::placed;

    /// A river's surface is as high at a spot as it's drawn there, and its
    /// box's top stands in for one that can't be read.
    #[test]
    fn a_sloping_water_is_as_high_as_its_surface_there() {
        let bounds = ([0.0, -2.0, 0.0], [10.0, 4.0, 10.0]);
        let slope = vec![[[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [10.0, 4.0, 0.0]]];
        let at = placed([100.0, 50.0, 0.0], 0.0, [1.0; 3]);
        let river = Sheet::of(&at, bounds, &slope);
        assert!((river.surface(105.0, 1.0).unwrap() - 52.0).abs() < 1e-3);
        assert_eq!(river.surface(109.0, 9.0), None, "past its bank");
        assert_eq!(river.deep, 6.0);
        let boxed = Sheet::of(&at, bounds, &vec![]);
        assert!((boxed.surface(109.0, 9.0).unwrap() - 54.0).abs() < 1e-3);
    }
}
