//! Burning Kakariko's copies of the normal map's checks, as a seed deals
//! them.

use std::collections::HashSet;

use oot_api::Check;
use ounce_formats::{Byml, BymlDoc};

use crate::checks::{self, actors, hash_of};
use crate::generate::shuffle;
use crate::known::{Name, field, flag, map};
use crate::progress::Run;
use crate::settings::{NewGame, Setting, Words};
use crate::shuffle::Fixed;
use crate::twins::{Share, find, place};
use crate::world::presence_of;
use crate::{gamedata, pickups};

/// Burning Kakariko's purple rupee chests, from the research notes.
const CHEST_1: u64 = Check::KakWindmillAdultChest.hash();
const CHEST_2: u64 = Check::KakWindmillBurnedChest.hash();

#[test]
fn burning_kakariko_hands_out_both_purple_rupees_in_turn() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let gd = crate::gamedata::GameData::load(&romfs).unwrap();
    let opened = crate::tracker::chest_flags(&gd).unwrap();
    let all: HashSet<u64> = (checks::scan(&romfs).unwrap().iter())
        .map(|c| c.hash)
        .collect();
    let twins = find(&romfs, |h| all.contains(&h), opened).unwrap();
    let turns: Vec<_> = twins
        .iter()
        .filter_map(|t| match t.share {
            Share::Turns { twin, .. } => Some((t, twin)),
            Share::Beside => None,
        })
        .collect();
    let found: Vec<(u64, u64)> = turns.iter().map(|(t, twin)| (t.hash, *twin)).collect();
    assert_eq!(found, [(CHEST_1, CHEST_2)]);
    let t = turns[0].0;
    let alias = t.alias().unwrap().0;
    assert!(
        t.file
            .contains(map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE.get())
    );

    let mut doc = checks::load_banc(&romfs, &t.file).unwrap();
    let mine = |file: &str| twins.iter().filter(|t| t.file == file).count();
    assert_eq!(
        place(&t.file, &mut doc.root, &twins).unwrap(),
        mine(&t.file)
    );
    let gate_of = |hash| {
        let all = actors(&doc.root).unwrap();
        let mut at = all.iter().filter(|a| hash_of(a) == Some(hash));
        let a = at.next().unwrap();
        assert!(at.next().is_none(), "{hash} placed twice");
        let lazy = a.as_map().unwrap()["Presence"].as_map().unwrap()[field::IS_CHECK_LAZY.get()]
            .as_bool()
            .unwrap();
        assert!(lazy, "{hash} swaps mid-open");
        presence_of(a).unwrap()
    };
    let first = gate_of(CHEST_1);
    let second = gate_of(CHEST_2);
    assert_eq!((first.flag.as_str(), first.negated), (alias.as_str(), true));
    assert_eq!(
        (second.flag.as_str(), second.negated),
        (alias.as_str(), false)
    );
    // Placed again, it would gate an actor twice.
    assert!(place(&t.file, &mut doc.root, &twins).is_err());
    // Other files are left alone.
    assert_eq!(
        place("Banc/FakeMap.bcett.byml.zs", &mut doc.root, &twins).unwrap(),
        0
    );
}

#[test]
fn burning_kakariko_holds_the_purple_rupee_chest_and_the_hives_with_their_dealt_items() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("zootr-twins");
    let hives = NewGame {
        randomized: true,
        on: Words::of([Setting::Hives]),
        ..NewGame::default()
    };
    shuffle(&romfs, &dir, 7, &Fixed::new(), &hives, &Run::silent()).unwrap();
    let written = |rel: &str| crate::game::read_built(&romfs, &dir, rel);
    let actors_in = |map: &Name| {
        let rel = format!(
            "Banc/{}/{map}_Dynamic.bcett.byml.zs",
            flag::KAKARIKO_VILLAGE
        );
        let doc = BymlDoc::parse(&written(&rel)).unwrap();
        checks::actors(&doc.root).unwrap().to_vec()
    };
    let (normal, burning) = (
        actors_in(map::KAKARIKO_VILLAGE_ADULT),
        actors_in(map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE),
    );
    // Whole actors, so a check's dealt fields and drop come along.
    let actor = |actors: &[Byml], hash: u64| {
        let found = actors.iter().find(|a| checks::hash_of(a) == Some(hash));
        found.cloned()
    };
    let chest = actor(&normal, CHEST_1).unwrap();
    let dynamic = &chest.as_map().unwrap()[crate::checks::DYNAMIC];
    assert!(checks::str_field(dynamic, checks::DROP_ACTOR).is_some());
    let mut copy = actor(&burning, CHEST_1).unwrap();
    // Its gate is the one difference.
    copy.as_mut_map().unwrap().remove("Presence");
    assert_eq!(copy, chest);
    // Each hive check in the normal map stands in the burning map too.
    let checks = pickups::HIVES.checks(&romfs).unwrap();
    let hives: Vec<u64> = (normal.iter().filter_map(checks::hash_of))
        .filter(|h| checks.iter().any(|c| c.hash == *h))
        .collect();
    // Every hive, the ones placed with no drop included.
    assert_eq!(hives.len(), 7);
    for hash in hives {
        assert_eq!(actor(&burning, hash), actor(&normal, hash), "hive {hash}");
    }
    let gd = gamedata::GameData::parse(&written(gamedata::PATH)).unwrap();
    let alias = format!("ZootrOpened.{CHEST_1}");
    assert!(gd.expr(&alias).unwrap().is_some(), "{alias} isn't written");
}
