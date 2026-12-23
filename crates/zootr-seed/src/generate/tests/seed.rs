use std::collections::{HashMap, HashSet};

use oot_api::{Check, SageOfSpirit};

use crate::settings::{At, Bombchus, Bridge, OpenForest, Setting, Words};
use crate::{
    events::Flows,
    generate::{Extras, Rolled, Spot, generate, shuffle, tests::tree, write::flows_alone},
    gifts, icons,
    known::{actor, flag, flow, item, scene},
    progress::Run,
    settings::{NewGame, Settings},
    shuffle::Fixed,
    starting,
    vocab::Item,
};

#[test]
fn same_seed_and_settings_give_the_same_mod() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("gen");
    let settings = crate::settings::favorites::randomizer_and(Settings::from([(
        Setting::OpenForest,
        OpenForest::Open.into(),
    )]));
    let extras = Extras::default();
    let [a, b] = ["a", "b"]
        .map(|to| generate(&romfs, &dir.join(to), 7, &settings, &extras, &Run::silent()).unwrap());
    assert_eq!(a, b);
    let (a_files, b_files) = (tree(&dir.join("a")), tree(&dir.join("b")));
    assert_eq!(
        a_files.keys().collect::<Vec<_>>(),
        b_files.keys().collect::<Vec<_>>()
    );
    for (path, bytes) in &a_files {
        assert!(b_files[path] == *bytes, "{} differs", path.display());
    }
    assert!(a.changed() > 0 && !a.written.defaults.is_empty());
    let spoiler = std::fs::read_to_string(dir.join("a/spoiler.txt")).unwrap();
    assert_eq!(spoiler, a.spoiler(&icons::icons(7, &settings, &extras)));
}

#[test]
fn a_seed_with_the_forest_open_can_call_navi_without_the_deku_tree() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("navi");
    let report = generate(
        &romfs,
        &dir,
        1,
        &Settings::from([(Setting::OpenForest, OpenForest::Open.into())]),
        &Extras::default(),
        &Run::silent(),
    )
    .unwrap();
    assert!(report.written.defaults.contains(&format!(
        "{}.Navi: false -> true",
        flag::ACTION_GUIDE_IS_END
    )));
}

#[test]
fn a_seed_with_only_quest_steps_still_counts_as_a_test() {
    assert!(Extras::default().is_empty());
    let extras = Extras {
        progress: vec![crate::steps::line(SageOfSpirit::Step02)],
        ..Default::default()
    };
    assert!(!extras.is_empty());
    let json = serde_json::to_string(&extras).unwrap();
    assert_eq!(serde_json::from_str::<Extras>(&json).unwrap(), extras);
    assert_eq!(serde_json::to_string(&Extras::default()).unwrap(), "{}");
}

#[test]
fn every_seed_gets_the_dev_branches() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let all = Flows::shared(&romfs).unwrap();
    let banc = crate::flows::rel(scene::SY_BANC_CHANGE_GO);
    let (rewrites, _) = flows_alone(&romfs, &all, &Rolled::default(), &HashMap::new()).unwrap();
    let give = zootr_hook::ARG_GIVE;
    assert!(
        rewrites[&banc].windows(give.len()).any(|w| w == give),
        "every seed checks the card there"
    );
}

#[test]
fn a_bad_quest_step_stops_the_seed_before_anything_is_written() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("steps-bad");
    let extras = Extras {
        progress: vec![format!("{}=Step99", flow::SAGE_OF_SPIRIT)],
        ..Default::default()
    };
    let err = generate(&romfs, &dir, 7, &Settings::new(), &extras, &Run::silent()).unwrap_err();
    assert!(
        err.to_string()
            .contains(&format!("{}=Step99", flow::SAGE_OF_SPIRIT)),
        "{err:#}"
    );
    assert!(!dir.exists());
}

#[test]
fn a_logic_seed_keeps_each_spots_round_hero_and_rule() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("logic");
    // The game's own bridge and Bombchus' default cap (for the Spirit
    // trial), which a hand-built new game holds no word for.
    let new_game = NewGame {
        on: Words::of([Bridge::Vanilla.at(), Bombchus::Free.at()]),
        ..Default::default()
    };
    let report = shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
    let rounds: HashSet<u16> = (report.spots.iter().filter_map(|s| s.round))
        .chain(report.events.iter().map(|e| e.round))
        .collect();
    let last = rounds.iter().copied().max().unwrap();
    assert_eq!(
        rounds,
        (1..=last).collect(),
        "rounds count from 1 without gaps"
    );
    let heroes: Vec<&Spot> = report.spots.iter().filter(|s| s.hero).collect();
    assert!(!heroes.is_empty() && heroes.iter().all(|s| s.round.is_some()));
    assert!(report.spots.iter().any(|s| !s.need_items.is_empty()));
    for s in report.spots.iter().filter(|s| s.round.is_some()) {
        assert!(!s.need.is_empty(), "{} has no rule", s.name());
        assert!(s.need_items.iter().all(|i| s.need.contains(i.as_str())));
    }
    let text = report.spoiler(&[]);
    assert!(text.contains("\nWay of the Hero\n") && text.contains("\nPlaythrough\n  Round 1\n"));
}

#[test]
fn a_check_no_item_reaches_stays_vanilla_and_the_report_says_so() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    // Gerudo Valley's rock past the big bridge in the child's map: only an
    // adult crosses the bridge.
    const CHILD_ROCK: u64 = Check::GVNearBridgeChildRock.hash();
    let dir = scratch::dir("impossible");
    let settings =
        crate::settings::favorites::randomizer_and(Settings::from([(Setting::Rocks, true.into())]));
    let report = generate(
        &romfs,
        &dir,
        7,
        &settings,
        &Extras::default(),
        &Run::silent(),
    )
    .unwrap();
    let rock = (report.spots.iter())
        .find(|s| s.hash == CHILD_ROCK)
        .expect("a spot");
    assert!(rock.impossible && rock.kept, "{rock:?}");
    assert_eq!(rock.item, rock.vanilla);
    assert!(
        (report.spots.iter()).any(|s| !s.impossible && s.item != s.vanilla),
        "the rest still shuffle"
    );
    let text = report.spoiler(&[]);
    let (_, left) = (text.split_once(crate::generate::IMPOSSIBLE)).expect("the spoiler lists them");
    assert!(
        left.contains(&format!("{}: {}", rock.area_name, rock.name())),
        "{left}"
    );
}

#[test]
fn a_logic_seed_lists_what_link_starts_with() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("start");
    let sword = item::SWORD_KOKIRI.get();
    let new_game = NewGame {
        start: starting::Start::of(&[Item::KokiriSword]),
        on: Words::of([OpenForest::Open.at(), At::On(Setting::NoPickupTexts)]),
        defaults: crate::presets::expand(&[Setting::NoPickupTexts], &[]),
        ..NewGame::default()
    };
    let report = shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
    let held = |item: &str| report.start.items.iter().find(|h| h.item == item);
    let sword_held = held(sword).expect("the starting item is listed");
    assert!(
        sword_held.count == 1 && !sword_held.name.starts_with("Item_"),
        "{sword_held:?}"
    );
    // It names the check whose slot it left: the sword's own, here.
    let [from] = sword_held.from[..] else {
        panic!("{sword_held:?}")
    };
    let spot = report.spots.iter().find(|s| s.hash == from).unwrap();
    assert_eq!((spot.vanilla.as_str(), &sword_held.via), (sword, &None));
    let heart = held(item::OBJ_HEART.get()).expect("a preset's pickup is listed");
    assert!(heart.from.is_empty(), "{heart:?}");
    assert_eq!(heart.via.as_deref(), Some("No Pickup Texts"));
    assert!(
        report
            .start
            .settings
            .contains(&"Open Forest: Open".to_owned())
    );
}

/// Every bag in the pool, with the carpet merchant's sale a check holding
/// his own Bombchus, and not a check, where his shop sells them: each whole
/// seed writes.
#[test]
fn a_seed_with_every_starter_bag_writes() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("bags");
    let carpet = (gifts::GIFTS.iter())
        .find(|g| g.flow == actor::NPC_HYLIA_044_ADULT.flow())
        .unwrap();
    let bags = [Setting::ShuffleNutBag, Setting::ShuffleStickBag].map(At::On);
    let new_game = NewGame {
        bombchus: crate::settings::Bombchus::Bag,
        on: Words::of(bags.into_iter().chain(carpet.setting)),
        ..Default::default()
    };
    let own = Fixed::from([(carpet.hash(), carpet.item.to_string())]);
    let unsold = NewGame {
        on: Default::default(),
        ..new_game.clone()
    };
    shuffle(&romfs, &dir, 7, &Fixed::new(), &unsold, &Run::silent()).unwrap();
    let report = shuffle(&romfs, &dir, 7, &own, &new_game, &Run::silent()).unwrap();
    let dealt = |item: &str| report.spots.iter().any(|s| s.item == item);
    for bag in crate::bombchu_bags::BAGS {
        assert!(dealt(bag), "{bag}");
    }
    assert!(dealt(item::NUT_BAG_SMALL.get()) && dealt(item::STICK_BAG_SMALL.get()));
}

#[test]
fn a_met_zelda_seed_marks_her_three_checks_given_at_start() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    use crate::settings::Settings;
    let dir = scratch::dir("met-zelda");
    let on = [Setting::MetZelda, Setting::NpcGifts, Setting::Songs];
    let settings = Settings::from(on.map(|id| (id, true.into())));
    let new_game = crate::start_edits::new_game(&settings).unwrap();
    let report = shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
    let given: Vec<&Spot> = report.spots.iter().filter(|s| s.given).collect();
    assert_eq!(given.len(), 3, "{given:?}");
    let letter = item::ZELDA_LETTER.get();
    assert_eq!(given.iter().filter(|s| s.item == letter).count(), 1);
    assert_eq!(report.spots.iter().filter(|s| s.item == letter).count(), 1);
    assert!(report.spots.iter().all(|s| s.item != item::WEIRD_EGG.get()));
    assert!(report.spoiler(&[]).contains(" (given at start)\n"));
}

#[test]
fn a_listed_check_is_marked_excluded_on_its_spot_and_in_the_report() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let settings = crate::settings::favorites::randomizer();
    let first = generate(
        &romfs,
        &scratch::dir("exclude-first"),
        7,
        &settings,
        &Extras::default(),
        &Run::silent(),
    )
    .unwrap();
    assert!(first.spots.iter().all(|s| !s.excluded), "no list, no mark");
    let listed: Vec<&Spot> = (first.spots.iter())
        .filter(|s| !s.impossible && !s.kept && crate::check_names::of(s.hash).is_some())
        .take(3)
        .collect();
    assert_eq!(listed.len(), 3);
    let names: Vec<String> = (listed.iter())
        .filter_map(|s| crate::check_names::of(s.hash).map(str::to_owned))
        .collect();
    let extras = Extras {
        exclude: names.clone(),
        ..Default::default()
    };
    let report = generate(
        &romfs,
        &scratch::dir("exclude-listed"),
        7,
        &settings,
        &extras,
        &Run::silent(),
    )
    .unwrap();
    let marked: HashSet<u64> = (report.spots.iter())
        .filter(|s| s.excluded)
        .map(|s| s.hash)
        .collect();
    assert_eq!(marked, listed.iter().map(|s| s.hash).collect());
    let mut said = report.excluded.clone();
    said.sort();
    let mut names = names;
    names.sort();
    assert_eq!(said, names, "the report lists the same checks");
}

/// `kill-tricky-door` is only `smash`, which reads as its items: the
/// word naming it gives way too, so no card asks to kill a Tricky
/// Door where a boulder or the hiding hole's cover stands.
#[test]
fn a_word_that_only_names_a_shorthand_reads_as_its_items() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let every = crate::impossible::every_kind();
    let extras = Default::default();
    let spawns = Default::default();
    let new_game = crate::generate::known_game(&romfs, 1, &every, &extras, &[], &spawns).unwrap();
    let (world, words) = crate::generate::world_of(&romfs, &new_game).unwrap();
    let reads: Vec<String> = (world.locations.iter())
        .map(|l| words.texts(&[(&l.need, world.places[l.place].1)]).0)
        .filter(|t| t.contains("Tricky Door"))
        .collect();
    assert!(reads.is_empty(), "{reads:?}");
}
