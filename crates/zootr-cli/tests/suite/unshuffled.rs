//! The Skulltulas and heart pieces a seed leaves unshuffled: which are in
//! the tracker's logic, and what ticks each.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use zootr_edits::spots::kind::CheckKind;
use zootr_game::game::dev_dump;
use zootr_game::gamedata::GameData;
use zootr_ids::settings::{Settings, every_shuffle, favorites};
use zootr_logic::entrances::Spawns;
use zootr_logic::holders::roster;
use zootr_seed::generate::{Extras, Spot, known_game};
use zootr_seed::standing::{CheckStatus, Standing};
use zootr_seed::tracker::{Flag, Tracker};
use zootr_seed::unshuffled;

/// The statuses of seed 1 with `settings`, `beside` followed too, Link
/// holding nothing.
fn stands(settings: &Settings, beside: &[Spot]) -> Option<BTreeMap<u64, CheckStatus>> {
    let romfs = dev_dump()?;
    let (extras, spawns, dogs) = (Extras::default(), Spawns::default(), Default::default());
    let gd = GameData::load(&romfs).unwrap();
    let game = known_game(&romfs, 1, settings, &extras, &[], &spawns, &dogs).unwrap();
    let dealt: Vec<Spot> = (roster::dealt(&romfs, &game).unwrap().iter())
        .map(|c| Spot {
            hash: c.hash,
            ..Spot::default()
        })
        .collect();
    let mut s =
        Standing::known(&romfs, 1, settings, &extras, &[], &spawns, &dogs, &[], &gd).unwrap();
    s.beside(beside);
    Some(
        s.update(&[], &dealt, &BTreeSet::new())
            .into_iter()
            .collect(),
    )
}

/// Every one is a location of the tracker's logic, and has a flag the
/// unmodified game sets.
#[test]
fn each_has_a_rule_and_a_flag_of_the_games() {
    let Some(romfs) = dev_dump() else { return };
    let left = unshuffled::spots(&romfs, &[]).unwrap();
    let skulltulas = (left.iter())
        .filter(|s| s.kind == Some(CheckKind::Skulltula))
        .count();
    assert_eq!((left.len(), skulltulas), (136, 100));

    let gd = GameData::load(&romfs).unwrap();
    let tracker = Tracker::new(&gd, &left).unwrap();
    let ours = |f: &Flag| match f {
        Flag::Bool(hash) => gd.kind(*hash).is_some(),
        Flag::Key(key) => gd.has_key(*key),
    };
    let untold: Vec<&str> = (left.iter())
        .filter(|s| !tracker.ticks(s.hash).any(|f| ours(&f)))
        .map(|s| &*s.custom)
        .collect();
    assert!(untold.is_empty(), "nothing says Link took {untold:?}");
}

/// A seed's own checks stand the same with the rest beside them, and each
/// of the rest stands somewhere.
#[test]
fn the_seeds_own_checks_stand_the_same_beside_them() {
    let Some(romfs) = dev_dump() else { return };
    let settings = favorites::randomizer();
    let Some(alone) = stands(&settings, &[]) else {
        return;
    };
    let dealt: Vec<Spot> = (alone.keys())
        .map(|&hash| Spot {
            hash,
            ..Spot::default()
        })
        .collect();
    let left = unshuffled::spots(&romfs, &dealt).unwrap();
    assert!(!left.is_empty());
    let mut both = stands(&settings, &left).unwrap();
    let placed: HashSet<u64> = left.iter().map(|s| s.hash).collect();
    both.retain(|h, status| {
        let beside = placed.contains(h);
        assert!(
            !beside || *status != CheckStatus::Unknown,
            "{h} has no rule"
        );
        !beside
    });
    assert_eq!(both, alone);
}

/// With every shuffle on, nothing is left.
#[test]
fn none_is_left_with_every_shuffle_on() {
    let Some(romfs) = dev_dump() else { return };
    let settings = favorites::randomizer_and(every_shuffle());
    let game = known_game(
        &romfs,
        1,
        &settings,
        &Extras::default(),
        &[],
        &Spawns::default(),
        &Default::default(),
    );
    let dealt = roster::dealt(&romfs, &game.unwrap()).unwrap();
    let left = unshuffled::checks(&romfs, dealt.iter().map(|c| c.hash)).unwrap();
    let left: Vec<u64> = left.iter().map(|c| c.hash).collect();
    assert_eq!(left, [0u64; 0]);
}
