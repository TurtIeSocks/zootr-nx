//! Seeds' edits to GameData.

use super::*;
use crate::settings::{Setting, favorites};

/// How many placement keys a built seed resets each way, by reset type.
fn resets(romfs: &ounce_romfs::Romfs, dir: &Path) -> HashMap<i64, usize> {
    let data = crate::game::read_built(romfs, dir, gamedata::PATH);
    let doc = BymlDoc::parse(&data).unwrap();
    let keys = doc.root["Data"][ounce_formats::KEYED].as_array().unwrap();
    let mut count = HashMap::new();
    for key in keys {
        let reset = key.as_map().unwrap()[&**crate::known::field::RESET_TYPE_VALUE].as_int::<i64>();
        *count.entry(reset.unwrap()).or_default() += 1;
    }
    count
}

#[test]
fn breakables_and_their_twins_respawn_on_load_only_with_the_setting() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("breakables-respawn");
    let build = |respawn: bool, to: &str| {
        let settings = favorites::randomizer_and(Settings::from([
            (Setting::Pots, true.into()),
            (Setting::BreakablesRespawn, respawn.into()),
        ]));
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        shuffle(
            &romfs,
            &dir.join(to),
            7,
            &Fixed::new(),
            &new_game,
            &Run::silent(),
        )
        .unwrap();
        resets(&romfs, &dir.join(to))
    };
    let off = build(false, "off");
    let on = build(true, "on");
    // The game's 2444 breakables, then the shuffled pots' twins.
    assert!(off[&88] > 2444, "{off:?}");
    assert!(!off.contains_key(&89));
    assert_eq!(on.get(&89), off.get(&88));
    assert!(!on.contains_key(&88));
    assert_eq!(on[&24], off[&24]);
}

/// A placement waiting on a flag the game doesn't know stands, so one a
/// seed means to take out has to wait on a flag the seed adds.
#[test]
fn a_written_placement_waits_only_on_flags_the_seed_has() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("known-gates");
    let settings = favorites::randomizer_and(Settings::from([
        (Setting::Pots, true.into()),
        (Setting::ShuffleMasks, true.into()),
    ]));
    let new_game = crate::start_edits::new_game(&settings).unwrap();
    let silent = Run::silent();
    shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &silent).unwrap();
    let data = crate::game::read_built(&romfs, &dir, gamedata::PATH);
    let gd = gamedata::GameData::parse(&data).unwrap();
    let written = (crate::checks::banc_files(&romfs).unwrap().into_iter())
        .filter(|rel| dir.join("romfs").join(rel).is_file());
    let (mut unknown, mut out) = (Vec::new(), 0);
    for rel in written {
        let doc = BymlDoc::parse(&crate::game::read_built(&romfs, &dir, &rel)).unwrap();
        for actor in crate::checks::actors(&doc.root).unwrap() {
            let Some(gate) = crate::world::presence_of(actor) else {
                continue;
            };
            out += usize::from(gate.flag == crate::checks::NEVER);
            if gd.kind_of(&gate.flag).is_none() {
                unknown.push(format!("{rel}: {gate}"));
            }
        }
    }
    // The mask shop's eight masks and keeper, and the Water Temple's wall.
    assert_eq!(out, 10);
    assert!(unknown.is_empty(), "{unknown:#?}");
}

#[test]
fn a_full_seed_writes_every_known_bool_and_its_spots_fit_the_table() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("known-gen");
    // Every breakable shuffled and fish on: the largest spot table a seed
    // writes, grass and all.
    let new_game = NewGame {
        on: Words::of([
            Setting::Pots,
            Setting::Crates,
            Setting::Rocks,
            Setting::Grass,
            Setting::Hives,
            Setting::GoldSkulltulas,
            Setting::Fishsanity,
        ]),
        ..NewGame::rings()
    };
    let out = dir.join("seed");
    shuffle(&romfs, &out, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
    let data = crate::game::read_built(&romfs, &out, gamedata::PATH);
    let doc = BymlDoc::parse(&data).unwrap();
    let hashes = |kind: &str| -> HashSet<i64> {
        doc.root["Data"][kind]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e.as_map().unwrap()["Hash"].as_int::<i64>().ok())
            .collect()
    };
    // Every known-able check has its Bool, whatever kind it is.
    let pieces = pickups::dealt(&romfs, &new_game).unwrap();
    let bools = hashes("Bool");
    for name in crate::picked::known_flags(&pieces) {
        assert!(
            bools.contains(&i64::from(murmur3(&name))),
            "{name} has no Bool in the seed's GameData"
        );
    }
    // The spots fit: five words a spot, unbroken from the first key, as
    // many as the breakables the seed deals — grass and all — which the
    // pickups lying in the open and the fish only add to.
    let words = hashes("UInt64");
    let mut spots: u32 = 0;
    while (0..zootr_hook::Spot::WORDS)
        .all(|w| words.contains(&i64::from(zootr_hook::Spot::key(spots, w).id())))
    {
        spots += 1;
    }
    let breakables = pieces
        .iter()
        .filter(|c| {
            [
                &pickups::POTS,
                &pickups::FLYING_POTS,
                &pickups::CRATES,
                &pickups::ROCKS,
                &pickups::GRASS,
                &pickups::BUSHES,
                &pickups::TREES,
                &pickups::HIVES,
            ]
            .iter()
            .any(|k| k.holds(c))
        })
        .count();
    assert!(
        spots >= breakables as u32,
        "the spot table holds {spots} spots, under the {breakables} breakables"
    );
}
