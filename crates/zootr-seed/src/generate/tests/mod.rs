use oot_api::{Check, Placement, SageOfSpirit};
use ounce_formats::{Flowchart, Link};

use std::collections::HashMap;

use super::write::flows_alone;
use crate::checks::Dropped;
use crate::events::Flows;
use crate::flows::Rewrites;
use crate::known::flow;
use crate::settings::{NewGame, Setting, Words};
use crate::shuffle::Fixed;
use crate::vocab::Item;
use crate::{opening, starting};

mod seed;
mod skips;
mod table;
mod twins;

#[test]
fn grants_land_on_top_of_the_intro_skip() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let mut new_game = NewGame {
        skips: crate::settings::Skips {
            intro: true,
            ..Default::default()
        },
        randomized: true,
        ..Default::default()
    };
    let rel = crate::flows::rel(opening::OPENING);
    let parse = |r: &Rewrites| Flowchart::parse(&r[&rel]).unwrap().unwrap();
    let all = Flows::shared(&romfs).unwrap();
    let flows = |new_game: &NewGame| {
        let new_game = new_game.clone().into();
        flows_alone(&romfs, &all, &new_game, &HashMap::new())
    };
    let skipped = parse(&flows(&new_game).unwrap().0);
    assert_ne!(
        skipped,
        crate::flows::load(&romfs, opening::OPENING)
            .unwrap()
            .unwrap()
    );
    new_game.start = starting::Start::of(&[Item::KokiriSword, Item::Boomerang]);
    let both = parse(&flows(&new_game).unwrap().0);
    let save = crate::flows::only(&both, opening::AUTOSAVE).unwrap();
    // A randomizer's opening moves the Sage of Fire quest last, just before the save
    // (`goron_door`): the grants land before that.
    let last = |f: &Flowchart| {
        let [Link::Next(step)] = f.links_to(save)[..] else {
            panic!("one event before the autosave")
        };
        step
    };
    let step = last(&skipped);
    let callers = skipped.links_to(step);
    // The grid's order: the Boomerang's cell comes before the sword's.
    let [sword, boomerang] = crate::flows::running(&both, crate::flows::GRANT)[..] else {
        panic!("two grants")
    };
    assert_eq!(both.links_to(boomerang), callers);
    // Each grant goes on through its one-frame wait.
    let after_wait = |e: u16| {
        let [Link::Next(wait)] = both.links_to(e)[..] else {
            panic!("event {e} has one caller")
        };
        both.links_to(wait)
    };
    assert_eq!(after_wait(sword), [Link::Next(boomerang)]);
    assert_eq!(after_wait(last(&both)), [Link::Next(sword)]);
    assert_eq!(both.entry_points, skipped.entry_points);
    for (i, e) in (0u16..).zip(&skipped.events) {
        let runs_step = callers
            .iter()
            .any(|l| matches!(l, Link::Next(e) | Link::Branch(e, _) | Link::Join(e) if *e == i));
        if !runs_step && i != step {
            assert_eq!(
                both.events[i as usize], *e,
                "the skip left {} alone",
                e.name
            );
        }
    }
}

#[test]
fn a_moved_card_and_a_started_quest_write_their_flows_with_the_rest() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let new_game = NewGame {
        randomized: true,
        start: starting::Start::of(&[Item::KokiriSword]),
        progress: vec![crate::steps::named(SageOfSpirit::Step02)],
        ..Default::default()
    };
    let card = HashMap::from([(1, Dropped::from(crate::carpenters::CARD))]);
    let all = Flows::shared(&romfs).unwrap();
    let (rewrites, _) = flows_alone(&romfs, &all, &new_game.into(), &card).unwrap();
    for name in [opening::OPENING, flow::GET_POUCH_CONTENT, flow::NPC_COMMON] {
        let data = &rewrites[&crate::flows::rel(name)];
        let flow = Flowchart::parse(data).unwrap().unwrap();
        assert_eq!(Flowchart::parse(&flow.to_bytes()).unwrap().unwrap(), flow);
    }
    // Magic apart rewrites the get window's meter check, so a plain seed
    // here keeps the game's meter.
    let plain = NewGame::default();
    let (rewrites, _) = flows_alone(&romfs, &all, &plain.into(), &HashMap::new()).unwrap();
    assert!(!rewrites.contains_key(&crate::flows::rel(flow::GET_POUCH_CONTENT)));
}

#[test]
fn blue_warps_keep_age_with_the_adult_deku_tree() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let all = Flows::shared(&romfs).unwrap();
    let rel = crate::flows::rel(crate::blue_warps::FLOW);
    let warp = |new_game: &NewGame| {
        let new_game = new_game.clone().into();
        let (rewrites, _) = flows_alone(&romfs, &all, &new_game, &HashMap::new()).unwrap();
        rewrites.get(&rel).cloned()
    };
    let mut new_game = NewGame::default();
    let off = warp(&new_game);
    new_game.on.insert(Setting::AdultDekuTree);
    assert_ne!(warp(&new_game), off);
}

#[test]
fn the_pool_uses_one_check_per_linked_rock_and_excludes_missable_holders() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let game = NewGame {
        on: Words::of([Setting::Rocks, Setting::Pots, Setting::Crates]),
        ..NewGame::default()
    };
    let checks = crate::holders::roster::dealt(&romfs, &game).unwrap();
    let fixed = Fixed::new();
    let deal = crate::shuffle::deal(&checks, &fixed, &game).unwrap();
    let hashes: std::collections::HashSet<_> = deal.free.iter().map(|c| c.hash).collect();
    for hash in [
        Placement::KFRockCircleChildRock2,
        Placement::KFRockCircleAdultRock2,
        Placement::KFRockCircleAdultRock1,
        Placement::DMTAboveSignpostsLateRock2,
        Placement::GCMiddleFloorAdultBoulder,
        Placement::HFMarshGrottoAdultCrate,
        Placement::GanonsCastleEscapePot8,
        Placement::ForestTempleUpperStalfosRefillPot,
    ]
    .map(|p| p.hash())
    {
        assert!(!hashes.contains(&hash), "extra check {hash}");
    }
    for hash in [
        Check::KFRockCircleChildRock1,
        Check::KFRockCircleRock7,
        Check::DMTAboveSignpostsRock2,
        Check::GCMiddleFloorChildBoulder,
        Check::GanonsCastleBarrierPot1,
        Check::GanonsCastleTowerPot1,
    ]
    .map(|p| p.hash())
    {
        assert!(hashes.contains(&hash), "missing check {hash}");
    }
}
