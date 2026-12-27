//! The check ledger over the whole dump, and what a deal of every shuffle
//! does with it. How a row is read is tested beside it.

use std::collections::{BTreeMap, BTreeSet};

use oot_api::Check;
use zootr_edits::start_edits;
use zootr_game::game::dev_dump;
use zootr_game::gamedata::GameData;
use zootr_ids::settings::{Logic, NewGame, every_shuffle};
use zootr_logic::holders::{pickups, roster};
use zootr_logic::keys;
use zootr_seed::ledger::{Always, BASELINE, Debt, Why, build, flag, kind};
use zootr_seed::shuffle::{self, Fixed};
use zootr_seed::tracker::Tracker;

use crate::written::every;

/// The ledger's three rules: every dealt check ticks on the tracker,
/// every left-out placement has a reason, and the EIE debt is the
/// baseline, so paying some off lowers the baseline in the same PR.
#[test]
fn accounting() {
    let Some(romfs) = dev_dump() else { return };
    let ledger = build(&romfs, |_| Ok(BTreeMap::new())).unwrap();
    let dealt = ledger.rows.iter().filter(|r| r.left_out.is_none());
    let untracked: Vec<_> = dealt
        .filter(|r| r.tracker.is_none())
        .map(|r| r.hash)
        .collect();
    assert_eq!(untracked, [0u64; 0], "dealt checks with no tracker flag");
    // `dev checked` finds each kind's flag as the tracker column does.
    let gd = GameData::load(&romfs).unwrap();
    let mut kinds = BTreeSet::new();
    for r in ledger.rows.iter().filter(|r| kinds.insert(r.kind)) {
        let one = flag(&romfs, &gd, r.hash).unwrap().map(|f| f.to_string());
        assert_eq!(one, r.tracker, "{} ({:?})", r.hash, r.kind);
    }
    let unknown: Vec<_> = (ledger.rows.iter())
        .filter(|r| r.left_out == Some(Why::Unknown))
        .map(|r| (r.hash, &r.holder))
        .collect();
    assert!(
        unknown.is_empty(),
        "left out for no reason (NOT_HOLDERS): {unknown:?}"
    );
    // Every loose pickup but the Deku Tree scrubs' drops is dealt, with
    // logic.
    let (dropped, loose): (Vec<_>, Vec<_>) = (ledger.rows.iter())
        .filter(|r| pickups::LOOSE.places(&r.holder))
        .partition(|r| r.left_out.is_some());
    assert_eq!(dropped.len(), 6);
    assert!(dropped.iter().all(|r| r.left_out == Some(Why::Maintainer)));
    assert_eq!(loose.len(), 134);
    assert!(loose.iter().all(|r| !r.logic.is_empty()));
    assert_eq!(
        Debt::of(&ledger),
        BASELINE,
        "the EIE debt moved: update BASELINE"
    );
    // `always` reads the always list's reach: Mido's chests take nothing at
    // either age, the Kokiri Sword chest only a child's crawl and a roll,
    // and the forest stream's Green Rupee a jump or a swim.
    let always = |hash: u64| (ledger.rows.iter().find(|r| r.hash == hash)).map(|r| r.always);
    let both = Always {
        child: true,
        adult: true,
    };
    assert_eq!(always(Check::KFMidosTopLeftChest.hash()), Some(both));
    let child = Always {
        child: true,
        adult: false,
    };
    assert_eq!(always(Check::KFKokiriSwordChest.hash()), Some(child));
    assert_eq!(
        always(Check::KFStreamGreenRupee.hash()),
        Some(Always::default())
    );
}

/// Every check ticks in a shuffled seed too, not just with its vanilla
/// item: some flags hang on what a check holds (a scrub's sale, a lying
/// item, a Gold Skulltula's token).
#[test]
fn every_check_in_a_seed_ticks() {
    let Some(seed) = every() else { return };
    let gd = GameData::load(&seed.romfs).unwrap();
    let spots = &seed.report.spots;
    let tracker = Tracker::new(&gd, spots).unwrap();
    let untracked: Vec<_> = (spots.iter())
        .filter(|s| tracker.flag(s.hash).is_none())
        .map(|s| (s.hash, &s.holder, &s.item))
        .collect();
    assert!(untracked.is_empty(), "{untracked:?}");
    assert!(spots.len() > 1000, "{} spots", spots.len());
}

/// With no logic, every dungeon's small key copies land in their own
/// dungeon, and key copies land in every kind of holder: logic is all
/// that keeps them out (EIE row 2).
#[test]
fn with_no_logic_small_keys_land_anywhere() {
    let Some(romfs) = dev_dump() else { return };
    let new_game = NewGame {
        logic: Logic::NoLogic,
        ..start_edits::new_game(&every_shuffle()).unwrap()
    };
    let dealt = roster::dealt(&romfs, &new_game).unwrap();
    let fixed = Fixed::new();
    let rings = keys::DUNGEONS.map(|d| (d, keys::ring(d)));
    const KINDS: [&str; 8] = [
        "chest", "pickup", "gift", "scrub", "shop", "cow", "fish", "prize",
    ];
    let (mut home, mut kinds) = (BTreeSet::new(), BTreeSet::new());
    // Until every dungeon's key has come home and every kind held one:
    // a dungeon of one key (Ganon's Castle) can miss home 30 seeds running.
    for seed in 0..100 {
        if home.len() == rings.len() && KINDS.iter().all(|k| kinds.contains(k)) {
            break;
        }
        let deal = shuffle::deal(&dealt, &fixed, &new_game).unwrap();
        // No pick keeps a copy to a region here, so no check's dungeon is read.
        let inside = zootr_logic::logic::scope::Inside::default();
        for p in shuffle::scatter(deal, seed, &new_game, &inside).unwrap() {
            let Some((d, _)) = rings.iter().find(|(_, r)| *r == p.item) else {
                continue;
            };
            if keys::dungeon_in(&p.check.area) == Some(*d) {
                home.insert(*d);
            }
            kinds.insert(kind(p.check));
        }
    }
    assert_eq!(
        home.len(),
        rings.len(),
        "dungeons whose keys came home: {home:?}"
    );
    for k in KINDS {
        assert!(kinds.contains(k), "no small key in a {k}: {kinds:?}");
    }
}
