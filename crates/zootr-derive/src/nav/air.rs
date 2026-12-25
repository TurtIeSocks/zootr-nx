//! The invisible walls built from primitives (a box, a cylinder): the
//! `FldObj_AirWall_*` placements. The navmesh runs through them and they
//! hold no collision mesh, so [`super::mesh::walls`] never meets them.
//! Each is its body's shape placed by its pose (a polytope by its corners),
//! and does to Link what its body's masks and its primitive's presets let
//! it (the collision filter). A cliff's climb stoppers are these too.

use ounce_formats::Fields;
use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_raw::key::Field;

use super::filter::{Filter, Touch};
use super::shape::{
    BODY_SHAPE, FILE, Part, Physics, RIGID_BODIES, SHAPES, Solid, cached, entry, maps, physics_of,
    primitives, tight,
};
use zootr_game::known::field;
use zootr_game::placed::Placement;

/// One primitive of an invisible wall, placed.
#[derive(Clone, Debug)]
pub struct AirBox {
    /// Its placement, by its index in the list given.
    pub placed: usize,
    pub solid: Solid,
    pub touch: Touch,
}

/// The primitives of `actor`'s invisible-wall bodies that touch Link on
/// foot or climbing, in the actor's space.
fn parts(romfs: &Romfs, filter: &Filter, actor: &str) -> Result<Vec<(Part, Touch)>> {
    let Some(Physics { pack, set, .. }) = physics_of(romfs, actor)? else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for body in maps(&set, RIGID_BODIES) {
        let Some(body) = FILE.text(body).map(|f| pack.resolve(f)).transpose()? else {
            continue;
        };
        let Some(body) = body else { continue };
        if body.text(field::SUB_LAYER_ENTITY) != Some(field::AIR_WALL.get()) {
            continue;
        }
        let Some(name) = BODY_SHAPE.text(&body) else {
            continue;
        };
        let Some(shape) = entry(&set, SHAPES, name)
            .map(|f| pack.resolve(f))
            .transpose()?
        else {
            continue;
        };
        let Some(shape) = shape else { continue };
        let masks = [
            filter.layer_mask(body.text(field::ENABLE_LAYER_HIT_MASK)),
            filter.sub_layer_mask(body.text(field::ENABLE_SUB_LAYER_HIT_MASK)),
        ];
        for (part, presets) in primitives(&shape) {
            let touch = filter.presets(masks, presets.iter().map(String::as_str));
            if touch.on_foot || touch.climbing {
                out.push((part, touch));
            }
        }
    }
    Ok(out)
}

/// The invisible walls `placed` holds that touch Link, each primitive
/// placed by its pose. Each actor's pack is read once.
pub fn air_boxes(romfs: &Romfs, placed: &[Placement]) -> Result<Vec<AirBox>> {
    let filter = Filter::get(romfs)?;
    let mut by: HashMap<&str, Vec<(Part, Touch)>> = HashMap::new();
    let mut out = vec![];
    for (i, p) in placed.iter().enumerate() {
        let parts = cached(&mut by, &p.name, || parts(romfs, filter, &p.name))?;
        out.extend(parts.iter().map(|(part, touch)| AirBox {
            placed: i,
            solid: tight(part, p),
            touch: *touch,
        }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{actor, map};
    use zootr_game::placed::Map;

    /// Death Mountain Trail as a child: its player walls stand as 4 m
    /// boxes scaled by their placements and stop Link on foot, its
    /// unridable ones too but never as floor, and the camera's walls
    /// aren't there at all.
    #[test]
    fn the_trail_s_invisible_walls_stop_link() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let placed = Map::open(&romfs, map::DEATH_MOUNTAIN_TRAIL_CHILD)
            .unwrap()
            .placements();
        let walls = air_boxes(&romfs, &placed).unwrap();
        let named = |name: &str| {
            walls
                .iter()
                .filter(|w| w.solid.name == name)
                .collect::<Vec<_>>()
        };
        let player = named(actor::FLD_OBJ_AIR_WALL_PLAYER);
        assert_eq!(player.len(), 17);
        assert!(player.iter().all(|w| w.touch.on_foot && w.touch.ridable));
        let unridable = named(actor::FLD_OBJ_AIR_WALL_PLAYER_UNRIDABLE);
        assert_eq!(unridable.len(), 11);
        assert!(
            unridable
                .iter()
                .all(|w| w.touch.on_foot && !w.touch.ridable)
        );
        assert!(named(actor::FLD_OBJ_AIR_WALL_CAMERA_SIGHT_AND_CAMERA_BODY).is_empty());
        for w in &walls {
            assert!(
                w.solid.ring.len() >= 3 && w.solid.high > w.solid.low,
                "{w:?}"
            );
        }
    }
}
