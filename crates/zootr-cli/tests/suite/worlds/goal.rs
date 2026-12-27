use std::slice;

use zootr_game::known::{ItemName, map, ours};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{
    At, Bombchus, Bridge, NewGame, Setting, Settings, SilverRupees, Trials, Words,
};
use zootr_ids::vocab::{Beat, Item};
use zootr_logic::holders::silver;
use zootr_logic::keys;
use zootr_logic::rules::{Have, MEDALLIONS, holding};

use super::*;

/// What the tower's climb asks past the trials, the collapse's
/// Longshot and bombs included.
const CLIMB: [Item; 6] = [
    Item::MagicMeter,
    Item::Bow,
    Item::LightArrows,
    Item::MasterSword,
    Item::Longshot,
    Item::BombBag,
];

/// One way through each trial: Forest and Shadow share the Hover
/// Boots, Shadow, Fire and Light the Golden Gauntlets, Spirit and
/// Light the Hookshot. The Forest wants Din's Fire or Fire Arrows.
const TRIALS: [Item; 10] = [
    Item::HoverBoots,
    Item::DinsFire,
    Item::Bottle,
    Item::MegatonHammer,
    Item::GoldenGauntlets,
    Item::LensOfTruth,
    Item::Hookshot,
    Item::MirrorShield,
    Item::BombchusSmall,
    Item::Longshot,
];

#[test]
fn the_bridge_needs_what_its_setting_says() {
    if no_names() {
        return;
    }
    let mut bosses = Have::default();
    bosses.add(&Beat::BongoBongo.id());
    bosses.add(&Beat::Twinrova.id());
    let medallions = holding(&[
        Item::ForestMedallion,
        Item::FireMedallion,
        Item::WaterMedallion,
        Item::ShadowMedallion,
        Item::SpiritMedallion,
        Item::LightMedallion,
    ]);
    let up = |bridge: Bridge, have: &Have| {
        let new_game = NewGame {
            bridge,
            bridge_custom: "1 of medallions".into(),
            ..Default::default()
        };
        let world = world_of(&new_game);
        assert!(!adult_edges(&world, map::MARKET_ADULT, map::GANON_CASTLE).is_empty());
        // The bridge spans the pit inside the grounds, so the walk is
        // from the Market's door to the castle's, by those maps alone.
        let on = |i: usize, map: &str| {
            let (node, era) = &world.places[i];
            *era == Era::Adult && in_map(node, map)
        };
        let (market, castle) = (map::MARKET_ADULT, map::INSIDE_GANON_CASTLE);
        let walk = |i| on(i, market) || on(i, map::GANON_CASTLE) || on(i, castle);
        let from: Vec<usize> = (0..world.places.len()).filter(|&i| on(i, market)).collect();
        let seen = world.seen_in(&from, &walk, have);
        (0..seen.len()).any(|i| seen[i] && on(i, castle))
    };
    let none = Have::default();
    assert!(up(Bridge::Vanilla, &bosses));
    assert!(!up(Bridge::Vanilla, &medallions) && !up(Bridge::Vanilla, &none));
    assert!(up(Bridge::SixMedallions, &medallions));
    assert!(!up(Bridge::SixMedallions, &bosses) && !up(Bridge::SixMedallions, &none));
    let forest = holding(&[Item::ForestMedallion]);
    assert!(up(Bridge::Custom, &forest) && !up(Bridge::Custom, &none));
    assert!(up(Bridge::Open, &none));
}

/// The trials' silver rupees, each taken: vanilla rupees are flags logic
/// sets once Link reaches them, never items held.
fn taken_rupees() -> Vec<String> {
    let book = Book::built_in().unwrap();
    (silver::numbered())
        .filter(|(_, p)| p.map == map::INSIDE_GANON_CASTLE.get())
        .flat_map(|(_, p)| book.rupees_of(&p.slug))
        .collect()
}

#[test]
fn all_six_trials_need_each_trials_items_and_done_only_the_climb() {
    if no_names() {
        return;
    }
    let (climb, trials) = (CLIMB, TRIALS);
    // Bombchus at their default cap, as a new game's settings have it.
    let chus = Bombchus::Free.at();
    // Holding every dungeon key, as keys from the start give: the tower's
    // boss door asks for Ganon's Castle's.
    let taken = taken_rupees();
    let tower = |trials: Trials, have: &Have| {
        let mut have = have.clone();
        keys::SINGLES.iter().for_each(|k| have.add(k));
        taken.iter().for_each(|w| have.set(w));
        let have = &have;
        let world = world(&[trials.at(), chus]);
        // The castle is live: the trials gate the lobby's way up the tower.
        let room = |n: u32| format!("{}#{n:02}", map::INSIDE_GANON_CASTLE);
        let edges = adult_edges(&world, &room(1), &room(19));
        assert!(!edges.is_empty());
        let goal = world.goal.iter().any(|(_, n)| n.met(have, Era::Adult));
        (edges.iter().any(|e| e.need.met(have, Era::Adult)), goal)
    };
    assert_eq!(tower(Trials::Done, &holding(&climb)), (true, true));
    for drop in [Item::Longshot, Item::BombBag] {
        let short: Vec<Item> = climb.iter().copied().filter(|i| *i != drop).collect();
        assert_eq!(
            tower(Trials::Done, &holding(&short)),
            (true, false),
            "the collapse: {drop}"
        );
    }
    assert_eq!(tower(Trials::AllSix, &holding(&climb)), (false, false));
    let all = [&climb[..], &trials[..]].concat();
    assert_eq!(tower(Trials::AllSix, &holding(&all)), (true, true));
    // The Longshot is a Hookshot too, so the Hookshot goes with it.
    let hooks = [Item::Hookshot, Item::Longshot];
    let drops = (trials.iter().filter(|i| **i != hooks[0])).map(slice::from_ref);
    for drop in drops.chain([&hooks[..]]) {
        let less: Vec<Item> = all.iter().copied().filter(|i| !drop.contains(i)).collect();
        assert_eq!(
            tower(Trials::AllSix, &holding(&less)),
            (false, false),
            "{drop:?}"
        );
    }
}

/// The exit into his stage stands at the top of the tower, so a win asks
/// for the way up: each floor's enemies beaten.
#[test]
fn a_win_waits_for_the_towers_floors() {
    if no_names() {
        return;
    }
    let world = world(&[Trials::Done.at(), Bridge::Open.at()]);
    let top = format!("{}#63", map::INSIDE_GANON_CASTLE);
    for (at, _) in &world.goal {
        assert_eq!(world.places[*at].0, top);
    }
    let mut have = Have::default();
    world.items().iter().for_each(|i| have.add(i));
    assert!(!world.beaten(&have), "every item, and no floor cleared");
    assert!(world.beaten(&world.play(&have, &Default::default()).have));
}

/// With the silver rupees moved, all six trials want the four trials'
/// rupees too.
#[test]
fn all_six_trials_need_the_four_trials_silver_rupees_when_they_move() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Trials::AllSix.at(), Bombchus::Free.at()]),
        silver_rupees: SilverRupees::Shuffled,
        ..Default::default()
    };
    let world = world_of(&new_game);
    let mut have = holding(&[&CLIMB[..], &TRIALS[..]].concat());
    keys::SINGLES.iter().for_each(|k| have.add(k));
    let beaten = |have: &Have| world.goal.iter().any(|(_, n)| n.met(have, Era::Adult));
    assert!(!beaten(&have), "without the trials' rupees");
    let castle = silver::numbered().filter(|(_, p)| p.map == map::INSIDE_GANON_CASTLE.get());
    for (nn, _) in castle {
        (0..silver::PER_PUZZLE).for_each(|_| have.add(&silver::rupee(nn)));
    }
    assert!(beaten(&have));
}

/// With the trials' doors barred, the tower waits on every medallion, unless
/// its barrier is down from the start.
#[test]
fn barred_trials_ask_for_every_medallion() {
    if no_names() {
        return;
    }
    let taken = taken_rupees();
    let on = At::On(Setting::TrialsNeedMedallions);
    let world = |trials: Trials| world(&[trials.at(), Bombchus::Free.at(), on]);
    let beaten = |world: &World, medallions: &[&ItemName]| {
        let mut have = holding(&[&CLIMB[..], &TRIALS[..]].concat());
        keys::SINGLES.iter().for_each(|k| have.add(k));
        taken.iter().for_each(|w| have.set(w));
        medallions.iter().for_each(|m| have.add(m));
        world.goal.iter().any(|(_, n)| n.met(&have, Era::Adult))
    };
    let barred = world(Trials::AllSix);
    assert!(beaten(&barred, &MEDALLIONS));
    for lacked in MEDALLIONS {
        let rest: Vec<_> = (MEDALLIONS.into_iter()).filter(|m| *m != lacked).collect();
        assert!(!beaten(&barred, &rest), "without {lacked}");
    }
    assert!(beaten(&world(Trials::Done), &[]), "the barrier is down");
}

/// With Ganon's soul shuffled, the same climb is no win without it.
#[test]
fn ganondorf_waits_for_his_soul_only_when_its_shuffled() {
    if no_names() {
        return;
    }
    let mut have = holding(&CLIMB);
    have.add(&keys::boss_copy(Dungeon::GanonsCastle));
    let beaten = |setting: Setting, have: &Have| {
        let settings = Settings::new()
            .with(setting, true)
            .with(Setting::GanonsTrials, Trials::Done);
        let shuffled = NewGame::from_settings(&settings).unwrap();
        assert!(shuffled.on.has(Trials::Done));
        let new_game = NewGame {
            on: shuffled.on,
            ..NewGame::rings()
        };
        let world = world_of(&new_game);
        world.goal.iter().any(|(_, n)| n.met(have, Era::Adult))
    };
    let soul = Setting::ShuffleGanonsSoul;
    assert!(beaten(Setting::ShuffleBossSouls, &have));
    assert!(!beaten(soul, &have), "without his soul");
    have.add(ours::name::SOUL_GANON);
    assert!(beaten(soul, &have));
}

#[test]
fn ganondorf_waits_for_ganons_castle_boss_key() {
    if no_names() {
        return;
    }
    // The trials done, so the climb is all the rest the goal needs.
    let new_game = NewGame {
        on: Words::of([Trials::Done]),
        ..NewGame::rings()
    };
    let world = world_of(&new_game);
    let climb = || holding(&CLIMB);
    let beaten = |keys: &[ItemName]| {
        let mut have = climb();
        keys.iter().for_each(|k| have.add(k));
        world.goal.iter().any(|(_, n)| n.met(&have, Era::Adult))
    };
    let castle = Dungeon::GanonsCastle;
    let (boss, ring) = (keys::boss_copy(castle), keys::ring(castle));
    assert!(beaten(&[boss, ring]));
    assert!(!beaten(&[ring]), "the tower's boss key door");
    // The castle's one small key opens the Light Trial's door, which
    // the tower doesn't wait on once the trials are done.
    assert!(beaten(&[boss]), "the tower asks no small key");
}
