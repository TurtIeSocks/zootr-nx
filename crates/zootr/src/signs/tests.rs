use std::collections::{BTreeMap, HashMap};

use ounce_formats::{Byml, BymlDoc, EventKind, Flowchart};

use super::*;
use crate::checks::Drop;
use crate::flows::{Rewrites, param, reachable};
use crate::game::dev_dump;
use crate::gifts::levels;
use crate::known::{actor, field};
use crate::rsdb;

fn signs() -> Option<(Romfs, Vec<Sign>)> {
    let romfs = dev_dump()?;
    let signs = find(&romfs).unwrap();
    Some((romfs, signs))
}

#[test]
fn every_readable_sign_but_the_puzzle_s_is_a_check() {
    let Some((romfs, signs)) = signs() else {
        return;
    };
    assert_eq!(
        signs.len(),
        114,
        "126 readable placements, less the puzzle's 12"
    );
    assert!(signs.iter().all(|s| s.row != **PUZZLE));
    let hashes: std::collections::BTreeSet<u64> = signs.iter().map(|s| s.hash).collect();
    assert_eq!(hashes.len(), signs.len(), "one check per hash");
    // Every sign actor is placed somewhere readable.
    for a in SIGNS {
        assert!(signs.iter().any(|s| s.actor == *a), "{a}");
    }
    assert_eq!(dealt(&romfs, true).unwrap().len(), signs.len());
}

#[test]
fn the_setting_off_deals_no_sign() {
    let Some(romfs) = dev_dump() else { return };
    assert!(dealt(&romfs, false).unwrap().is_empty());
}

/// [`give`] dealing every sign `item`, its flows rewritten.
fn give_all(romfs: &Romfs, signs: &[Sign], item: &str) -> Rewrites {
    let model = levels::model(&crate::events::Flows::shared(romfs).unwrap()).unwrap();
    let level = levels::Level {
        model: &model,
        lines: crate::progressive::Lines::default(),
    };
    let drops: HashMap<u64, Drop> = (signs.iter())
        .map(|s| (s.hash, Drop::from(item.to_owned())))
        .collect();
    let mut rewrites = Rewrites::new();
    give(romfs, &mut rewrites, signs, &drops, level).unwrap();
    rewrites
}

/// Each rewritten flow, parsed.
fn charts(rewrites: &Rewrites) -> BTreeMap<String, Flowchart> {
    (rewrites.iter())
        .map(|(rel, data)| {
            let name = crate::flows::name_of(rel).unwrap().to_owned();
            let chart = crate::flows::parse(&name, data).unwrap();
            (name, chart)
        })
        .collect()
}

/// The held-up gets `entry` of `flow` reaches, by the item each names.
fn gets(flow: &Flowchart, entry: &str) -> Vec<String> {
    (reachable(flow, entry).unwrap().into_iter())
        .filter_map(|e| match &flow.events[e as usize].kind {
            EventKind::SubFlow {
                entry_point,
                params,
                ..
            } if entry_point == crate::known::flow::GET_IN_EVENT_NOT_TURN_NOT_NPC.get() => {
                param(params, field::ACTOR_NAME).map(str::to_owned)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn each_sign_s_read_holds_up_its_item_and_the_vanilla_reads_stay() {
    let Some((romfs, signs)) = signs() else {
        return;
    };
    let item = actor::OBJ_HEART_PIECE.get();
    let charts = charts(&give_all(&romfs, &signs, item));
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
    for sign in &signs {
        let (flow, entry) = crate::standins::target(&events, &sign.row).unwrap();
        let chart = &charts[&flow];
        assert!(gets(chart, &entry).is_empty(), "{flow}/{entry} grants");
        // Its copies hold up its item, once a read, in whichever flows
        // the read goes through.
        let suffix = format!("_Rando_{}", sign.hash);
        let held: usize = (charts.values())
            .flat_map(|c| {
                let own = c.entry_points.iter().map(|e| e.name.as_str());
                let own = own.filter(|n| *n == sign.event() || n.ends_with(&suffix));
                own.map(|n| gets(c, n).len()).collect::<Vec<_>>()
            })
            .sum();
        assert!(held > 0, "{} ({}) grants nothing", sign.hash, sign.row);
        assert!(
            chart.entry_points.iter().any(|e| e.name == sign.event()),
            "{flow} has no {}",
            sign.event()
        );
    }
}

#[test]
fn a_back_side_read_grants_nothing() {
    let Some((romfs, signs)) = signs() else {
        return;
    };
    let charts = charts(&give_all(&romfs, &signs, actor::OBJ_HEART_PIECE.get()));
    let wood = &charts[crate::known::flow::SIGNBOARD_WOOD.get()];
    assert!(gets(wood, crate::known::flow::READ_BACK_SIDE).is_empty());
    // A copy of the front-only read still turns to the back side's line.
    let front = signs
        .iter()
        .find(|s| s.row == **crate::known::flow::SIGNBOARD_CHECK_ONLY_FRONT);
    let front = front.expect("a front-only sign");
    let copy = wood
        .entry_points
        .iter()
        .find(|e| e.name == front.event())
        .unwrap();
    let calls = (reachable(wood, &copy.name).unwrap().into_iter())
        .filter(|&e| {
            matches!(&wood.events[e as usize].kind,
                EventKind::SubFlow { entry_point, .. } if entry_point == crate::known::flow::READ_BACK_SIDE.get())
        })
        .count();
    assert!(calls > 0, "the back side's line is gone");
}

#[test]
fn a_dealt_sign_reads_by_its_own_row_and_its_twin_by_the_vanilla() {
    needs_names!();
    let sign = Sign {
        actor: actor::OBJ_KOKIRI_SIGNBOARD_A_01.get().into(),
        file: "Banc/Fake/FakeForest_Child_Dynamic.bcett.byml.zs".into(),
        hash: 7,
        room: None,
        row: "FakeSignRead".into(),
    };
    let placed = Byml::from_iter([
        (GYAML, Byml::String(sign.actor.clone().into())),
        ("Hash", Byml::U64(7)),
    ]);
    let other = Byml::from_iter([
        (GYAML, Byml::String(sign.actor.clone().into())),
        ("Hash", Byml::U64(8)),
    ]);
    let mut root = Byml::from_iter([("Actors", Byml::Array(vec![placed, other]))]);
    assert_eq!(place(&mut root, std::slice::from_ref(&sign)).unwrap(), 1);
    let list = root.as_map().unwrap()["Actors"].as_array().unwrap();
    assert_eq!(list.len(), 3, "the twin beside it");
    let (holder, twin) = (&list[0], &list[2]);
    let dynamic = &holder.as_map().unwrap()[DYNAMIC];
    assert_eq!(str_field(dynamic, OWN_ROW), Some(sign.event().as_str()));
    assert_eq!(
        dynamic.as_map().unwrap().get(USE_OWN.get()),
        Some(&Byml::Bool(true))
    );
    assert_eq!(
        str_field(holder, GYAML),
        Some(crate::marks::marked(&sign.actor).unwrap().as_str())
    );
    assert_eq!(hash_of(twin), Some(place::twin(&sign)));
    assert_eq!(str_field(twin, GYAML), Some(sign.actor.as_str()));
    assert!(
        !twin.as_map().unwrap().contains_key(DYNAMIC),
        "the twin reads as vanilla"
    );
    let gate = |a: &Byml, negated: bool| {
        let p = &a.as_map().unwrap()["Presence"];
        str_field(p, field::FLAG_NAME) == Some(sign.flag().as_str())
            && p.as_map().unwrap().get(field::IS_NEGATION.get()) == Some(&Byml::Bool(negated))
    };
    assert!(gate(holder, true) && gate(twin, false));
    assert!(!list[1].as_map().unwrap().contains_key("Presence"));
}

#[test]
fn every_sign_is_marked() {
    // Names read as words only once a dump's name tables are loaded.
    if dev_dump().is_none() {
        return;
    }
    for a in SIGNS {
        assert!(crate::marks::marked_actor(a).is_some(), "{a}");
    }
}

#[test]
fn every_sign_has_an_optional_logic_rule() {
    let Some((_, signs)) = signs() else { return };
    let book = crate::rules::Book::load().unwrap();
    let missing: Vec<String> = (signs.iter())
        .filter(|s| book.check(s.hash).is_none_or(|r| !r.optional))
        .map(|s| format!("{} ({}, room {:?})", s.hash, s.file, s.room))
        .collect();
    assert!(missing.is_empty(), "no optional rule: {missing:?}");
}
