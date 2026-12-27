//! How a stand-in stands where it replaces something: on a shop's shelf,
//! scaled to one size that fits under the one above, or where a placed
//! actor stood.

use anyhow::Result;
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields};
use ounce_romfs::ActorPack;

use super::{SPIN, TOKEN_POSE};
use crate::actors::{ANIMATIONS, ARCHIVE, Tables, model, own_pose, row};
use crate::heights::{self, Hull, Role, Turn, UPRIGHT};
use crate::known::{ItemName, item};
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
/// ([`long`]) takes the width alone.
pub const SHELF_BOX: [f32; 2] = [0.32, 1.0];
/// The tallest an item its pose tilts stands ([`tilted`]), in metres: as
/// the vanilla sticks, bombs, arrows and shields.
pub const TILTED_HEIGHT: f32 = 0.5;

/// How `item` stands in place of the shelf `goods`, at a slot turned by
/// `turn` with `gap` up to the shelf above. It plays the pose the game
/// gives it, else the token's ([`vanilla_pose`]), and a model lying flat
/// there stands up ([`standing`]). A model with a lean pose
/// ([`lean_pose`]) leans first, as on the ground. Then it's scaled to
/// [`SHELF_BOX`], its width alone when it's [`long`], taller where its
/// pose tilts it ([`tilted`]), and shrunk further if its spin doesn't
/// pass the gap ([`shrink`]): every shelf item one size, in every shop
/// (the maintainer, 2026-12-06). Its lowest point then sits on the slot's
/// seat, [`HOVER`] over it where that's a plank.
pub fn fit(
    tables: &Tables,
    goods: &ActorPack,
    item: &ActorPack,
    turn: [f32; 3],
    gap: Option<f32>,
    plank: Option<f32>,
) -> Result<Fit> {
    let place = heights::euler(turn);
    let name = &ItemName::of(&item.name);
    // Over a plank it hovers, which leaves that much less room above.
    let hover = plank.map_or(0.0, |_| HOVER);
    let anchor = seat(tables, goods, turn, plank)? + hover;
    let gap = gap.map(|g| g - hover);
    let hull = |pose: &str| -> Result<Hull> {
        heights::shown(goods, item, Role::Shelf, Some(pose))?.hull(&tables.actor, &item.name)
    };
    let lean = lean_pose(&tables.actor, name, true)?;
    let leans = lean.is_some();
    let pose = match lean {
        Some(lean) => lean,
        None => standing(tables, goods, item, vanilla_pose(&tables.actor, name)?)?,
    };
    let shown = hull(&pose)?;
    let size = if long(&tables.actor, name)? {
        normal(&shown, [f32::INFINITY, SHELF_BOX[1]])
    } else if leans {
        normal(&shown, SHELF_BOX)
    } else {
        normal(&shown, SHELF_BOX).max(tilted(&hull(TOKEN_POSE)?, &shown))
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
/// up to [`TILTED_HEIGHT`], once its pose tilts it as `shown`. Its height
/// there is its length aslant: sized by that, the Hookshot came out half
/// as big as it lay (the maintainer, 2026-12-27). A pose that also grows
/// the model gives that back, and a model lying flat only stands up.
fn tilted(modelled: &Hull, shown: &Hull) -> f32 {
    if modelled.flat() {
        return 0.0;
    }
    let grown = (shown.radius() / modelled.radius()).max(1.0);
    let kept = normal(modelled, SHELF_BOX) / grown;
    kept.min(normal(shown, [TILTED_HEIGHT, SHELF_BOX[1]]))
}

/// Whether `item` is a long model standing aslant on a shelf: one of
/// [`LEANERS`] or [`SPANNERS`]. Its height there is its length aslant,
/// so the box's height would size it by that: the Hammer, 0.72 m tall in
/// its pose, came out comically small beside the Kakariko Bazaar's goods
/// (the maintainer, 2026-12-06). Its width bounds it. [`SHELF_LEANERS`]
/// aren't long: by width alone the Mirror Shield and the Light Arrows
/// grew to about 0.58 m tall.
pub fn long(actor: &BymlDoc, item: &ItemName) -> Result<bool> {
    let spans = model(actor, item)?.is_some_and(|m| SPANNERS.iter().any(|s| m == s.get()));
    Ok(spans || lean_pose(actor, item, false)?.is_some())
}

/// The models sized by their width as the leaners are, though the pose
/// that tips them is their own.
const SPANNERS: [&ItemName; 1] = [item::HAMMER];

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

/// `pose`, or the Deku Shield's, which stands it up, when `item` was
/// modelled lying flat and `pose` leaves it so on the shelf of `goods`.
fn standing(tables: &Tables, goods: &ActorPack, item: &ActorPack, pose: String) -> Result<String> {
    let flat = |pose: &str| -> Result<bool> {
        let shown = heights::shown(goods, item, Role::Shelf, Some(pose))?;
        Ok(shown.hull(&tables.actor, &item.name)?.flat())
    };
    let lies = flat(TOKEN_POSE)? && flat(&pose)?;
    Ok(if lies { stand_pose() } else { pose })
}

/// The pose a stand-in off the shelf plays beside the spin, built on
/// `template`: its lean pose ([`lean_pose`]), a song its medallion's
/// ([`notes::pose`]), an ocarina its own ([`crate::held::pose`]),
/// else the first other archive `item` plays there, else the token's. It
/// lies as that pose leaves it, spinning about up: a tipped spin would
/// tumble (the maintainer, 2026-11-28).
pub fn rest_pose(actor: &BymlDoc, template: &ActorPack, item: &ActorPack) -> Result<String> {
    let name = &ItemName::of(&item.name);
    if let Some(lean) = lean_pose(actor, name, false)? {
        return Ok(lean);
    }
    // The song's own pack names no animations: its medallion's are lent
    // at write time, so the token's would lay it flat.
    if notes::note(name).is_some() {
        return Ok(notes::pose());
    }
    if let Some(own) = crate::held::pose(actor, name)? {
        return Ok(own);
    }
    let played = heights::shown(template, item, Role::Rest, None)?.archives;
    Ok((played.into_iter())
        .find(|a| *a != **SPIN)
        .unwrap_or_else(|| TOKEN_POSE.to_string()))
}

/// The long models that lean in Biggoron's Sword's pose, which tips the
/// bone under the root, so the spin, which turns the root, stays about up
/// and fits under the shelf above. The Master Sword has no poses and the
/// bow's own stand it up. The Kokiri Sword's own rolls it aslant on the
/// ground, and standing straight up read wrong beside the Master Sword's
/// lean (the maintainer, 2026-12-06, #912). A lean in the placement's turn
/// instead makes the spin tumble (the maintainer, 2026-11-28). The pose
/// scales the model to 0.8 on its stand-in, as Biggoron's Sword always
/// shows.
const LEANERS: [&ItemName; 3] = [
    item::WEAPON_SWORD_MASTER,
    item::WEAPON_RANGE_BOW,
    item::WEAPON_SWORD_KOKIRI,
];

/// The models that lean so on a shelf alone. Once they stood still there,
/// tipped across the slot. Tipped so, about 83°, the Light Arrows took no
/// cursor in the Kokiri Shop: moving onto them left it on the item
/// before. Off the shelf they spin standing, as they always have.
const SHELF_LEANERS: [&ItemName; 2] = [item::ARROW_LIGHT, item::WEAPON_SHIELD_MIRROR];

/// Biggoron's Sword's pose when `item`'s model is one of [`LEANERS`], or
/// on a `shelf` one of [`SHELF_LEANERS`]. An item the seed makes has no
/// row until it's written, and none of them leans.
pub fn lean_pose(actor: &BymlDoc, item: &ItemName, shelf: bool) -> Result<Option<String>> {
    if row(actor, item).is_err() {
        return Ok(None);
    }
    let shelved = SHELF_LEANERS.iter().filter(|_| shelf);
    let leans =
        model(actor, item)?.is_some_and(|m| LEANERS.iter().chain(shelved).any(|l| m == l.get()));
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

/// The Deku Shield's shelf pose, which stands a flat model up: what a
/// model lying flat in its pose plays instead.
pub fn stand_pose() -> String {
    own_pose(item::WEAPON_SHIELD_DEKU)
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

/// The pose `item` plays before any flat model stands up: the one the game
/// gives it, else the token's, which leaves it as it was modelled. The
/// game's is its model's own where any actor plays one, so a chest's form
/// takes it too and a painted copy (a key ring) its host's, else the one
/// its own row names: a potion plays the empty bottle's, an Ice Arrow the
/// Fire Arrow's. A song's row shows a rupee, which it never does.
pub fn vanilla_pose(actor: &BymlDoc, item: &ItemName) -> Result<String> {
    let token = || TOKEN_POSE.to_string();
    let Some(model) = model(actor, item)?.filter(|_| notes::note(item).is_none()) else {
        return Ok(token());
    };
    let own = own_pose(measured_as(&model).map_or(&model, |host| host.get()));
    for row in actor.root.as_array()? {
        if poses(row.as_map()?).any(|a| a == own) {
            return Ok(own);
        }
    }
    Ok((poses(&row(actor, item)?).next()).map_or_else(token, |a| a.to_string()))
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
        let pose = |i: &ItemName| vanilla_pose(&tables.actor, i).unwrap();
        let shield = format!("{}{OWN_POSE}", item::WEAPON_SHIELD_DEKU);
        assert_eq!(pose(item::WEAPON_SHIELD_DEKU), shield);
        assert_eq!(pose(item::T_BOX_SHIELD_DEKU), shield);
        assert_eq!(pose(item::MEDAL_FIRE), TOKEN_POSE.get());
    }
}
