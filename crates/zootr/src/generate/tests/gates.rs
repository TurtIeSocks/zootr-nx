//! The bridge and Ganon's Boss Key: a goal's seed writes its program, the
//! grant's entry and the castle's key copy, and a seed without one keeps
//! the vanilla step.

use oot_api::DefeatGanon;
use ounce_formats::BymlDoc;

use super::{Fixed, NewGame, Run, shuffle};
use crate::known::flow;
use crate::{bridge, gamedata};

#[test]
fn the_medallion_bridge_starts_armed_and_keeps_its_step() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("bridge-gen");
    let on = NewGame {
        bridge: crate::settings::Bridge::SixMedallions,
        ..Default::default()
    };
    let report = shuffle(&romfs, &dir, 7, &Fixed::new(), &on, &Run::silent()).unwrap();
    let edits = &report.written.defaults;
    let quest = format!("{}: ", crate::steps::saved(flow::DEFEAT_GANON));
    let armed = format!("-> {}", DefeatGanon::Step01.name());
    assert!((edits.iter()).any(|d| d.starts_with(&quest) && d.ends_with(&armed)));
    assert!(
        dir.join("romfs")
            .join(crate::flows::rel(flow::ALL_SAGE))
            .is_file()
    );
    let data = crate::game::read_built(&romfs, &dir, gamedata::PATH);
    let mut doc = BymlDoc::parse(&data).unwrap();
    let gd = crate::gamedata::GameData::load(&romfs).unwrap();
    let goal = crate::goals::Goal::parse("6 of medallions").unwrap();
    assert!(
        bridge::need_goal(&mut doc.root, &gd, &goal).is_err(),
        "already edited"
    );
}

#[test]
fn the_gates_write_their_goals() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let gate = |name: &str, new_game: &NewGame| {
        let dir = scratch::dir(name);
        shuffle(&romfs, &dir, 7, &Fixed::new(), new_game, &Run::silent()).unwrap();
        let data = crate::game::read_built(&romfs, &dir, gamedata::PATH);
        let gd = crate::gamedata::GameData::parse(&data).unwrap();
        let flow = crate::game::read_built(&romfs, &dir, &crate::flows::rel(crate::steps::BANC));
        let flow = ounce_formats::Flowchart::parse(&flow).unwrap().unwrap();
        let grants = crate::steps::arg(zootr_hook::goal_key::EVENT);
        let copy = crate::key_tints::boss(crate::keys::castle());
        let goal = gd.expr(zootr_hook::goal_key::GOAL.0).unwrap();
        (
            goal.expect("every seed adds the key's goal"),
            (flow.entry_points.iter().find(|e| e.name == grants)).map(|e| {
                // Link holds the copy up, as a gift does.
                let main = &flow.events[e.main.unwrap() as usize].kind;
                let ounce_formats::EventKind::SubFlow { params, .. } = main else {
                    panic!("{grants} doesn't call the get: {main:?}")
                };
                crate::flows::param(params, crate::known::field::ACTOR_NAME.get()) == Some(&copy)
            }) == Some(true),
            dir.join("romfs")
                .join(ounce_formats::pack_file(&copy))
                .is_file(),
            gd.expr(bridge::ARMED_UNTIL).unwrap().unwrap(),
        )
    };
    let (goal, grants, copy, bridge) = gate("gates-off", &NewGame::default());
    assert!(!grants && !copy, "Keys leaves the key to keys");
    assert!(goal.contains("&& !"), "false with no goal: {goal}");
    assert!(
        !bridge.contains("|| !("),
        "Vanilla keeps its step: {bridge}"
    );
    let on = NewGame {
        bridge: crate::settings::Bridge::Custom,
        bridge_custom: "1 of medallions".into(),
        ganons_boss_key: crate::settings::GanonsBossKey::SixMedallions,
        ..Default::default()
    };
    let (goal, grants, copy, bridge) = gate("gates-on", &on);
    assert!(grants && copy, "a goal grants the castle's copy");
    assert_eq!(goal.matches(" > 0").count(), 6, "{goal}");
    assert_eq!(
        bridge.matches(" > 0").count(),
        6,
        "1 of 6 is an any: {bridge}"
    );
    assert!(bridge.contains(" || "), "{bridge}");
}
