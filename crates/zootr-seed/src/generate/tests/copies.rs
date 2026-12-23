//! Seeds that move keys, maps and compasses: the checks they open and the
//! copies they deal.

use anyhow::Context as _;
use oot_api::Check;

use super::*;
use crate::known::{ItemName, map};
use crate::settings::{FortressKeys, GerudoFortress, Setting};

#[test]
fn key_chests_are_checks_and_hold_no_key_only_when_keys_start() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("keys-gen");
    let held = |r: &Report| {
        let spots = r
            .spots
            .iter()
            .filter(|s| keys::is_key(&ItemName::of(&s.vanilla)));
        spots.map(|s| s.hash).collect::<HashSet<_>>()
    };
    let on = NewGame {
        keys: crate::settings::DungeonKeys::Start,
        boss_keys: crate::settings::BossKeys::Start,
        defaults: keys::defaults(
            crate::settings::DungeonKeys::Start,
            crate::settings::BossKeys::Start,
            crate::settings::FortressKeys::Vanilla,
            0,
            false,
        ),
        ..Default::default()
    };
    let report = shuffle(
        &romfs,
        &dir.join("on"),
        7,
        &Fixed::new(),
        &on,
        &Run::silent(),
    )
    .unwrap();
    // The 37 small and 6 boss key chests, and the 2 loose keys.
    assert_eq!(held(&report).len(), 45);
    assert!(
        report
            .spots
            .iter()
            .all(|s| !keys::is_key(&ItemName::of(&s.item)))
    );
    // Logic reads no key: the chests sit behind the dungeon's own obstacles.
    for s in report
        .spots
        .iter()
        .filter(|s| keys::is_key(&ItemName::of(&s.vanilla)))
    {
        assert!(!s.need.contains("small-key"), "{}", s.need);
        assert!(
            s.need_items.iter().all(|i| !keys::is_key(&ItemName::of(i))),
            "{}",
            s.need
        );
    }
    let forest = report.written.defaults.iter();
    let forest: Vec<_> = forest
        .filter(|d| d.contains(map::FOREST_TEMPLE.get()))
        .collect();
    // Its count shows, held and found are full, and its boss key is held.
    let to = forest.iter().filter_map(|d| Some(d.rsplit_once("-> ")?.1));
    assert!(to.eq(["true", "5", "5", "true"]), "{forest:?}");
    let off = shuffle(
        &romfs,
        &dir.join("off"),
        7,
        &Fixed::new(),
        &NewGame::default(),
        &Run::silent(),
    )
    .unwrap();
    assert!(held(&off).is_empty());
    assert!(
        !off.written
            .defaults
            .iter()
            .any(|d| d.contains("DungeonInfo"))
    );
}

#[test]
fn a_mixed_seed_deals_one_copy_for_its_ring_dungeons_and_one_for_every_other_key() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("keys-mixed");
    let mixed = NewGame {
        keys: crate::settings::DungeonKeys::Mixed,
        boss_keys: crate::settings::BossKeys::Shuffled,
        ..NewGame::default()
    };
    let report = shuffle(
        &romfs,
        &dir.join("mixed"),
        7,
        &Fixed::new(),
        &mixed,
        &Run::silent(),
    )
    .unwrap();
    let modes = crate::keys::KeyModes::roll(crate::settings::DungeonKeys::Mixed, 7);
    // The seed mixes: some dungeons get a ring, the rest their keys.
    let rings = modes.rings().len();
    assert!(
        rings > 0 && rings < keys::DUNGEONS.len(),
        "seed 7 rolls one way"
    );
    assert_eq!(report.key_rings.len(), rings, "{:?}", report.key_rings);
    // Every key chest is a check, and none of them holds a key the game
    // counts.
    let held = report
        .spots
        .iter()
        .filter(|s| keys::is_key(&ItemName::of(&s.vanilla)));
    assert_eq!(held.count(), 45);
    assert!(
        report
            .spots
            .iter()
            .all(|s| !keys::is_key(&ItemName::of(&s.item)))
    );
    // Each dungeon holds as many copies as its mode deals.
    for d in keys::DUNGEONS {
        let copy = crate::keys::ring(d);
        let dealt = report.spots.iter().filter(|s| s.item == copy).count() as u32;
        let mode = modes.mode(d);
        let want = match mode {
            crate::settings::KeyMode::Rings => 1,
            crate::settings::KeyMode::Singles => d.keys(),
        };
        assert_eq!(dealt, want, "{d}: {mode:?}");
    }
}

#[test]
fn thief_keys_are_checks_and_the_carried_ones_are_cleared_when_fortress_keys_start() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("fortress-gen");
    let thieves = |r: &Report| {
        let spots = r.spots.iter().filter(|s| s.holder == pickups::THIEF);
        spots.cloned().collect::<Vec<_>>()
    };
    // The thieves still carrying a key, in the written fortress map or the
    // game's own where the mod leaves it alone.
    let carrying = |dir: &Path| {
        let rel = &crate::placed::static_file(map::GERUDO_FORTRESS, map::GERUDO_FORTRESS_ADULT);
        let data = match std::fs::read(dir.join("romfs").join(rel)) {
            Ok(raw) => romfs.dicts().decompress(rel, &raw).unwrap(),
            Err(_) => romfs.read(rel).unwrap(),
        };
        let doc = BymlDoc::parse(&data).unwrap();
        let held = |a: &&ounce_formats::Byml| {
            let dynamic = a.as_map().unwrap().get(crate::checks::DYNAMIC);
            let drop = dynamic.and_then(|d| checks::str_field(d, checks::DROP_ACTOR));
            drop.is_some_and(|d| keys::is_key(&ItemName::of(d)))
        };
        checks::actors(&doc.root)
            .unwrap()
            .iter()
            .filter(held)
            .count()
    };
    let on = NewGame {
        fortress_keys: crate::settings::FortressKeys::Start,
        defaults: keys::defaults(
            crate::settings::DungeonKeys::Vanilla,
            crate::settings::BossKeys::Vanilla,
            crate::settings::FortressKeys::Start,
            4,
            false,
        ),
        ..Default::default()
    };
    let report = shuffle(
        &romfs,
        &dir.join("on"),
        7,
        &Fixed::new(),
        &on,
        &Run::silent(),
    )
    .unwrap();
    let spots = thieves(&report);
    assert_eq!(spots.len(), 4);
    for s in &spots {
        assert!(
            keys::is_key(&ItemName::of(&s.vanilla)) && !keys::is_key(&ItemName::of(&s.item)),
            "{}",
            s.item
        );
        assert_eq!(s.child, Some(false), "adult only: {}", s.need);
    }
    assert_eq!(
        report
            .spots
            .iter()
            .filter(|s| keys::is_key(&ItemName::of(&s.vanilla)))
            .count(),
        4
    );
    assert_eq!(carrying(&dir.join("on")), 0);
    let rel = crate::flows::rel(flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER);
    assert!(dir.join("on/romfs").join(&rel).is_file());
    let counter = "DungeonInfo.GerudoFortress.SmallKeyNum: 0 -> 4";
    assert!(report.written.defaults.contains(&counter.to_owned()));
    let off = shuffle(
        &romfs,
        &dir.join("off"),
        7,
        &Fixed::new(),
        &NewGame::default(),
        &Run::silent(),
    )
    .unwrap();
    assert!(thieves(&off).is_empty());
    assert_eq!(carrying(&dir.join("off")), 3);
}

#[test]
fn fortress_keysanity_writes_its_copy_and_deals_one_for_every_thief() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("fortress-singles");
    let settings = crate::settings::favorites::randomizer_and(Settings::from([(
        Setting::FortressKeys,
        FortressKeys::Singles.into(),
    )]));
    let new_game = crate::start_edits::new_game(&settings).unwrap();
    let report = shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
    let copy = crate::keys::fortress();
    let dealt = report.spots.iter().filter(|s| s.item == copy).count();
    assert_eq!(dealt, 4);
    let thieves = report.spots.iter().filter(|s| s.holder == pickups::THIEF);
    assert_eq!(thieves.count(), 4);
    let pack = ounce_romfs::pack_file(&copy);
    assert!(dir.join("romfs").join(pack).is_file());
    // No key at the start: the copies fill the counter.
    let counter = "DungeonInfo.GerudoFortress.SmallKeyNum";
    assert!(!report.written.defaults.iter().any(|d| d.contains(counter)));
}

/// Each cell a Gerudo Fortress mode leaves jailed keeps its thief's check
/// and deals one key; a freed cell's thief and key leave the pool (the
/// maintainer's call, 2026-11-27), and her start state is written. A ring
/// opens every cell, so it's one copy whatever the count.
#[test]
fn the_fortress_deals_a_thief_and_a_key_for_each_jailed_cell() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let copy = crate::keys::fortress();
    for (mode, keys, thieves, copies) in [
        (GerudoFortress::Fast, FortressKeys::Singles, 1, 1),
        (GerudoFortress::Freed, FortressKeys::Singles, 0, 0),
        (GerudoFortress::Normal, FortressKeys::Rings, 4, 1),
    ] {
        let named = format!("{} {}", mode.word(), keys.word());
        let dir = scratch::dir(&format!("fortress-{named}"));
        let settings = Settings::new()
            .with(Setting::FortressKeys, keys)
            .with(Setting::GerudoFortress, mode);
        let settings = crate::settings::favorites::randomizer_and(settings);
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let report = shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
        let held = report.spots.iter().filter(|s| s.holder == pickups::THIEF);
        assert_eq!(held.count(), thieves, "{named}");
        let dealt = report.spots.iter().filter(|s| s.item == copy).count();
        assert_eq!(dealt, copies, "{named}");
        let beaten = |d: &&String| d.contains("DestroyGerudoThief");
        let written = report.written.defaults.iter().filter(beaten).count();
        assert_eq!(written, 4 - thieves, "{named}");
    }
}

/// Each Maps and Compasses pick deals the 20 copies where it says, and names
/// each after its own dungeon, with logic and without. With Start with them
/// none is dealt: every dungeon's two flags come from the start instead.
#[test]
fn maps_and_compasses_deal_their_copies_where_the_pick_says_and_name_them() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    use crate::settings::MapsCompasses;
    let vanilla = crate::narrowing::MAPS_COMPASSES;
    let flag = |d: &&String| d.contains(".IsGetMap:") || d.contains(".IsGetCompass:");
    use crate::settings::Logic;
    let picks = [
        MapsCompasses::Vanilla,
        MapsCompasses::Start,
        MapsCompasses::OwnDungeon,
        MapsCompasses::AnyDungeon,
        MapsCompasses::Overworld,
        MapsCompasses::Anywhere,
    ];
    let runs = [Logic::Glitchless, Logic::NoLogic].map(|l| picks.map(|p| (l, p)));
    for (logic, pick) in runs.into_iter().flatten() {
        let dir = scratch::dir("map-copies");
        let settings = crate::settings::favorites::randomizer_and(Settings::from([
            (Setting::MapsCompasses, pick.into()),
            (Setting::Logic, logic.into()),
        ]));
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let report = shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent())
            .with_context(|| format!("{logic:?} {pick:?}"))
            .unwrap();
        let copies: Vec<_> = (report.spots.iter())
            .filter(|s| crate::map_copies::is_copy(&ItemName::of(&s.item)))
            .collect();
        assert_eq!(copies.len(), usize::from(pick.dealt()) * 20, "{pick:?}");
        assert_eq!(
            report.written.defaults.iter().filter(flag).count(),
            usize::from(pick.held()) * 20,
            "{pick:?}"
        );
        if pick == MapsCompasses::Vanilla {
            continue;
        }
        // The game's own map and compass never come off a chest.
        assert!(
            !report
                .spots
                .iter()
                .any(|s| vanilla.iter().any(|m| **m == *s.item)),
            "{pick:?}"
        );
        let mut away = 0;
        for s in &copies {
            assert!(
                dir.join("romfs")
                    .join(ounce_romfs::pack_file(&s.item))
                    .is_file(),
                "{pick:?} {}",
                s.item
            );
            // Named after its own dungeon, wherever it lies.
            assert!(
                s.item_name.ends_with(" Map") || s.item_name.ends_with(" Compass"),
                "{}",
                s.item_name
            );
            let own = crate::map_copies::copy_name(&ItemName::of(&s.item), |id| id.to_owned())
                .unwrap()
                .starts_with(&s.area);
            let inside = crate::narrowing::is_dungeon(&s.area);
            match pick {
                MapsCompasses::OwnDungeon => assert!(own, "{logic:?} {pick:?} {}", s.item),
                MapsCompasses::AnyDungeon => assert!(inside, "{logic:?} {pick:?} {}", s.item),
                MapsCompasses::Overworld => assert!(!inside, "{logic:?} {pick:?} {}", s.item),
                _ => away += usize::from(!own),
            }
        }
        if pick == MapsCompasses::Anywhere {
            assert!(away > 0, "every copy stayed in its own dungeon");
        }
    }
}

#[test]
fn a_pot_dealt_a_compass_drops_the_compass_copy_s_stand_in() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    // A Kokiri Forest pot, its vanilla drop a Blue Rupee.
    const POT: u64 = Check::KFNearHouseOfTwinsChildPot1.hash();
    let dir = scratch::dir("pot-compass");
    let anywhere = crate::settings::MapsCompasses::Anywhere;
    let settings = crate::settings::favorites::randomizer_and(Settings::from([
        (Setting::MapsCompasses, anywhere.into()),
        (Setting::Pots, true.into()),
    ]));
    let new_game = crate::start_edits::new_game(&settings).unwrap();
    let copies = crate::map_copies::sets().into_iter().map(|(c, _)| c);
    let compass = copies.into_iter().find(|c| c.contains("Compass")).unwrap();
    let fixed = Fixed::from([(POT, compass.to_string())]);
    let report = shuffle(&romfs, &dir, 7, &fixed, &new_game, &Run::silent()).unwrap();
    let spot = report.spots.iter().find(|s| s.hash == POT).unwrap();
    assert_eq!(spot.item, compass);
    let rel = &crate::placed::dynamic_file(map::KOKIRI_FOREST, map::KOKIRI_FOREST_CHILD);
    let doc = BymlDoc::parse(&crate::game::read_built(&romfs, &dir, rel)).unwrap();
    let actors = checks::actors(&doc.root).unwrap();
    let pot = actors
        .iter()
        .find(|a| checks::hash_of(a) == Some(POT))
        .unwrap();
    let dynamic = pot.as_map().unwrap().get(crate::checks::DYNAMIC).unwrap();
    let drop = checks::str_field(dynamic, checks::DROP_ACTOR).unwrap();
    assert!(
        dir.join("romfs")
            .join(ounce_romfs::pack_file(drop))
            .is_file(),
        "{drop}"
    );
}
