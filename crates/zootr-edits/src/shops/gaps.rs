//! The room each shelf slot has up to the shelf above it.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::vec3::flat;
use ounce_romfs::{ActorPack, Romfs};

use super::Slot;
use crate::actors::Tables;
use crate::heights;

/// Above this, a slot sits a row up from another.
pub(super) const ROW: f32 = 0.2;
/// Within this across, a slot stands over another.
const COLUMN: f32 = 0.3;

/// Each slot's room up to the shelf above, by its hash: from its seat
/// ([`crate::standins::seat`]) to the seat of the slot over it in the same
/// shop. A top row has no shelf above it measured, so it takes the gap
/// of the row below it. A slot alone in its column has none.
pub fn gaps(romfs: &Romfs, tables: &Tables, slots: &[Slot]) -> Result<HashMap<u64, f32>> {
    let mut bottoms = HashMap::new();
    for slot in slots {
        let goods = ActorPack::load(romfs, &slot.goods)?;
        let turn = slot.rotate.unwrap_or_default();
        let seat = crate::standins::seat(tables, &goods, turn, heights::plank(slot.hash()))?;
        bottoms.insert(slot.hash(), slot.pos[1] + seat);
    }
    let over = |slot: &Slot| {
        (slots.iter())
            .filter(|o| o.shop == slot.shop && o.pos[1] > slot.pos[1] + ROW)
            .map(|o| (flat(o.pos, slot.pos), o))
            .filter(|(across, _)| *across < COLUMN)
            .min_by(|(a, x), (b, y)| a.total_cmp(b).then(x.pos[1].total_cmp(&y.pos[1])))
            .map(|(_, o)| o)
    };
    let mut gaps = HashMap::new();
    for slot in slots {
        if let Some(o) = over(slot) {
            gaps.insert(slot.hash(), bottoms[&o.hash()] - bottoms[&slot.hash()]);
        }
    }
    for slot in slots {
        if gaps.contains_key(&slot.hash()) {
            continue;
        }
        let below = (slots.iter()).find(|b| over(b).is_some_and(|o| o.hash() == slot.hash()));
        if let Some(gap) = below.and_then(|b| gaps.get(&b.hash()).copied()) {
            gaps.insert(slot.hash(), gap);
        }
    }
    Ok(gaps)
}

/// How the stand-ins fit those gaps ([`crate::standins::fit`]).
#[cfg(test)]
mod tests {
    use super::super::slots;
    use super::*;
    use crate::actors::{OWN_POSE, own_pose};
    use crate::game::dev_dump;
    use crate::heights::{Hull, Role, Turn};
    use crate::known::{ActorName, ItemName, actor, item};
    use crate::standins::fit::{Fit, HOVER, MIN_SCALE, SHELF_BOX, fit, lean_pose, long};

    /// At each shop slot, named, its turn and gap, and how each of `items`
    /// fits there, with its hull in the pose it plays, unscaled.
    type AtSlot = (String, Turn, Option<f32>, Vec<(Fit, Hull)>);

    fn at_every_slot(romfs: &Romfs, items: &[ActorPack]) -> Vec<AtSlot> {
        let tables = Tables::load(romfs).unwrap();
        let slots = slots(romfs).unwrap();
        let gaps = gaps(romfs, &tables, &slots).unwrap();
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

    fn packs(romfs: &Romfs, names: &[&ActorName]) -> Vec<ActorPack> {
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
        let mut items: Vec<String> = (crate::holders::roster::all(&romfs).unwrap().into_iter())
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
            item::OBJ_HEART_CONTAINER.actor(),
            actor::OBJ_RUPEE_SILVER,
            item::OBJ_DUNGEON_SMALL_KEY.actor(),
            item::DUNGEON_BOSS_KEY.actor(),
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
        let items = [item::SWORD_BIGGORON, item::HAMMER].map(|i| i.actor());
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
        let items = [item::HAMMER, item::SWORD_BIGGORON].map(|i| i.actor());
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
        let slots = slots(&romfs).unwrap();
        let gaps = gaps(&romfs, &tables, &slots).unwrap();
        let heart = ActorPack::load(&romfs, item::OBJ_HEART_CONTAINER).unwrap();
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
        let hammer = packs(&romfs, &[item::HAMMER.actor()]);
        for (slot, _, _, fits) in at_every_slot(&romfs, &hammer) {
            assert_eq!(fits[0].0.pose, own, "{slot}");
        }
    }

    #[test]
    fn the_swords_and_the_bow_lean_in_biggorons_pose_and_spin() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let lean = |i: &ItemName| lean_pose(&tables.actor, i, false).unwrap();
        let biggoron = Some(own_pose(item::WEAPON_SWORD_BIGGORON));
        assert_eq!(lean(item::WEAPON_SWORD_MASTER), biggoron);
        assert_eq!(lean(item::RANGE_BOW), biggoron);
        assert_eq!(lean(item::MEDAL_FIRE), None);
        // Each spins leaned on every shelf, as on the ground: the Kokiri
        // Sword too, short enough to stand and spin straight up, which
        // read wrong (the maintainer, 2026-12-06).
        let slots = slots(&romfs).unwrap();
        let gaps = gaps(&romfs, &tables, &slots).unwrap();
        let swords = [
            item::WEAPON_SWORD_MASTER,
            item::RANGE_BOW,
            item::WEAPON_SWORD_KOKIRI,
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
    fn the_light_arrows_and_mirror_shield_lean_and_spin_on_every_shelf_alone() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let biggoron = own_pose(item::WEAPON_SWORD_BIGGORON);
        let shelved = [item::ARROW_LIGHT, item::SHIELD_MIRROR];
        for name in shelved {
            assert_eq!(
                lean_pose(&tables.actor, name, true).unwrap(),
                Some(biggoron.clone())
            );
            assert_eq!(lean_pose(&tables.actor, name, false).unwrap(), None);
        }
        // None holds still on a shelf, where a tip took the cursor away.
        let slots = slots(&romfs).unwrap();
        let gaps = gaps(&romfs, &tables, &slots).unwrap();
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
