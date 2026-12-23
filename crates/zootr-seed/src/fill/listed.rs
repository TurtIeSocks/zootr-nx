//! The reviewed lists of checks no age can get and of logic's gaps
//! (`impossible`), against what logic reaches holding every item.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use oot_api::Check;
use ounce_romfs::Romfs;

use super::provable;
use crate::checks::ItemCheck;
use crate::game::dev_dump;
use crate::impossible::{Mark, every_kind, listed, marks};
use crate::logic::{World, held};
use crate::rules::{Book, Ctx};
use crate::settings::{NewGame, Setting};
use crate::shuffle::{Fixed, deal};

/// Both lists, by check.
fn lists() -> BTreeMap<u64, Mark> {
    marks(crate::rules::data::BUILT_IN).unwrap()
}

/// The checks a seed with every kind on deals, the free ones among
/// them, and those logic holding every item reaches, with the toggles
/// `on` too.
fn reached(romfs: &Romfs, on: &[Setting]) -> (Vec<ItemCheck>, Vec<u64>, HashSet<u64>) {
    let mut settings = every_kind();
    settings.extend(on.iter().map(|&t| (t, true.into())));
    let settings = crate::settings::favorites::randomizer_and(settings);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let checks = crate::holders::roster::dealt(romfs, &new_game).unwrap();
    let book = Book::load().unwrap();
    let world = World::build(romfs, &book, &Ctx::unrolled(&new_game), &checks).unwrap();
    let fixed = Fixed::new();
    let deal = deal(&checks, &fixed, &new_game).unwrap();
    let start = held::start(&new_game);
    let provable = provable(&world, &checks, &deal, &start);
    let free = deal.free.iter().map(|c| c.hash).collect();
    (checks, free, provable)
}

/// The Crater's red boulders are listed for a child without the
/// Hammer: Both Ages' Megaton Hammer brings them back.
#[test]
fn the_hammer_toggle_brings_the_craters_red_boulders_back() {
    let Some(romfs) = dev_dump() else { return };
    let boulders = [
        Check::DMCNearFireTempleRedBoulder1,
        Check::DMCNearFireTempleRedBoulder3,
        Check::DMCNearFireTempleRedBoulder2,
        Check::DMCNearDekuScrubRedBoulder3,
    ]
    .map(|p| p.hash());
    assert!(boulders.iter().all(|&h| listed(h)));
    let (_, _, provable) = reached(&romfs, &[Setting::BothAgesHammer]);
    let back: Vec<u64> = boulders
        .into_iter()
        .filter(|h| provable.contains(h))
        .collect();
    assert_eq!(back, boulders);
}

/// The Crater's child pots by the Goron City door are listed: with
/// Darunia's chamber shut, a child floats to them in the Hover Boots or
/// hookshots over from the Bolero pad, and either Both Ages toggle
/// brings them back.
#[test]
fn the_hover_boots_or_hookshot_toggle_brings_the_craters_child_pots_back() {
    let Some(romfs) = dev_dump() else { return };
    let pots = [Check::DMCNearGCChildPot1, Check::DMCNearGCChildPot2].map(|p| p.hash());
    assert!(pots.iter().all(|&h| listed(h)));
    for toggle in [Setting::BothAgesHoverBoots, Setting::BothAgesHookshot] {
        let (_, _, provable) = reached(&romfs, &[toggle]);
        let back: Vec<u64> = pots.into_iter().filter(|h| provable.contains(h)).collect();
        assert_eq!(back, pots, "{toggle}");
    }
}

/// The silver rocks only the child's Goron City and Zora's Fountain
/// have, and the pots under one, are listed: the Silver Gauntlets'
/// toggle or the Golden's brings each back.
#[test]
fn either_gauntlets_toggle_brings_the_childs_silver_rocks_back() {
    let Some(romfs) = dev_dump() else { return };
    let rocks: Vec<u64> = (lists().into_iter())
        .filter(|(_, m)| m.impossible && m.why.contains("Silver or Golden Gauntlets on"))
        .map(|(h, _)| h)
        .collect();
    assert_eq!(rocks.len(), 23);
    for toggle in [
        Setting::BothAgesSilverGauntlets,
        Setting::BothAgesGoldenGauntlets,
    ] {
        let (_, _, provable) = reached(&romfs, &[toggle]);
        let back: Vec<u64> = (rocks.iter().copied())
            .filter(|h| provable.contains(h))
            .collect();
        assert_eq!(back, rocks, "{toggle}");
    }
}

#[test]
fn the_list_is_every_check_logic_reaches_no_copy_of() {
    let Some(romfs) = dev_dump() else { return };
    let (checks, free, provable) = reached(&romfs, &[]);
    let name = |h: u64| {
        let c = checks.iter().find(|c| c.hash == h);
        let named = Book::name(h).map(str::to_owned);
        let what = c.map(|c| format!("{} {}", c.area, c.holder));
        format!("{} ({h})", named.or(what).unwrap_or_default())
    };
    let marks = lists();
    let unreached: BTreeSet<String> = (free.iter().copied())
        .filter(|&h| !provable.contains(&h) && !marks.contains_key(&h))
        .map(name)
        .collect();
    // The checks of the list of `impossible` ones, or of gaps, it reaches.
    let found = |impossible: bool| -> BTreeSet<String> {
        (marks.iter())
            .filter(|(h, m)| m.impossible == impossible && provable.contains(h))
            .map(|(h, _)| name(*h))
            .collect()
    };
    let closed: BTreeSet<String> = found(false);
    let reached: BTreeSet<String> = found(true);
    assert!(
        unreached.is_empty(),
        "logic reaches no copy of these, in neither list: a new gap to fix, or a check to list after review:\n{}",
        unreached.into_iter().collect::<Vec<_>>().join("\n")
    );
    assert!(
        reached.is_empty(),
        "listed, but logic reaches them:\n{}",
        reached.into_iter().collect::<Vec<_>>().join("\n")
    );
    assert!(
        closed.is_empty(),
        "listed gaps logic now reaches: take their `gap` out:\n{}",
        closed.into_iter().collect::<Vec<_>>().join("\n")
    );
}
