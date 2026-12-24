//! The gates a seed moves: the bridge, Ganon's boss key, and what waits for
//! a boss in an area a setting opens early.

use oot_api::{DefeatGanon, Placement};
use ounce_formats::EventKind;
use ounce_romfs::pack_file;
use zootr_edits::bridge;
use zootr_game::known::{field, flag, flow, map, module};
use zootr_game::{checks, flows, graphs, saved, world};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::{keys, steps};
use zootr_logic::holders::gifts;

use crate::written::{self, Mod};

/// The key's goal in `seed`, and what it gives once it holds.
fn boss_key(seed: &Mod) -> (String, Option<String>) {
    let goal = (seed.game_data()).expr(saved::GANONS_BOSS_KEY_DUE.name());
    let flow = seed.flow(steps::BANC);
    let given = flow.start(&steps::arg(zootr_hook::goal_key::EVENT)).ok();
    // Link holds the key up, as he does a gift.
    let given = given.map(|main| match &flow.events[usize::from(main)].kind {
        EventKind::SubFlow { params, .. } => {
            let item = flows::param(params, field::ACTOR_NAME.get());
            item.expect("an item to get").to_owned()
        }
        other => panic!("{other:?} doesn't call the get"),
    });
    (
        goal.unwrap().expect("every seed adds the key's goal"),
        given,
    )
}

#[test]
fn ganons_boss_key_is_given_by_its_goal() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let copy = keys::boss_copy(Dungeon::GanonsCastle);
    let (goal, given) = boss_key(every);
    assert_eq!(goal.matches(" > 0").count(), 6, "{goal}");
    assert_eq!(given.as_deref(), Some(copy.get()));
    assert!(every.wrote(&pack_file(&copy)));
    let (goal, given) = boss_key(off);
    assert!(goal.contains("&& !"), "false with no goal: {goal}");
    assert_eq!(given, None);
    assert!(!off.wrote(&pack_file(&copy)));
}

#[test]
fn the_bridge_waits_on_its_goal() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let waits = |seed: &Mod| seed.game_data().expr(bridge::ARMED_UNTIL).unwrap().unwrap();
    let (goal, vanilla) = (waits(every), waits(off));
    assert_eq!(goal.matches(" > 0").count(), 6, "1 of 6 is an any: {goal}");
    assert!(goal.contains(" || "), "{goal}");
    assert!(!vanilla.contains("|| !("), "{vanilla}");
    // The step that arms it, from the start.
    let quest = format!("{}: ", steps::saved(flow::DEFEAT_GANON));
    let armed = format!("-> {}", DefeatGanon::Step01.name());
    let arms = |seed: &Mod| {
        let mut edits = seed.report.written.defaults.iter();
        edits.any(|d| d.starts_with(&quest) && d.ends_with(&armed))
    };
    assert!(arms(every) && !arms(off));
    // The bridge's own graph, which only a randomizer edits.
    let graph = graphs::logic(module::GERUDO_VALLEY_ADULT_PREFAB_9E43);
    assert!(every.wrote(&graph) && !off.wrote(&graph));
    // The Light Arrows scene would move it back to the step.
    let moved = |seed: &Mod| {
        let flow = seed.flow(flow::ALL_SAGE);
        let scene = flow::MARKET_ADULT_FIELD_GET_ARROW_LIGHT;
        let reached = flows::reachable(&flow, scene).unwrap();
        let moves = steps::moves_to(&flow, DefeatGanon::Step01);
        moves.iter().any(|e| reached.contains(e))
    };
    assert!(!moved(every) && moved(off));
}

/// A thawed fountain's own actors stop waiting for Morpha. Jabu, put there
/// once she's beaten, still waits: the thaw once took his gate for one of
/// the fountain's, found more of them than the game has, and refused the
/// seed.
#[test]
fn jabu_waits_for_morpha_in_a_thawed_fountain() {
    let Some(every) = written::every() else {
        return;
    };
    let fountain = format!("{}_", map::ZORA_FOUNTAIN_ADULT.get());
    let maps = checks::banc_files(&every.romfs).unwrap();
    let gate = (maps.iter())
        .filter(|rel| rel.contains(&fountain) && every.wrote(rel))
        .find_map(|rel| {
            let doc = every.byml(rel);
            let mut actors = checks::actors(&doc.root).unwrap().iter();
            let door = actors.find(|a| checks::hash_of(a) == Some(Placement::ZFJabuDoor.hash()))?;
            Some(world::presence_of(door)?.flag)
        });
    let sage = flag::SAGE_OF_WATER_IS_COMPLETED_EXP.get();
    assert_eq!(gate.as_deref(), Some(sage));
}

/// A gift given in a cut scene is given by what stands in for the scene once
/// it's skipped, so only a seed playing them writes theirs.
#[test]
fn every_gift_dealt_has_its_flow() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let dealt = |seed: &'static Mod| {
        gifts::GIFTS.iter().filter(|g| {
            let spot = seed.report.spots.iter().find(|s| s.hash == g.hash());
            spot.is_some_and(|s| s.item != s.vanilla)
        })
    };
    let in_scene = |g: &&gifts::Gift| g.flow.starts_with("Dm_");
    let talks: Vec<_> = dealt(every).filter(|g| !in_scene(g)).collect();
    assert!(talks.len() > 30, "{}", talks.len());
    for gift in talks {
        assert!(every.wrote_flow(gift.flow), "{}", gift.giver);
    }
    // Saria's and Zelda's.
    for gift in &gifts::GIFTS[..2] {
        assert!(!off.wrote_flow(gift.flow), "{}", gift.giver);
    }
    let Some(first) = written::first_build() else {
        return;
    };
    let scenes: Vec<_> = dealt(first).filter(in_scene).collect();
    assert!(scenes.len() > 15, "{}", scenes.len());
    for gift in scenes {
        let spot = first.report.spots.iter().find(|s| s.hash == gift.hash());
        let item = &spot.unwrap().item;
        assert!(first.wrote_flow(gift.flow), "{}", gift.giver);
        // Darunia's is given by what calls his dance.
        let by = match gift.how {
            gifts::How::Later { caller, .. } => caller,
            _ => gift.flow,
        };
        let flow = first.flow(by);
        let gives = flows::strings(&flow).iter().any(|s| s.contains(item));
        assert!(gives, "{} doesn't give {item}", gift.giver);
    }
}
