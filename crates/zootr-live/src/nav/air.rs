//! The invisible walls built from primitives (a box, a cylinder): the
//! `FldObj_AirWall_*` placements. The navmesh runs through them and they
//! hold no collision mesh, so [`super::mesh::walls`] never meets them.
//! Each is its body's shape placed by its pose (a polytope by its corners),
//! and does to Link what its body's masks and its primitive's presets let
//! it (the collision filter). A cliff's climb stoppers are these too.
//! So are the bodies an enemy carries to stop Link alone
//! ([`player_blocks`]).

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{BymlMap, Romfs};

use super::filter::{Filter, Touch};
use super::shape::{
    BODY_SHAPE, ENTRY_NAME, FILE, Part, Physics, RIGID_BODIES, SHAPES, Solid, cached, entry, maps,
    physics_of, primitives, text, tight,
};
use crate::known::field;
use crate::warp::Placement;

/// One primitive of an invisible wall, placed.
#[derive(Clone, Debug)]
pub struct AirBox {
    /// Its placement, by its index in the list given.
    pub placed: usize,
    pub solid: Solid,
    pub touch: Touch,
}

/// The shape of a rigid body a reader takes, `None` for a body it
/// leaves: the body's file, and its name in its controller set.
type Pick = for<'a> fn(&'a BymlMap, &'a str) -> Option<&'a str>;

/// An invisible wall's body, by the shape it names.
fn air_wall<'a>(body: &'a BymlMap, _: &'a str) -> Option<&'a str> {
    let wall = text(body, field::SUB_LAYER_ENTITY.get()) == Some(field::AIR_WALL.get());
    text(body, BODY_SHAPE.get()).filter(|_| wall)
}

/// A body that stops Link and nothing else, by the shape it names, or
/// else the one named as the body is.
fn player_block<'a>(body: &'a BymlMap, name: &'a str) -> Option<&'a str> {
    let only = field::HIT_ONLY_PLAYER.get();
    let block = text(body, field::ENABLE_LAYER_HIT_MASK.get()) == Some(only);
    block.then(|| text(body, BODY_SHAPE.get()).unwrap_or(name))
}

/// The primitives of `actor`'s bodies `pick` takes that touch Link on
/// foot or climbing, in the actor's space.
fn parts(romfs: &Romfs, filter: &Filter, actor: &str, pick: Pick) -> Result<Vec<(Part, Touch)>> {
    let Some(Physics { pack, set, .. }) = physics_of(romfs, actor)? else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for listed in maps(&set, RIGID_BODIES.get()) {
        let Some(body) = text(listed, FILE.get())
            .map(|f| pack.resolve(f))
            .transpose()?
        else {
            continue;
        };
        let Some(body) = body else { continue };
        let Some(name) = pick(&body, text(listed, ENTRY_NAME).unwrap_or_default()) else {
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
            filter.layer_mask(text(&body, field::ENABLE_LAYER_HIT_MASK.get())),
            filter.sub_layer_mask(text(&body, field::ENABLE_SUB_LAYER_HIT_MASK.get())),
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
    boxes(romfs, placed, air_wall)
}

/// The bodies `placed` holds that stop Link and nothing else, each
/// primitive placed by its pose: a Skulltula carries a box 3 m wide
/// across the corridor it hangs in.
pub fn player_blocks(romfs: &Romfs, placed: &[Placement]) -> Result<Vec<AirBox>> {
    boxes(romfs, placed, player_block)
}

/// The primitives of the bodies `pick` takes in `placed` that touch
/// Link, each placed by its pose. Each actor's pack is read once.
fn boxes(romfs: &Romfs, placed: &[Placement], pick: Pick) -> Result<Vec<AirBox>> {
    let filter = Filter::get(romfs)?;
    let mut by: HashMap<&str, Vec<(Part, Touch)>> = HashMap::new();
    let mut out = vec![];
    for (i, p) in placed.iter().enumerate() {
        let parts = cached(&mut by, &p.name, || parts(romfs, filter, &p.name, pick))?;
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
    use crate::known::{actor, map};

    /// Death Mountain Trail as a child: its player walls stand as 4 m
    /// boxes scaled by their placements and stop Link on foot, its
    /// unridable ones too but never as floor, and the camera's walls
    /// aren't there at all.
    #[test]
    fn the_trail_s_invisible_walls_stop_link() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let placed = crate::warp::placements_in(&romfs, map::DEATH_MOUNTAIN_TRAIL_CHILD).unwrap();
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

    /// Each of the Well's four Skulltulas carries a box 3 m wide that
    /// stops Link on foot, wider than the corridor it hangs in.
    #[test]
    fn a_skulltula_carries_a_block_wider_than_its_corridor() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let placed = crate::warp::placements_in(&romfs, map::BOTTOM_OF_THE_WELL).unwrap();
        let blocks = player_blocks(&romfs, &placed).unwrap();
        let width = |b: &AirBox| {
            let ring = &b.solid.ring;
            let pairs = ring.iter().flat_map(|p| ring.iter().map(move |q| (p, q)));
            let apart = pairs.map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]));
            apart.fold(0.0, f32::max)
        };
        let wide: std::collections::BTreeSet<usize> = (blocks.iter())
            .filter(|b| b.solid.name == actor::ENEMY_SKULLTULA.get())
            .filter(|b| b.touch.on_foot && width(b) >= 3.0)
            .map(|b| b.placed)
            .collect();
        assert_eq!(wide.len(), 4, "{blocks:?}");
    }
}
