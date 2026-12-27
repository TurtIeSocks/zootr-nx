//! How a stand-in stands where it replaces something: on a shop's shelf,
//! scaled to one size that fits under the one above, or where a placed
//! actor stood.

use anyhow::Result;
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields};
use ounce_romfs::ActorPack;

use super::{SPIN, TOKEN_POSE};
use crate::actors::{ANIMATIONS, ARCHIVE, Tables, model, own_pose, row};
use crate::heights::{self, Hull, Role, Turn, UPRIGHT};
use crate::known::{ItemName, field, item};
use crate::made::measured_as;
use crate::notes;

/// How a shelf item stands at a slot: the pose it plays beside the spin,
/// how far it rises, its middle from its origin once placed
/// ([`Hull::middle`]), and the even scale its placement takes
/// ([`SHELF_BOX`]). It takes the slot's own turn.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub pose: String,
    pub rise: f32,
    pub middle: [f32; 3],
    pub scale: f32,
}

/// The least a shelf item shrinks to. Nothing is expected to need it: a
/// test names any item that does.
pub const MIN_SCALE: f32 = 0.3;
/// The most a shelf item grows to.
pub(crate) const MAX_SCALE: f32 = 1.5;
/// How far a shelf item's lowest point hovers over the plank under it, so
/// the plank's front lip doesn't hide its bottom from the shop's camera.
/// The vanilla heart refill hovers 6.7 cm in the Kokiri Shop; live, 4 cm
/// still hid the Heart Container's tip and 7 cm showed it whole
/// (`research/shops.md`, 2026-12-06).
pub const HOVER: f32 = 0.07;
/// The box every shelf item is scaled to fit, the same in every shop: its
/// height and its width across the spin ([`Hull::size`]), in metres. As
/// tall as the seed and nut bundles, and no taller than the boss key grows
/// at [`MAX_SCALE`], so both keys come out one size. Biggoron's Sword
/// and the Hammer spin about one slot wide (`research/shops.md`, frames
/// of 0.26, 0.32 and 0.40 m by 0.8 and 1.0 m, 2026-12-06). A long model
/// ([`Pick::wide`]) takes the width alone.
pub const SHELF_BOX: [f32; 2] = [0.32, 1.0];
/// The tallest an item its pose tilts stands ([`tilted`]), in metres: as
/// the vanilla sticks, bombs, arrows and shields.
pub const TILTED_HEIGHT: f32 = 0.5;
/// How wide an item squat in its pose spins, in metres: the box's height
/// would let a Tektite on its feet sprawl over its neighbours.
const SQUAT_WIDTH: f32 = 0.6;

/// How `item` stands in place of the shelf `goods`, at a slot turned by
/// `turn` with `gap` up to the shelf above: in its [`pose`], scaled to
/// [`SHELF_BOX`] (taller where its pose tilts it, [`tilted`]) and shrunk
/// further if its spin doesn't pass the gap ([`shrink`]). Its lowest point
/// sits on the slot's seat, [`HOVER`] over it where that's a plank.
pub fn fit(
    tables: &Tables,
    goods: &ActorPack,
    item: &ActorPack,
    turn: [f32; 3],
    gap: Option<f32>,
    plank: Option<f32>,
) -> Result<Fit> {
    let place = heights::euler(turn);
    // Over a plank it hovers, which leaves that much less room above.
    let hover = plank.map_or(0.0, |_| HOVER);
    let anchor = seat(tables, goods, turn, plank)? + hover;
    let gap = gap.map(|g| g - hover);
    let hull = |pose: &str| -> Result<Hull> {
        heights::shown(goods, item, Role::Shelf, Some(pose))?.hull(&tables.actor, &item.name)
    };
    let pose = pose(&tables.actor, item, Role::Shelf)?;
    let shown = hull(&pose)?;
    let size = match pick(&tables.actor, &ItemName::of(&item.name))? {
        Some(pick) if pick.wide => normal(&shown, [f32::INFINITY, SHELF_BOX[1]]),
        Some(_) => normal(&shown, SHELF_BOX),
        None if shown.flat() => normal(&shown, [SHELF_BOX[0], SQUAT_WIDTH]),
        None => normal(&shown, SHELF_BOX).max(tilted(&hull(TOKEN_POSE)?, &shown)),
    };
    let scale = shrink(&shown, &place, gap, size);
    let shown = shown.scaled(scale);
    Ok(Fit {
        pose,
        rise: anchor - shown.lo(&place),
        middle: shown.middle(&place, true),
        scale,
    })
}

/// The scale that keeps an item as big as [`SHELF_BOX`] has it `modelled`,
/// up to [`TILTED_HEIGHT`], once its pose tilts it as `shown`: its height
/// there is its length aslant, which would halve the Hookshot. A pose that
/// also grows the model gives that back. A model lying flat has no height
/// to keep.
fn tilted(modelled: &Hull, shown: &Hull) -> f32 {
    if modelled.flat() {
        return 0.0;
    }
    let grown = (shown.radius() / modelled.radius()).max(1.0);
    let kept = normal(modelled, SHELF_BOX) / grown;
    kept.min(normal(shown, [TILTED_HEIGHT, SHELF_BOX[1]]))
}

/// How the maintainer picked a model to look where the rules of [`pose`]
/// and [`fit`] read wrong. An item with no pick follows them.
struct Pick {
    model: &'static ItemName,
    /// Where it leans in Biggoron's Sword's pose. That pose tips the bone
    /// under the root, so the spin, which turns the root, stays about up: a
    /// lean in the placement's own turn tumbles.
    leans: &'static [Role],
    /// Whether [`SHELF_BOX`]'s width alone sizes it: a long model's height
    /// is its length aslant, which would shrink it beside the other goods.
    wide: bool,
}

/// The maintainer's picks. The first three weapons lean alike everywhere.
/// The next three lean on a shelf alone: Biggoron's Sword is there for the
/// broken one, which shares its model file. The Hammer stands in its own
/// pose.
const PICKS: [Pick; 7] = {
    const fn pick(model: &'static ItemName, leans: &'static [Role], wide: bool) -> Pick {
        Pick { model, leans, wide }
    }
    const EVERYWHERE: &[Role] = &[Role::Shelf, Role::Rest];
    [
        pick(item::WEAPON_SWORD_MASTER, EVERYWHERE, true),
        pick(item::WEAPON_RANGE_BOW, EVERYWHERE, true),
        pick(item::WEAPON_SWORD_KOKIRI, EVERYWHERE, true),
        pick(item::WEAPON_SWORD_BIGGORON, &[Role::Shelf], false),
        pick(item::ARROW_LIGHT, &[Role::Shelf], false),
        pick(item::WEAPON_SHIELD_MIRROR, &[Role::Shelf], false),
        pick(item::HAMMER, &[], true),
    ]
};

/// The pick for `item`'s model. An item the seed makes has no row until
/// it's written, and none of them has one.
fn pick(actor: &BymlDoc, item: &ItemName) -> Result<Option<&'static Pick>> {
    if row(actor, item).is_err() {
        return Ok(None);
    }
    let model = model(actor, item)?;
    Ok(model.and_then(|m| PICKS.iter().find(|p| m == p.model.get())))
}

/// Whether `item`'s width alone sizes it on a shelf ([`Pick`]).
pub fn wide(actor: &BymlDoc, item: &ItemName) -> Result<bool> {
    Ok(pick(actor, item)?.is_some_and(|p| p.wide))
}

/// The scale that brings `item` into `size` (height, then width across
/// its spin), within [`MIN_SCALE`] and [`MAX_SCALE`].
fn normal(item: &Hull, [height, width]: [f32; 2]) -> f32 {
    let (h, w) = item.size();
    (height / h).min(width / w).clamp(MIN_SCALE, MAX_SCALE)
}

/// The largest whole hundredth up to `most` that `item`'s spin, scaled by
/// it at `place`, passes `gap` at, down to [`MIN_SCALE`].
fn shrink(item: &Hull, place: &Turn, gap: Option<f32>, most: f32) -> f32 {
    let hundredths = |s: f32| (s * 100.0 + 1e-3).floor() as u8;
    (hundredths(MIN_SCALE)..=hundredths(most))
        .rev()
        .map(|h| f32::from(h) / 100.0)
        .find(|&s| gap.is_none_or(|gap| heights::fits(&item.scaled(s), place, gap)))
        .unwrap_or(MIN_SCALE)
}

/// The pose `item` plays beside the spin wherever it stands: Biggoron's
/// Sword's where it leans ([`Pick`]), else the one the game gives it
/// ([`given_pose`]).
pub fn pose(actor: &BymlDoc, item: &ActorPack, role: Role) -> Result<String> {
    match lean_pose(actor, &ItemName::of(&item.name), role)? {
        Some(lean) => Ok(lean),
        None => given_pose(actor, item),
    }
}

/// Biggoron's Sword's pose when `item` leans in it at `role` ([`Pick`]).
pub fn lean_pose(actor: &BymlDoc, item: &ItemName, role: Role) -> Result<Option<String>> {
    let leans = pick(actor, item)?.is_some_and(|p| p.leans.contains(&role));
    Ok(leans.then(|| own_pose(item::WEAPON_SWORD_BIGGORON)))
}

/// Where a shelf item's lowest point goes, over its slot: on the plank
/// under it, else, on a shelf with no collision, where the goods' lowest
/// point was.
pub fn seat(tables: &Tables, goods: &ActorPack, turn: [f32; 3], plank: Option<f32>) -> Result<f32> {
    match plank {
        Some(plank) => Ok(plank),
        None => Ok(heights::shown(goods, goods, Role::Shelf, None)?
            .hull(&tables.actor, &goods.name)?
            .lo(&heights::euler(turn))),
    }
}

/// How far `item`, built on `template` and playing `pose` beside the spin
/// (its own archives when `None`), rises where `goods` stood, so its
/// lowest point meets theirs, or the floor at the placement's origin
/// without goods. A placement's turn here is a yaw, which moves neither.
pub fn placed_rise(
    tables: &Tables,
    goods: Option<&ActorPack>,
    template: &ActorPack,
    item: &ActorPack,
    pose: Option<&str>,
) -> Result<f32> {
    let at_rest = |template: &ActorPack, item: &ActorPack, pose| -> Result<Hull> {
        heights::shown(template, item, Role::Rest, pose)?.hull(&tables.actor, &item.name)
    };
    let item = at_rest(template, item, pose)?;
    Ok(match goods {
        Some(goods) => heights::rise(&at_rest(goods, goods, None)?, &item, &UPRIGHT),
        None => -item.lo(&UPRIGHT),
    })
}

/// The pose archives an `ActorInfo` row plays beside the spin.
fn poses(row: &BymlMap) -> impl Iterator<Item = &str> {
    let archives = match row.get(ANIMATIONS.get()) {
        Some(Byml::Array(archives)) => archives.as_slice(),
        _ => &[],
    };
    (archives.iter())
        .filter_map(|a| a.text(ARCHIVE))
        .filter(|a| *a != &**SPIN)
}

/// The pose the game gives `item`: the one its own actor plays, else its
/// model's own where only that model plays it (an ocarina in the pouch),
/// else the first its `ActorInfo` row names, else the token's, which leaves
/// it as it was modelled. The pause menu's medallions share the Light
/// Medallion's, small for the menu, so that one isn't its own. A song plays
/// it all the same, which it has only once the seed is written.
pub fn given_pose(actor: &BymlDoc, item: &ActorPack) -> Result<String> {
    let name = &ItemName::of(&item.name);
    if notes::note(name).is_some() {
        return Ok(notes::pose());
    }
    let played = heights::archives(item)?;
    if let Some(played) = played.into_iter().find(|a| *a != **SPIN) {
        return Ok(played);
    }
    let Some(model) = model(actor, name)? else {
        return Ok(TOKEN_POSE.to_string());
    };
    let own = own_pose(measured_as(&model).map_or(&model, |host| host.get()));
    let mut players = Vec::new();
    for row in actor.root.as_array()? {
        let row = row.as_map()?;
        if poses(row).any(|a| a == own) {
            players.push(row.text(field::MODEL_PROJECT_NAME));
        }
    }
    if !players.is_empty() && players.iter().all(|m| *m == Some(model.as_str())) {
        return Ok(own);
    }
    let row = row(actor, name)?;
    Ok((poses(&row).next().unwrap_or(TOKEN_POSE)).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::OWN_POSE;
    use crate::game::dev_dump;
    use crate::known::item;

    /// A 1 m post, upright.
    fn post(height: f32) -> Hull {
        let points = [[0.0; 3], [0.0, height, 0.0]];
        Hull::posed(heights::Kind::Mesh, &points, &[heights::IDENTITY])
    }

    #[test]
    fn an_item_scales_to_the_box_within_its_bounds() {
        let wide = Hull::posed(
            heights::Kind::Mesh,
            &[[-1.0, 0.0, 0.0], [1.0, 0.5, 0.0]],
            &[heights::IDENTITY],
        );
        // Height binds a post, width a bar, each to its own side of the box.
        assert_eq!(normal(&post(0.64), [0.32, 1.0]), 0.5);
        assert_eq!(normal(&wide, [0.32, 1.0]), 0.5);
        // A tiny item grows no further than the most, a huge one shrinks no
        // further than the least.
        assert_eq!(normal(&post(0.01), [0.32, 1.0]), MAX_SCALE);
        assert_eq!(normal(&post(10.0), [0.32, 1.0]), MIN_SCALE);
    }

    #[test]
    fn a_tall_item_shrinks_by_the_least_hundredth_that_fits() {
        // A 1 m post under 0.8 m shrinks to 0.8, no further.
        assert_eq!(shrink(&post(1.0), &UPRIGHT, Some(0.8), 1.0), 0.8);
        assert_eq!(shrink(&post(1.0), &UPRIGHT, Some(0.795), 1.0), 0.79);
        // It never grows past the box's scale, fits or not.
        assert_eq!(shrink(&post(1.0), &UPRIGHT, Some(0.8), 0.5), 0.5);
        assert_eq!(shrink(&post(1.0), &UPRIGHT, None, 1.2), 1.2);
        // Under too little it stops at the floor.
        assert_eq!(shrink(&post(1.0), &UPRIGHT, Some(0.1), 1.0), MIN_SCALE);
    }

    #[test]
    fn a_shield_keeps_its_own_shelf_pose_and_a_medallion_takes_the_tokens() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let pose =
            |i: &ItemName| given_pose(&tables.actor, &ActorPack::load(&romfs, i).unwrap()).unwrap();
        let shield = format!("{}{OWN_POSE}", item::WEAPON_SHIELD_DEKU);
        assert_eq!(pose(item::WEAPON_SHIELD_DEKU), shield);
        assert_eq!(pose(item::T_BOX_SHIELD_DEKU), shield);
        // The Light Medallion's own is the pause menu's, for all six.
        for medallion in [item::MEDAL_FIRE, item::MEDAL_LIGHT] {
            assert_eq!(pose(medallion), TOKEN_POSE.get());
        }
        let ocarina = own_pose(item::OCARINA_FAIRY);
        assert_eq!(pose(item::OCARINA_FAIRY), ocarina);
    }
}
