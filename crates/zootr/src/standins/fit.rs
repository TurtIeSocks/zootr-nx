//! How a stand-in stands where it replaces something: on a shop's shelf,
//! tipped to fit under the one above, or where a placed actor stood.

use anyhow::Result;
use ounce_formats::{ActorPack, Byml, BymlDoc};

use std::f32::consts::FRAC_PI_2;

use super::{ANIMATIONS, ARCHIVE, GOODS, SPIN, TOKEN_POSE, Tables, model, own_pose, row_id};
use crate::heights::{self, Hull, Role, Turn, UPRIGHT};
use crate::known::{Name, actor, item};
use crate::medallions;

/// How a shelf item stands at a slot: the pose it plays, whether it
/// spins, how far it rises, the turn its placement takes, and its middle
/// from its origin once placed ([`Hull::middle`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub pose: String,
    pub spin: bool,
    pub rise: f32,
    pub rotate: Option<[f32; 3]>,
    pub middle: [f32; 3],
}

/// How `item` stands in place of the shelf `goods`, at a slot turned by
/// `turn` with `gap` up to the shelf above. It plays its own shop pose if
/// a vanilla shop sells it in one, else the token's, and a model lying
/// flat there stands up in the Deku Shield's. When standing, its spin's
/// sweep passes the gap ([`heights::fits`]), it spins in its lean pose
/// ([`lean_pose`]) if that fits. Else it holds still, tipped across the
/// slot facing the customer till it fits ([`diagonal`]): a spin about a
/// tipped placement tumbles (the maintainer, 2026-11-28). Its lowest
/// point then sits on the slot's seat.
pub fn fit(
    tables: &Tables,
    goods: &ActorPack,
    item: &ActorPack,
    turn: [f32; 3],
    gap: Option<f32>,
    plank: Option<f32>,
) -> Result<Fit> {
    let place = heights::euler(turn);
    let anchor = seat(tables, goods, turn, plank)?;
    let hull = |pose: &str| -> Result<Hull> {
        heights::shown(goods, item, Role::Shelf, Some(pose))?.hull(&tables.actor, &item.name)
    };
    let vanilla = vanilla_pose(&tables.actor, &item.name)?;
    let upright = standing(tables, goods, item, vanilla.clone())?;
    let spinning = |pose: String| -> Result<Option<Fit>> {
        let shown = hull(&pose)?;
        let fits = gap.is_none_or(|gap| heights::fits(&shown, &place, gap));
        Ok(fits.then(|| Fit {
            rise: anchor - shown.lo(&place),
            pose,
            spin: true,
            rotate: None,
            middle: shown.middle(&place, true),
        }))
    };
    if let Some(fit) = spinning(upright.clone())? {
        return Ok(fit);
    }
    if let Some(lean) = lean_pose(&tables.actor, &item.name, true)?
        && let Some(fit) = spinning(lean)?
    {
        return Ok(fit);
    }
    let gap = gap.expect("with no gap, the upright pose fits");
    // A flat model stands up on its own long side, its face to the
    // customer, rather than in the stand pose's lean back.
    let (pose, base) = match upright == vanilla {
        true => (upright, UPRIGHT),
        false => (vanilla, heights::euler([-FRAC_PI_2, 0.0, 0.0])),
    };
    let shown = hull(&pose)?;
    let tipped = diagonal(&shown, &place, &base, gap);
    Ok(Fit {
        pose,
        spin: false,
        rise: anchor - shown.lo(&tipped),
        rotate: (tipped != place).then(|| heights::angles(&tipped)),
        middle: shown.middle(&tipped, false),
    })
}

/// `place` after `base`, tipped about the slot's facing axis (its +Z,
/// toward the customer) by the least whole degree that brings `item`,
/// held still, under `gap`. Lying along the shelf when nothing less does.
fn diagonal(item: &Hull, place: &Turn, base: &Turn, gap: f32) -> Turn {
    let tip = |deg: u16| {
        let roll = heights::euler([0.0, 0.0, f32::from(deg).to_radians()]);
        heights::times(place, &heights::times(&roll, base))
    };
    let height = |turn: &Turn| {
        let (lo, hi) = item.span(turn);
        hi - lo
    };
    (0..=90)
        .map(tip)
        .find(|turn| height(turn) <= gap)
        .unwrap_or_else(|| tip(90))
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
/// ([`medallions::pose`]), else the first other archive `item` plays
/// there, else the token's. It lies as that pose leaves it,
/// spinning about up: a tipped spin would tumble (the maintainer,
/// 2026-11-28).
pub fn rest_pose(actor: &BymlDoc, template: &ActorPack, item: &ActorPack) -> Result<String> {
    if let Some(lean) = lean_pose(actor, &item.name, false)? {
        return Ok(lean);
    }
    // The song's own pack names no animations: its medallion's are lent
    // at write time, so the token's would lay it flat.
    if medallions::medallion(&item.name).is_some() {
        return Ok(medallions::pose());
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

/// The models that lean so on a shelf alone, where they'd otherwise stand
/// still, tipped across the slot. Tipped so, about 83°, the Light Arrows
/// took no cursor in the Kokiri Shop: moving onto them left it on the
/// item before. Off the shelf they spin standing, as they always have.
const SHELF_LEANERS: [&Name; 2] = [item::ARROW_LIGHT, actor::WEAPON_SHIELD_MIRROR];

/// Biggoron's Sword's pose when `item`'s model is one of [`LEANERS`], or
/// on a `shelf` one of [`SHELF_LEANERS`].
pub fn lean_pose(actor: &BymlDoc, item: &str, shelf: bool) -> Result<Option<String>> {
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
/// lowest point meets theirs. A placement's turn here is a yaw, which
/// moves neither.
pub(crate) fn placed_rise(
    tables: &Tables,
    goods: &ActorPack,
    template: &ActorPack,
    item: &ActorPack,
    pose: Option<&str>,
) -> Result<f32> {
    let at_rest = |template: &ActorPack, item: &ActorPack, pose| -> Result<Hull> {
        heights::shown(template, item, Role::Rest, pose)?.hull(&tables.actor, &item.name)
    };
    Ok(heights::rise(
        &at_rest(goods, goods, None)?,
        &at_rest(template, item, pose)?,
        &UPRIGHT,
    ))
}

/// The Deku Shield's shelf pose, which stands a flat model up: what a
/// model lying flat in the token's pose plays instead.
pub fn stand_pose() -> String {
    own_pose(actor::WEAPON_SHIELD_DEKU)
}

/// The pose `item` plays before any flat model stands up: its own if a
/// vanilla shop sells it in one, else the token's.
pub fn vanilla_pose(actor: &BymlDoc, item: &str) -> Result<String> {
    let Some(model) = model(actor, item)? else {
        return Ok(TOKEN_POSE.to_string());
    };
    let own = own_pose(&model);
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
    use crate::game::dev_dump;
    use crate::known::item;
    use crate::standins::OWN_POSE;

    #[test]
    fn a_tall_item_tips_across_its_slot_by_the_least_that_fits() {
        let post = Hull::posed(
            heights::Kind::Mesh,
            &[[0.0; 3], [0.0, 1.0, 0.0]],
            &[heights::IDENTITY],
        );
        let height = |turn: &Turn| {
            let (lo, hi) = post.span(turn);
            hi - lo
        };
        // Short enough, it stays upright.
        assert_eq!(diagonal(&post, &UPRIGHT, &UPRIGHT, 1.0), UPRIGHT);
        // A 1 m post under 0.8 m tips about the facing axis alone, to
        // about 37°, a degree past which would already fit.
        let tipped = diagonal(&post, &UPRIGHT, &UPRIGHT, 0.8);
        assert!(height(&tipped) <= 0.8 && height(&tipped) > 0.78);
        assert_eq!(tipped[2], [0.0, 0.0, 1.0]);
        // Under nothing it lies along the shelf.
        assert!(height(&diagonal(&post, &UPRIGHT, &UPRIGHT, 0.0)) < 1e-6);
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
            assert_eq!(pose, medallions::pose(), "on {}", template.name);
        }
    }

    #[test]
    fn the_master_sword_and_the_bow_lean_in_biggorons_pose_and_spin() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let lean = |i: &Name| lean_pose(&tables.actor, i, false).unwrap();
        let biggoron = Some(own_pose(actor::WEAPON_SWORD_BIGGORON));
        assert_eq!(lean(actor::WEAPON_SWORD_MASTER), biggoron);
        assert_eq!(lean(item::RANGE_BOW), biggoron);
        assert_eq!(lean(item::MEDAL_FIRE), None);
        // Too tall to spin standing, each spins leaned on every shelf.
        let slots = crate::shops::slots(&romfs).unwrap();
        let gaps = crate::shops::gaps(&romfs, &tables, &slots).unwrap();
        for slot in &slots {
            let goods = ActorPack::load(&romfs, &slot.goods).unwrap();
            for name in [actor::WEAPON_SWORD_MASTER, item::RANGE_BOW] {
                let pack = ActorPack::load(&romfs, name).unwrap();
                let (turn, gap) = (slot.rotate.unwrap_or_default(), gaps.get(&slot.hash()));
                let plank = heights::plank(slot.hash());
                let fit = fit(&tables, &goods, &pack, turn, gap.copied(), plank).unwrap();
                assert_eq!(
                    (&fit.pose, fit.spin, fit.rotate),
                    (biggoron.as_ref().unwrap(), true, None)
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
