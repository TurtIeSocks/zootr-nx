//! The bridge and Ganon's Boss Key: a goal's seed writes its program, the
//! grant's entry and the castle's key copy, and a seed without one keeps
//! the vanilla step. What waits for a boss in a seed that opens its area
//! early.

use oot_api::{DefeatGanon, Placement};
use ounce_formats::BymlDoc;

use super::{Fixed, NewGame, Run, shuffle};
use crate::known::{field, flag, flow, map};
use crate::settings::{AdultJabu, Setting, Words};
use crate::{bridge, checks, gamedata};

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
        let copy = crate::keys::boss_copy(crate::dungeon::Dungeon::GanonsCastle);
        let goal = gd.expr(crate::saved::GANONS_BOSS_KEY_DUE.name()).unwrap();
        (
            goal.expect("every seed adds the key's goal"),
            flow.start(&grants).is_ok_and(|main| {
                // Link holds the copy up, as a gift does.
                let main = &flow.events[main as usize].kind;
                let ounce_formats::EventKind::SubFlow { params, .. } = main else {
                    panic!("{grants} doesn't call the get: {main:?}")
                };
                crate::flows::param(params, crate::known::field::ACTOR_NAME.get()) == Some(&copy)
            }),
            dir.join("romfs")
                .join(ounce_romfs::pack_file(&copy))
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

/// A thawed fountain's own actors stop waiting for Morpha. Jabu, put there
/// once she's beaten, still waits: the thaw took his gate for one of the
/// fountain's, found more of them than the game has, and refused the seed.
#[test]
fn jabu_waits_for_morpha_in_a_thawed_fountain() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("thawed-jabu");
    let new_game = NewGame {
        on: Words::of([Setting::ZorasDomainThawed]),
        adult_jabu: AdultJabu::AfterMorpha,
        ..Default::default()
    };
    shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
    let fountain = format!("{}_", map::ZORA_FOUNTAIN_ADULT.get());
    let gate = (checks::banc_files(&romfs).unwrap().iter())
        .filter(|rel| rel.contains(&fountain) && dir.join("romfs").join(rel).is_file())
        .find_map(|rel| {
            let doc = BymlDoc::parse(&crate::game::read_built(&romfs, &dir, rel)).unwrap();
            let door = (checks::actors(&doc.root).unwrap().iter())
                .find(|a| checks::hash_of(a) == Some(Placement::ZFJabuDoor.hash()))?;
            let gate = door.as_map().unwrap().get("Presence").unwrap();
            Some(
                checks::str_field(gate, field::FLAG_NAME)
                    .unwrap()
                    .to_owned(),
            )
        });
    let sage = flag::SAGE_OF_WATER_IS_COMPLETED_EXP.get();
    assert_eq!(gate.as_deref(), Some(sage));
}
