//! Burning Kakariko's copies of the normal map's checks, as a seed deals
//! them.

use std::collections::HashSet;

use oot_api::Check;

use crate::checks::{self, actors, hash_of};
use crate::known::{field, map};
use crate::twins::{Share, find, place};
use crate::world::presence_of;

/// Burning Kakariko's purple rupee chests, from the research notes.
const CHEST_1: u64 = Check::KakWindmillAdultChest.hash();
const CHEST_2: u64 = Check::KakWindmillBurnedChest.hash();

#[test]
fn burning_kakariko_hands_out_both_purple_rupees_in_turn() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let gd = crate::gamedata::GameData::load(&romfs).unwrap();
    let opened = crate::gamedata::chest_flags(&gd).unwrap();
    let all: HashSet<u64> = (checks::scan(&romfs).unwrap().iter())
        .map(|c| c.hash)
        .collect();
    let twins = find(&romfs, |h| all.contains(&h), |h| h, opened).unwrap();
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
