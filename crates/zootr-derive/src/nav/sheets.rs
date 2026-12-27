//! The water the game draws, by its surface: Zora's River slopes, so the top
//! of its plane's box is over dry banks. River pieces, falls and wet floors
//! aren't planes Link swims in by name ([`water::waters`]), so they're only
//! here.

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};
use zootr_game::placed::Placement;
use zootr_game::world::Presence;
use zootr_seed::map::shown::State;

use super::kinds;
use super::mesh::height_in;
use super::shape::{cached, place};
use super::water::{self, Bounds, Triangles, span};

/// A pack file only a water with a volume has: a plane Link swims in, or a
/// river's, a fall's or a wet floor's own piece.
const HOLDS: &str = "/BlackboardParamTable/WaterVolume.";
/// The meshes of a water model that are its surface.
const SURFACE: &str = "Surface";
/// The meshes of a waterfall that hold no water.
const FALL: &[&str] = &["WaterFall", "Basin", "Seal"];

/// A placed water's surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub name: String,
    /// Its surface in the world.
    pub triangles: Triangles,
    /// How far under its surface it reaches, in m.
    pub deep: f32,
    /// `None` when it's always there.
    pub presence: Option<Presence>,
    /// The placement it's of, by its hash.
    pub placed: Option<u64>,
}

/// A water's model, before it's placed.
struct Model {
    surface: Triangles,
    /// How far under its surface it reaches, in m.
    deep: f32,
}

/// A mesh of a water's model: its name, its corners and its triangles, none
/// when they can't be read.
type Part = (String, Vec<[f32; 3]>, Triangles);

impl Model {
    /// The water `parts` draw: its surface meshes, as far down as its volume
    /// goes under them. With none named for its surface, whatever else it
    /// draws but a fall's foam and basin, and with none of those either, the
    /// top of its volume. `None` when it's a fall alone.
    fn of(parts: &[Part]) -> Option<Self> {
        let named = |any: &[&str], name: &str| any.iter().any(|n| name.contains(n));
        let triangles = |keep: &dyn Fn(&str) -> bool| -> Triangles {
            let kept = parts.iter().filter(|(name, ..)| keep(name));
            kept.flat_map(|(.., t)| t).copied().collect()
        };
        let volume = |name: &str| named(&["WaterVolume", "Box"], name) && !name.contains(SURFACE);
        let held = span(
            (parts.iter().filter(|(n, ..)| volume(n)))
                .flat_map(|(_, p, _)| p)
                .copied(),
        );
        let surface = [
            triangles(&|name| name.contains(SURFACE)),
            triangles(&|name| !volume(name) && !named(FALL, name)),
            held.map(top).unwrap_or_default(),
        ]
        .into_iter()
        .find(|t| !t.is_empty())?;
        let low = surface.as_flattened().iter().map(|p| p[1]);
        let low = low.fold(f32::INFINITY, f32::min);
        let deep = held.map(|(lo, _)| low - lo[1]).filter(|deep| *deep > 0.0);
        Some(Self {
            surface,
            deep: deep.unwrap_or(water::DEEP),
        })
    }

    /// The water `actor` draws, `None` when it holds none.
    fn read(romfs: &Romfs, actor: &str) -> Result<Option<Self>> {
        // An effect's locator only plays ripples.
        if !["Land_", "Obj_"].iter().any(|kind| actor.starts_with(kind)) {
            return Ok(None);
        }
        let pack = ActorPack::load(romfs, actor)?;
        if !kinds::water(actor) && !pack.files().iter().any(|f| f.contains(HOLDS)) {
            return Ok(None);
        }
        let Some(data) = water::model(romfs, &pack)? else {
            return Ok(None);
        };
        let part = |name: String| {
            let points = ounce_formats::positions(&data, &name).ok()?;
            let corners = |t: &[usize; 3]| {
                Some([points.get(t[0])?, points.get(t[1])?, points.get(t[2])?].map(|p| *p))
            };
            let triangles = (ounce_formats::drawn_triangles(&data, &name, 0).ok())
                .and_then(|t| t.as_chunks::<3>().0.iter().map(corners).collect());
            Some((name, points, triangles.unwrap_or_default()))
        };
        let names = ounce_formats::shape_names(&data).into_iter();
        Ok(Self::of(&names.filter_map(part).collect::<Vec<_>>()))
    }
}

/// The top of a box.
pub fn top((lo, hi): Bounds) -> Triangles {
    let [a, b, c, d] = [
        [lo[0], hi[1], lo[2]],
        [hi[0], hi[1], lo[2]],
        [hi[0], hi[1], hi[2]],
        [lo[0], hi[1], hi[2]],
    ];
    vec![[a, b, c], [a, c, d]]
}

impl Sheet {
    /// The water placed as `placed`, which draws `model`.
    fn of(placed: &Placement, model: &Model) -> Self {
        Self {
            name: placed.name.clone(),
            triangles: (model.surface.iter())
                .map(|t| t.map(|c| place(c, &placed.pose)))
                .collect(),
            deep: model.deep * placed.pose.scale[1].abs(),
            presence: placed.presence.clone(),
            placed: placed.hash,
        }
    }

    /// How high its surface is at (x, z), where it spreads that far.
    pub fn surface(&self, x: f32, z: f32) -> Option<f32> {
        (self.triangles.iter())
            .filter_map(|t| height_in(t, x, z))
            .max_by(f32::total_cmp)
    }

    /// Whether it's there in `state`, and how much higher than placed its
    /// surface is then, in m.
    pub fn shown(&self, state: &impl State) -> Option<f32> {
        if !state.there(self.placed, self.presence.as_ref()) {
            return None;
        }
        let Some(height) = state.height(self.placed) else {
            return Some(0.0);
        };
        let ys = self.triangles.as_flattened().iter().map(|p| p[1]);
        Some(height - ys.max_by(f32::total_cmp)?)
    }
}

/// The waters among `placed`, whatever the flags: each says which shows it.
/// Each actor's model is read once.
pub fn sheets(romfs: &Romfs, placed: &[Placement]) -> Result<Vec<Sheet>> {
    let mut models: HashMap<&str, Option<Model>> = HashMap::new();
    let mut out = vec![];
    for p in placed {
        let model = cached(&mut models, p.name.as_str(), || Model::read(romfs, &p.name))?;
        out.extend(model.as_ref().map(|m| Sheet::of(p, m)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::water::tests::placed;
    use zootr_game::known::{ActorName, actor};

    fn part(name: &str, triangles: Triangles) -> Part {
        (name.into(), triangles.as_flattened().to_vec(), triangles)
    }

    /// A river's surface is as high at a spot as it's drawn there, and its
    /// box's top stands in for one that can't be read.
    #[test]
    fn a_sloping_water_is_as_high_as_its_surface_there() {
        let slope = vec![[[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [10.0, 4.0, 0.0]]];
        let under = vec![[[0.0, -2.0, 0.0], [10.0, 4.0, 10.0], [10.0, 2.0, 0.0]]];
        let at = placed([100.0, 50.0, 0.0], 0.0, [1.0; 3]);
        let river = [part("FakeSurface", slope), part("FakeBox", under)];
        let sheet = Sheet::of(&at, &Model::of(&river).unwrap());
        assert!((sheet.surface(105.0, 1.0).unwrap() - 52.0).abs() < 1e-3);
        assert_eq!(sheet.surface(109.0, 9.0), None, "past its bank");
        assert_eq!(sheet.deep, 2.0, "under its surface, not its highest corner");
        let boxed = Sheet::of(&at, &Model::of(&river[1..]).unwrap());
        assert!((boxed.surface(109.0, 9.0).unwrap() - 54.0).abs() < 1e-3);
        assert_eq!(boxed.deep, 6.0);
    }

    #[test]
    fn a_fall_alone_holds_no_water_and_a_plain_plane_does() {
        let t = vec![[[0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]]];
        assert!(Model::of(&[part("Fake__Mt_WaterFall", t.clone())]).is_none());
        let plane = Model::of(&[part("Fake__Mt_Water_Front", t.clone())]).unwrap();
        assert_eq!((plane.surface, plane.deep), (t, water::DEEP));
    }

    /// Hyrule Field's river and moat are pieces no name marks, drawn in
    /// several submeshes.
    #[test]
    fn the_fields_river_is_water_and_slopes() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let read = |name: &ActorName| Model::read(&romfs, name).unwrap();
        let river = read(actor::LAND_HRL_FIELD_ZORA_RIVER_A_01).unwrap();
        assert!((river.deep - 5.0).abs() < 0.1);
        let ys = || river.surface.as_flattened().iter().map(|p| p[1]);
        assert!(ys().fold(0.0, f32::min) < -10.0);
        assert!(read(actor::LAND_HRL_FIELD_RIVERBANK_A_01).is_none());
        assert!(read(actor::EFT_LOC_WALL_WATER_RIPPLE_S_00).is_none());
    }
}
