//! The solids a map's navmesh doesn't know, which a route keeps clear of.
//! What an actor is solid as is read a layer down, in [`zootr_logic::shape`].

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::kinds;
use zootr_game::placed::Placement;
pub use zootr_logic::shape::*;

/// The solids of `placed` that the map's navmesh doesn't know: the parts
/// of each placement whose actor cuts the mesh at run time and collides. A door is
/// passed through by its link in the graph, so it's no solid here. Each
/// actor's shape is read once.
pub fn solids(romfs: &Romfs, placed: &[Placement]) -> Result<Vec<Solid>> {
    solids_by(romfs, placed, |part, p| Some(solid(part, p)))
}

/// [`solids`], each part placed by `make`, which may leave it out.
pub fn solids_by<T>(
    romfs: &Romfs,
    placed: &[Placement],
    make: impl Fn(&Part, &Placement) -> Option<T>,
) -> Result<Vec<T>> {
    let mut shapes: HashMap<&str, Option<Shape>> = HashMap::new();
    let mut out = vec![];
    for p in placed.iter().filter(|p| !kinds::is_door(&p.name)) {
        let Some(shape) = cached(&mut shapes, &p.name, || shape_of(romfs, &p.name))? else {
            continue;
        };
        if shape.cuts_mesh && shape.collides {
            out.extend(shape.parts.iter().filter_map(|part| make(part, p)));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::nav::Level;
    use zootr_game::known::{actor, map};

    /// Kokiri Forest as a child: the props whose packs cut the mesh (chests,
    /// pots, rocks, bushes, signs) each get a footprint, and its doors none.
    #[test]
    fn the_forest_s_props_stand_as_solids() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new("../../dump/oot.nup");
        let level = Level::of(&romfs, game, map::KOKIRI_FOREST_CHILD).unwrap();
        let named = |name: &str| level.solids.iter().filter(|s| s.name == name).count();
        assert_eq!(named(actor::OBJ_T_BOX_A_01), 5);
        assert!(level.solids.len() >= 50, "{}", level.solids.len());
        assert!(level.solids.iter().all(|s| !kinds::is_door(&s.name)));
        for s in &level.solids {
            assert!(s.ring.len() >= 3, "{s:?}");
            assert!(s.high > s.low && s.high - s.low < 10.0, "{s:?}");
        }
    }
}
