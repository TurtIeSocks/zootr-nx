//! How every item looks where a shop or the app shows it. How one is fitted
//! or painted is tested beside the code that does it.

use std::path::Path;

use ounce_romfs::ActorPack;
use zootr_content::heights::{self, Role};
use zootr_content::standins::fit::{MIN_SCALE, SHELF_BOX, fit, long};
use zootr_edits::{inventory, shops, sprites};
use zootr_game::actors::Tables;
use zootr_game::game::{DEV_DUMP, dev_dump};
use zootr_logic::holders::roster;

/// Every pool item spins on every shelf slot inside the box (a [`long`] one
/// inside its width), under the shelf above, and never below the floor. A key
/// copy measures as its key (`key_tints`' tests).
#[test]
fn every_shelf_item_spins_in_the_box_under_the_shelf_above() {
    let Some(romfs) = dev_dump() else { return };
    let checks = roster::all(&romfs).unwrap();
    let mut items: Vec<_> = checks.into_iter().map(|c| c.item).collect();
    items.sort();
    items.dedup();
    let packs = (items.iter()).map(|i| (i, ActorPack::load(&romfs, i).unwrap()));
    let packs: Vec<_> = packs.collect();
    let tables = Tables::load(&romfs).unwrap();
    let slots = shops::slots(&romfs).unwrap();
    let gaps = shops::gaps(&romfs, &tables, &slots).unwrap();
    let mut wrong = Vec::new();
    for slot in &slots {
        let goods = ActorPack::load(&romfs, &slot.goods).unwrap();
        let turn = slot.rotate.unwrap_or_default();
        let gap = gaps.get(&slot.hash()).copied();
        let plank = heights::plank(slot.hash());
        for (item, pack) in &packs {
            let fit = fit(&tables, &goods, pack, turn, gap, plank).unwrap();
            let shown = heights::shown(&goods, pack, Role::Shelf, Some(&fit.pose)).unwrap();
            let hull = shown.hull(&tables.actor, &pack.name).unwrap();
            let hull = hull.scaled(fit.scale);
            let (h, w) = hull.size();
            let tall = long(&tables.actor, item).unwrap() || h <= SHELF_BOX[0] + 0.01;
            let boxed = tall && w <= SHELF_BOX[1] + 0.01;
            let under = gap.is_none_or(|g| heights::fits(&hull, &heights::euler(turn), g));
            if !(under && boxed && fit.scale >= MIN_SCALE) {
                let (shop, number) = (&slot.shop, slot.number);
                wrong.push(format!("{shop} {number} {item}: {h:.3}x{w:.3} {fit:?}"));
            }
        }
    }
    assert!(!slots.is_empty() && !packs.is_empty());
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_grid_icon_is_built() {
    let Some(romfs) = dev_dump() else { return };
    let out = scratch::dir("suite-icons");
    sprites::build(&romfs, Path::new(DEV_DUMP), &out).unwrap();
    let missing: Vec<_> = inventory::icons()
        .filter(|i| !out.join(format!("{i}.png")).exists())
        .collect();
    assert!(missing.is_empty(), "no icon for {missing:?}");
}
