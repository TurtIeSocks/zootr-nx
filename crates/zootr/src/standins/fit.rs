//! How a stand-in stands where it replaces something: on a shop's shelf,
//! scaled to one size that fits under the one above, or where a placed
//! actor stood.

use anyhow::Result;
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::ActorPack;

use super::{GOODS, SPIN, TOKEN_POSE};
use crate::actors::{ANIMATIONS, ARCHIVE, Tables, model, own_pose, row, row_id};
use crate::heights::{self, Hull, Role, Turn, UPRIGHT};
use crate::known::{Name, actor, item};
use crate::notes;

/// How a shelf item stands at a slot: the pose it plays, whether it
/// spins, how far it rises, the turn its placement takes, its middle from
/// its origin once placed ([`Hull::middle`]), and the even scale its
/// placement takes ([`SHELF_BOX`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub pose: String,
    pub spin: bool,
    pub rise: f32,
    pub rotate: Option<[f32; 3]>,
    pub middle: [f32; 3],
    pub scale: f32,
}

/// The least a shelf item shrinks to. Nothing is expected to need it: a
/// test names any item that does.
pub(crate) const MIN_SCALE: f32 = 0.3;
/// The most a shelf item grows to.
pub(crate) const MAX_SCALE: f32 = 1.5;
/// How far a shelf item's lowest point hovers over the plank under it, so
/// the plank's front lip doesn't hide its bottom from the shop's camera.
/// The vanilla heart refill hovers 6.7 cm in the Kokiri Shop; live, 4 cm
/// still hid the Heart Container's tip and 7 cm showed it whole
/// (`research/shops.md`, 2026-12-06).
pub(crate) const HOVER: f32 = 0.07;
/// The box every shelf item is scaled to fit, the same in every shop: its
/// height and its width across the spin ([`Hull::size`]), in metres. As
/// tall as the seed and nut bundles, and no taller than the boss key grows
/// at [`MAX_SCALE`], so both keys come out one size. Biggoron's Sword
/// and the Hammer spin about one slot wide (`research/shops.md`, frames
/// of 0.26, 0.32 and 0.40 m by 0.8 and 1.0 m, 2026-12-06). A long model
/// ([`long`]) takes the width alone.
pub(crate) const SHELF_BOX: [f32; 2] = [0.32, 1.0];

/// How `item` stands in place of the shelf `goods`, at a slot turned by
/// `turn` with `gap` up to the shelf above. It plays its own shop pose if
/// a vanilla shop sells it in one, else the token's, and a model lying
/// flat there stands up in the Deku Shield's. A model with a lean pose
/// ([`lean_pose`]) leans first, as on the ground. Then it's scaled to
/// [`SHELF_BOX`], its width alone when it's [`long`], and shrunk further if its spin doesn't pass the gap
/// ([`shrink`]): every shelf item one size, in every shop (the
/// maintainer, 2026-12-06). Its lowest point then sits on the slot's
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
    // Over a plank it hovers, which leaves that much less room above.
    let hover = plank.map_or(0.0, |_| HOVER);
    let anchor = seat(tables, goods, turn, plank)? + hover;
    let gap = gap.map(|g| g - hover);
    let hull = |pose: &str| -> Result<Hull> {
        heights::shown(goods, item, Role::Shelf, Some(pose))?.hull(&tables.actor, &item.name)
    };
    let pose = match lean_pose(&tables.actor, &item.name, true)? {
        Some(lean) => lean,
        None => standing(
            tables,
            goods,
            item,
            vanilla_pose(&tables.actor, &item.name)?,
        )?,
    };
    let shown = hull(&pose)?;
    let [height, width] = SHELF_BOX;
    let height = if long(&tables.actor, &item.name)? {
        f32::INFINITY
    } else {
        height
    };
    let scale = shrink(&shown, &place, gap, normal(&shown, [height, width]));
    let shown = shown.scaled(scale);
    Ok(Fit {
        pose,
        spin: true,
        rise: anchor - shown.lo(&place),
        rotate: None,
        middle: shown.middle(&place, true),
        scale,
    })
}

/// Whether `item` is a long model standing aslant on a shelf: one of
/// [`LEANERS`] or [`SHELF_OWN`]. Its height there is its length aslant,
/// so the box's height would size it by that: the Hammer, 0.72 m tall in
/// its pose, came out comically small beside the Kakariko Bazaar's goods
/// (the maintainer, 2026-12-06). Its width bounds it. [`SHELF_LEANERS`]
/// aren't long: by width alone the Mirror Shield and the Light Arrows
/// grew to about 0.58 m tall.
fn long(actor: &BymlDoc, item: &str) -> Result<bool> {
    Ok(lean_pose(actor, item, false)?.is_some() || shelf_own(actor, item)?)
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

/// `pose`, or the Deku Shield's when `pose` is the token's and `item`
/// lies flat in it on the shelf of `goods`: the pose that stands it up.
fn standing(tables: &Tables, goods: &ActorPack, item: &ActorPack, pose: String) -> Result<String> {
    let shown = heights::shown(goods, item, Role::Shelf, Some(&pose))?;
    let flat = pose == **TOKEN_POSE && shown.hull(&tables.actor, &item.name)?.flat();
    Ok(if flat { stand_pose() } else { pose })
}

/// The pose a stand-in off the shelf plays beside the spin, built on
/// `template`: its lean pose ([`lean_pose`]), a song its medallion's
/// ([`notes::pose`]), an ocarina its own ([`crate::held::pose`]),
/// else the first other archive `item` plays there, else the token's. It
/// lies as that pose leaves it, spinning about up: a tipped spin would
/// tumble (the maintainer, 2026-11-28).
pub fn rest_pose(actor: &BymlDoc, template: &ActorPack, item: &ActorPack) -> Result<String> {
    if let Some(lean) = lean_pose(actor, &item.name, false)? {
        return Ok(lean);
    }
    // The song's own pack names no animations: its medallion's are lent
    // at write time, so the token's would lay it flat.
    if notes::note(&item.name).is_some() {
        return Ok(notes::pose());
    }
    if let Some(own) = crate::held::pose(actor, &item.name)? {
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
const LEANERS: [&Name; 3] = [
    actor::WEAPON_SWORD_MASTER,
    actor::WEAPON_RANGE_BOW,
    actor::WEAPON_SWORD_KOKIRI,
];

/// The models that lean so on a shelf alone. Once they stood still there,
/// tipped across the slot. Tipped so, about 83°, the Light Arrows took no
/// cursor in the Kokiri Shop: moving onto them left it on the item
/// before. Off the shelf they spin standing, as they always have.
const SHELF_LEANERS: [&Name; 2] = [item::ARROW_LIGHT, actor::WEAPON_SHIELD_MIRROR];

/// Biggoron's Sword's pose when `item`'s model is one of [`LEANERS`], or
/// on a `shelf` one of [`SHELF_LEANERS`]. An item the seed makes has no
/// row until it's written, and none of them leans.
pub fn lean_pose(actor: &BymlDoc, item: &str, shelf: bool) -> Result<Option<String>> {
    if row(actor, item).is_err() {
        return Ok(None);
    }
    let shelved = SHELF_LEANERS.iter().filter(|_| shelf);
    let leans =
        model(actor, item)?.is_some_and(|m| LEANERS.iter().chain(shelved).any(|l| m == l.get()));
    Ok(leans.then(|| own_pose(actor::WEAPON_SWORD_BIGGORON)))
}

/// Where a shelf item's lowest point goes, over its slot: on the plank
/// under it, else, on a shelf with no collision, where the goods' lowest
/// point was.
pub(crate) fn seat(
    tables: &Tables,
    goods: &ActorPack,
    turn: [f32; 3],
    plank: Option<f32>,
) -> Result<f32> {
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
pub(crate) fn placed_rise(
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
/// model lying flat in the token's pose plays instead.
pub fn stand_pose() -> String {
    own_pose(actor::WEAPON_SHIELD_DEKU)
}

/// The models that play their own pose on a shelf, as on the ground,
/// though no vanilla shop sells them in it. The token's laid the Hammer
/// flat, its head face-on to the player; its own stands it angled (the
/// maintainer, 2026-12-06).
const SHELF_OWN: [&Name; 1] = [item::HAMMER];

/// Whether `item`'s model is one of [`SHELF_OWN`].
fn shelf_own(actor: &BymlDoc, item: &str) -> Result<bool> {
    Ok(model(actor, item)?.is_some_and(|m| SHELF_OWN.iter().any(|o| m == o.get())))
}

/// The pose `item` plays before any flat model stands up: its own if a
/// vanilla shop sells it in one or it's one of [`SHELF_OWN`], else the
/// token's.
pub fn vanilla_pose(actor: &BymlDoc, item: &str) -> Result<String> {
    let Some(model) = model(actor, item)? else {
        return Ok(TOKEN_POSE.to_string());
    };
    let own = own_pose(&model);
    if shelf_own(actor, item)? {
        return Ok(own);
    }
    for row in actor.root.as_array()? {
        if !row_id(row).starts_with(GOODS) {
            continue;
        }
        let Some(Byml::Array(archives)) = row.as_map()?.get(ANIMATIONS.get()) else {
            continue;
        };
        let named =
            |a: &Byml| (a.as_map().ok()?.get(ARCHIVE.get())?.as_string().ok()).map(|n| *n == own);
        if archives.iter().any(|a| named(a) == Some(true)) {
            return Ok(own);
        }
    }
    Ok(TOKEN_POSE.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::OWN_POSE;
    use crate::game::dev_dump;
    use crate::known::item;
    use ounce_romfs::Romfs;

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

    /// At each shop slot, named, its turn and gap, and how each of `items`
    /// fits there, with its hull in the pose it plays, unscaled.
    type AtSlot = (String, Turn, Option<f32>, Vec<(Fit, Hull)>);

    fn at_every_slot(romfs: &Romfs, items: &[ActorPack]) -> Vec<AtSlot> {
        let tables = Tables::load(romfs).unwrap();
        let slots = crate::shops::slots(romfs).unwrap();
        let gaps = crate::shops::gaps(romfs, &tables, &slots).unwrap();
        (slots.iter())
            .map(|slot| {
                let goods = ActorPack::load(romfs, &slot.goods).unwrap();
                let (turn, gap) = (slot.rotate.unwrap_or_default(), gaps.get(&slot.hash()));
                let plank = heights::plank(slot.hash());
                let fits = (items.iter())
                    .map(|pack| {
                        let fit = fit(&tables, &goods, pack, turn, gap.copied(), plank).unwrap();
                        let shown = heights::shown(&goods, pack, Role::Shelf, Some(&fit.pose));
                        let hull = shown.unwrap().hull(&tables.actor, &pack.name).unwrap();
                        (fit, hull)
                    })
                    .collect();
                let name = format!("{} {}", slot.shop, slot.number);
                (name, heights::euler(turn), gap.copied(), fits)
            })
            .collect()
    }

    fn packs(romfs: &Romfs, names: &[&Name]) -> Vec<ActorPack> {
        (names.iter())
            .map(|n| ActorPack::load(romfs, n).unwrap())
            .collect()
    }

    /// Every pool item spins on every shelf slot inside the box (a
    /// [`long`] one inside its width), under the shelf above, and never
    /// below the floor. A key copy measures as its key (`key_tints`' tests).
    #[test]
    fn every_shelf_item_spins_in_the_box_under_the_shelf_above() {
        let Some(romfs) = dev_dump() else { return };
        let mut items: Vec<String> = (crate::roster::all(&romfs).unwrap().into_iter())
            .map(|c| c.item)
            .collect();
        items.sort();
        items.dedup();
        let packs: Vec<ActorPack> = (items.iter())
            .map(|i| ActorPack::load(&romfs, i).unwrap())
            .collect();
        let tables = Tables::load(&romfs).unwrap();
        let mut wrong = Vec::new();
        for (slot, turn, gap, fits) in at_every_slot(&romfs, &packs) {
            for (pack, (fit, hull)) in packs.iter().zip(fits) {
                let shown = hull.scaled(fit.scale);
                let (h, w) = shown.size();
                let tall = long(&tables.actor, &pack.name).unwrap() || h <= SHELF_BOX[0] + 0.01;
                let boxed = tall && w <= SHELF_BOX[1] + 0.01;
                let under = gap.is_none_or(|g| heights::fits(&shown, &turn, g));
                if !(fit.spin && fit.rotate.is_none() && under && boxed && fit.scale >= MIN_SCALE) {
                    wrong.push(format!("{slot} {}: {h:.3}x{w:.3} {fit:?}", pack.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The maintainer's playtest (2026-12-06): the Heart Container and a
    /// silver rupee read far too big, and the small key larger than the
    /// boss key. Each ends as tall as the box, the keys alike.
    #[test]
    fn the_big_items_shrink_and_the_two_keys_come_out_one_size() {
        let Some(romfs) = dev_dump() else { return };
        let items = [
            actor::OBJ_HEART_CONTAINER,
            actor::OBJ_RUPEE_SILVER,
            actor::OBJ_DUNGEON_SMALL_KEY,
            item::DUNGEON_BOSS_KEY,
        ];
        for (slot, _, _, fits) in at_every_slot(&romfs, &packs(&romfs, &items)) {
            let heights: Vec<f32> = (fits.iter())
                .map(|(fit, hull)| hull.scaled(fit.scale).size().0)
                .collect();
            let [heart, rupee, small, boss] = heights[..] else {
                unreachable!()
            };
            for (name, h) in [("heart", heart), ("rupee", rupee)] {
                assert!((h - SHELF_BOX[0]).abs() < 0.01, "{slot} {name}: {h}");
            }
            assert!(
                (small - boss).abs() / boss < 0.03,
                "{slot}: {small} vs {boss}"
            );
        }
    }

    /// Biggoron's Sword and the Megaton Hammer, which the maintainer asked
    /// after (2026-12-06), are scaled like everything else: neither is left
    /// at its own size.
    #[test]
    fn biggorons_sword_and_the_hammer_shrink_to_the_box() {
        let Some(romfs) = dev_dump() else { return };
        let items = [item::SWORD_BIGGORON, item::HAMMER];
        for (slot, _, _, fits) in at_every_slot(&romfs, &packs(&romfs, &items)) {
            for ((fit, _), name) in fits.iter().zip(items) {
                assert!(fit.scale < 1.0, "{slot} {name}: {}", fit.scale);
            }
        }
    }

    /// The Hammer, sized by its height aslant, read comically small beside
    /// the Kakariko Bazaar's goods (the maintainer, 2026-12-06). Its width
    /// sizes it, about one slot wide on every shelf, as Biggoron's Sword.
    #[test]
    fn the_hammer_spins_as_wide_as_the_box() {
        let Some(romfs) = dev_dump() else { return };
        let items = [item::HAMMER, item::SWORD_BIGGORON];
        for (slot, _, _, fits) in at_every_slot(&romfs, &packs(&romfs, &items)) {
            for ((fit, hull), name) in fits.iter().zip(items) {
                let width = hull.scaled(fit.scale).size().1;
                assert!(width > SHELF_BOX[1] - 0.02, "{slot} {name}: {width}");
            }
        }
    }

    /// The plank's front lip hid the Heart Container's bottom from the
    /// shop's camera (the maintainer, 2026-12-06). On every slot with a
    /// plank, a stand-in's lowest point now hovers [`HOVER`] over it.
    #[test]
    fn a_stand_in_hovers_over_its_plank() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let slots = crate::shops::slots(&romfs).unwrap();
        let gaps = crate::shops::gaps(&romfs, &tables, &slots).unwrap();
        let heart = ActorPack::load(&romfs, actor::OBJ_HEART_CONTAINER).unwrap();
        for slot in &slots {
            let Some(plank) = heights::plank(slot.hash()) else {
                continue;
            };
            let goods = ActorPack::load(&romfs, &slot.goods).unwrap();
            let turn = slot.rotate.unwrap_or_default();
            let gap = gaps.get(&slot.hash()).copied();
            let fit = fit(&tables, &goods, &heart, turn, gap, Some(plank)).unwrap();
            let shown = heights::shown(&goods, &heart, Role::Shelf, Some(&fit.pose)).unwrap();
            let hull = shown.hull(&tables.actor, &heart.name).unwrap();
            let lowest = fit.rise + hull.scaled(fit.scale).lo(&heights::euler(turn));
            let over = lowest - plank;
            assert!(
                (over - HOVER).abs() < 1e-4,
                "{} {}: {over}",
                slot.shop,
                slot.number
            );
        }
    }

    /// The Hammer lay flat in the token's pose, its head face-on to the
    /// player (main too, 2026-12-06). It stands angled in its own, which
    /// it plays on the ground, on every shelf.
    #[test]
    fn the_hammer_stands_angled_in_its_own_pose_on_every_shelf() {
        let Some(romfs) = dev_dump() else { return };
        let own = format!("{}{OWN_POSE}", item::HAMMER);
        let hammer = packs(&romfs, &[item::HAMMER]);
        for (slot, _, _, fits) in at_every_slot(&romfs, &hammer) {
            assert_eq!(fits[0].0.pose, own, "{slot}");
        }
    }

    #[test]
    fn a_shield_keeps_its_own_shelf_pose_and_a_medallion_takes_the_tokens() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let pose = |i: &Name| vanilla_pose(&tables.actor, i).unwrap();
        let shield = format!("{}{OWN_POSE}", actor::WEAPON_SHIELD_DEKU);
        assert_eq!(pose(actor::WEAPON_SHIELD_DEKU), shield);
        assert_eq!(pose(actor::T_BOX_SHIELD_DEKU), shield);
        assert_eq!(pose(item::MEDAL_FIRE), TOKEN_POSE.get());
    }

    #[test]
    fn a_song_off_the_shelf_stands_up_in_its_medallions_pose() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let song = ActorPack::load(&romfs, item::MELODY_WATER_SERENADE).unwrap();
        for template in crate::pickups::TEMPLATES {
            let template = ActorPack::load(&romfs, template).unwrap();
            let pose = rest_pose(&tables.actor, &template, &song).unwrap();
            assert_eq!(pose, notes::pose(), "on {}", template.name);
        }
    }

    /// An ocarina a holder drops tilts in its own pose, as in a chest's
    /// get: its pack names no animations, so it played the template's,
    /// and lay flat on the ground and in its get (#912).
    #[test]
    fn an_ocarina_off_the_shelf_tilts_in_its_own_pose() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        for name in [item::OCARINA_FAIRY, item::OCARINA_TIME] {
            let ocarina = ActorPack::load(&romfs, name).unwrap();
            let own = own_pose(&model(&tables.actor, name).unwrap().unwrap());
            for template in crate::pickups::TEMPLATES {
                let template = ActorPack::load(&romfs, template).unwrap();
                let pose = rest_pose(&tables.actor, &template, &ocarina).unwrap();
                assert_eq!(pose, own, "{name} on {}", template.name);
            }
        }
    }

    #[test]
    fn the_swords_and_the_bow_lean_in_biggorons_pose_and_spin() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let lean = |i: &Name| lean_pose(&tables.actor, i, false).unwrap();
        let biggoron = Some(own_pose(actor::WEAPON_SWORD_BIGGORON));
        assert_eq!(lean(actor::WEAPON_SWORD_MASTER), biggoron);
        assert_eq!(lean(item::RANGE_BOW), biggoron);
        assert_eq!(lean(item::MEDAL_FIRE), None);
        // Each spins leaned on every shelf, as on the ground: the Kokiri
        // Sword too, short enough to stand and spin straight up, which
        // read wrong (the maintainer, 2026-12-06).
        let slots = crate::shops::slots(&romfs).unwrap();
        let gaps = crate::shops::gaps(&romfs, &tables, &slots).unwrap();
        let swords = [
            actor::WEAPON_SWORD_MASTER,
            item::RANGE_BOW,
            actor::WEAPON_SWORD_KOKIRI,
        ];
        for slot in &slots {
            let goods = ActorPack::load(&romfs, &slot.goods).unwrap();
            for name in swords {
                let pack = ActorPack::load(&romfs, name).unwrap();
                let (turn, gap) = (slot.rotate.unwrap_or_default(), gaps.get(&slot.hash()));
                let plank = heights::plank(slot.hash());
                let fit = fit(&tables, &goods, &pack, turn, gap.copied(), plank).unwrap();
                assert_eq!(
                    (&fit.pose, fit.spin, fit.rotate),
                    (biggoron.as_ref().unwrap(), true, None),
                    "{name} at {} {}",
                    slot.shop,
                    slot.number
                );
            }
        }
    }

    #[test]
    fn the_kokiri_sword_leans_off_the_shelf_as_the_master_sword_does() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let lean = own_pose(actor::WEAPON_SWORD_BIGGORON);
        let swords = [actor::WEAPON_SWORD_KOKIRI, actor::WEAPON_SWORD_MASTER]
            .map(|s| ActorPack::load(&romfs, s).unwrap());
        for template in crate::pickups::TEMPLATES {
            let template = ActorPack::load(&romfs, template).unwrap();
            // Its height against its length in the token's pose, where it
            // lies along its own Z.
            let aslant = |sword: &ActorPack| {
                let pose = rest_pose(&tables.actor, &template, sword).unwrap();
                assert_eq!(pose, lean, "{} on {}", sword.name, template.name);
                let hull = |pose: &str| {
                    let shown = heights::shown(&template, sword, Role::Rest, Some(pose));
                    shown.unwrap().hull(&tables.actor, &sword.name).unwrap()
                };
                hull(&pose).reach(1) / hull(TOKEN_POSE).reach(2)
            };
            // The bottle's pose stood it on end (1.0), its own rolled it
            // aslant on the ground (#912).
            let [kokiri, master] = swords.each_ref().map(aslant);
            assert!((kokiri - master).abs() < 0.05, "on {}", template.name);
        }
    }

    #[test]
    fn the_light_arrows_and_mirror_shield_lean_and_spin_on_every_shelf_alone() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let biggoron = own_pose(actor::WEAPON_SWORD_BIGGORON);
        let shelved = [item::ARROW_LIGHT, item::SHIELD_MIRROR];
        for name in shelved {
            assert_eq!(
                lean_pose(&tables.actor, name, true).unwrap(),
                Some(biggoron.clone())
            );
            assert_eq!(lean_pose(&tables.actor, name, false).unwrap(), None);
        }
        // None holds still on a shelf, where a tip took the cursor away.
        let slots = crate::shops::slots(&romfs).unwrap();
        let gaps = crate::shops::gaps(&romfs, &tables, &slots).unwrap();
        for slot in &slots {
            let goods = ActorPack::load(&romfs, &slot.goods).unwrap();
            for name in shelved {
                let pack = ActorPack::load(&romfs, name).unwrap();
                let (turn, gap) = (slot.rotate.unwrap_or_default(), gaps.get(&slot.hash()));
                let plank = heights::plank(slot.hash());
                let fit = fit(&tables, &goods, &pack, turn, gap.copied(), plank).unwrap();
                assert!(
                    fit.spin && fit.rotate.is_none(),
                    "{name} at {} {}",
                    slot.shop,
                    slot.number
                );
            }
        }
    }
}
