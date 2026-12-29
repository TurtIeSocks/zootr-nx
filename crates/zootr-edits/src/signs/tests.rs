use std::collections::{BTreeMap, HashMap};

use ounce_formats::{Byml, BymlDoc, EventKind, Flowchart};
use ounce_romfs::Romfs;

use super::*;
use crate::checks::{DYNAMIC, Dropped, GYAML, hash_of, str_field};
use crate::flows::{Rewrites, param, reachable};
use crate::game::dev_dump;
use crate::gifts::levels;
use crate::known::{ItemName, actor, field, item};
use crate::rsdb;

fn signs() -> Option<(Romfs, Vec<Sign>)> {
    let romfs = dev_dump()?;
    let signs = find(&romfs).unwrap();
    Some((romfs, signs))
}

/// [`give`] dealing every sign `item`, its flows rewritten.
fn give_all<'a>(romfs: &'a Romfs, signs: &[Sign], item: &ItemName) -> Rewrites<'a> {
    let model = levels::model(&crate::events::Flows::shared(romfs).unwrap()).unwrap();
    let level = levels::Level {
        model: &model,
        lines: crate::progressive::Lines::default(),
    };
    let drops: HashMap<u64, Dropped> = (signs.iter())
        .map(|s| (s.hash, Dropped::from(item)))
        .collect();
    let silent = [*item::OBJ_RUPEE_RED, *item::OBJ_HEART_PIECE];
    let mut rewrites = Rewrites::new(romfs);
    give(&mut rewrites, signs, &drops, level, &silent).unwrap();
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
            } if entry_point == crate::known::entry::GET_IN_EVENT.get() => {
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
    let charts = charts(&give_all(&romfs, &signs, item::HOOKSHOT));
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
    for sign in &signs {
        let (flow, entry) = crate::actors::target(&events, &sign.row).unwrap();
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
            chart.entry(&sign.event()).is_some(),
            "{flow} has no {}",
            sign.event()
        );
    }
}

/// A sign with an item whose get says nothing hands it over before any
/// read, once, and then reads as before.
#[test]
fn a_silent_item_is_link_s_at_once_and_the_next_read_is_the_sign_s() {
    let Some((romfs, signs)) = signs() else {
        return;
    };
    let rupee = item::OBJ_RUPEE_RED;
    let charts = charts(&give_all(&romfs, &signs, rupee));
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
    let binds = crate::grant::turned_binds(&romfs).unwrap();
    for sign in &signs {
        let (flow, reads) = crate::actors::target(&events, &sign.row).unwrap();
        let chart = &charts[&flow];
        let asks = chart.start(&sign.event()).unwrap();
        let read = chart.case(asks, EventKind::YES).unwrap();
        assert_eq!(read, chart.start(&reads).unwrap(), "{flow}/{reads}");
        let sets = chart.case(asks, EventKind::NO).unwrap();
        let take = chart.next(sets).unwrap();
        let kind = &chart.events[take as usize].kind;
        assert_eq!(*kind, crate::get_window::taking(rupee), "{flow}");
        assert!(gets(chart, &sign.event()).is_empty(), "{flow} holds it up");
        let EventKind::SubFlow { flowchart, .. } = kind else {
            unreachable!("a take is a call");
        };
        assert!(binds.contains(flowchart), "{flowchart} isn't bound");
    }
}

#[test]
fn a_back_side_read_grants_nothing() {
    let Some((romfs, signs)) = signs() else {
        return;
    };
    let charts = charts(&give_all(&romfs, &signs, item::HOOKSHOT));
    let wood = &charts[crate::known::flow::SIGNBOARD_WOOD.get()];
    assert!(gets(wood, crate::known::entry::READ_BACK_SIDE).is_empty());
    // A copy of the front-only read still turns to the back side's line.
    let front = signs
        .iter()
        .find(|s| s.row == **crate::known::flow::SIGNBOARD_CHECK_ONLY_FRONT);
    let front = front.expect("a front-only sign");
    let calls = (reachable(wood, &front.event()).unwrap().into_iter())
        .filter(|&e| {
            matches!(&wood.events[e as usize].kind,
                EventKind::SubFlow { entry_point, .. } if entry_point == crate::known::entry::READ_BACK_SIDE.get())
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
        check: 7,
        room: None,
        row: "FakeSignRead".into(),
        gate: None,
        still: false,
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
    assert_eq!(
        place(&mut root, &HashMap::from([(sign.hash, &sign)])).unwrap(),
        1
    );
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

/// Every sign the game takes down on a flag shares its spot with the one
/// that takes over, or stays up until it's read.
#[test]
fn no_sign_goes_for_good_unread() {
    let Some((_, signs)) = signs() else {
        return;
    };
    let gone = |s: &&Sign| s.gate.as_ref().is_some_and(|g| g.negated);
    let mut down: std::collections::BTreeSet<u64> =
        signs.iter().filter(gone).map(|s| s.hash).collect();
    for check in place::TAKEN_DOWN {
        assert!(down.remove(&check.hash()), "{check:?}");
    }
    let linked = &crate::pickups::variants::LINKED;
    let shared = |hash: &u64| linked.iter().any(|(_, main)| main.hash() == *hash);
    assert!(down.iter().all(shared), "{down:?}");
}

/// A sign a quest puts up or takes down is marked until it's read, then
/// its twin takes its place, each while the quest has it up. One that would
/// be missed for good stays up by its Bool alone.
#[test]
fn a_gated_sign_is_marked_until_read_and_keeps_its_quest_s_gate() {
    let Some((romfs, signs)) = signs() else {
        return;
    };
    let gated: Vec<Sign> = (signs.into_iter()).filter(|s| s.gate.is_some()).collect();
    assert_eq!(gated.len(), 5);
    let vanilla = crate::gamedata::GameData::edited(&romfs, |_| Ok(())).unwrap();
    let exps = exps(&gated, &vanilla).unwrap();
    let gd = crate::gamedata::GameData::edited(&romfs, |root| {
        crate::gamedata::add_bools(root, &flags(&gated).collect::<Vec<_>>())?;
        // The late sign's check is the one it stands in for.
        crate::gamedata::add_exps(root, &exps)
    })
    .unwrap();
    for sign in &gated {
        let mut doc = crate::checks::load_banc(&romfs, &sign.file).unwrap();
        place(&mut doc.root, &HashMap::from([(sign.hash, sign)])).unwrap();
        let actors = crate::checks::actors(&doc.root).unwrap();
        let at = |hash: u64| actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
        let gate = |hash: u64| crate::world::presence_of(at(hash)).map(|p| (p.flag, p.negated));
        let marked = crate::marks::marked(&sign.actor).unwrap();
        assert_eq!(str_field(at(sign.hash), GYAML), Some(marked.as_str()));
        let twin = Some((place::plain(sign), false));
        assert_eq!(gate(place::twin(sign)), twin);
        let own = sign.gate.as_ref().unwrap();
        let own = format!(
            "{}#{:08x}",
            if own.negated { "!" } else { "" },
            ounce_formats::murmur3(&own.flag)
        );
        let says = |name: &str| gd.expr(name).unwrap().unwrap();
        assert!(says(&place::plain(sign)).contains(&own), "{own}");
        if place::TAKEN_DOWN.iter().any(|c| *c == sign.hash) {
            assert_eq!(gate(sign.hash), Some((sign.flag(), true)));
        } else {
            let shown = place::shown(sign.hash);
            assert!(says(&shown).contains(&own), "{own}");
            assert_eq!(gate(sign.hash), Some((shown, false)));
        }
    }
}

/// A sign that never moves leaves its map's solid part to nobody, so both
/// its looks stand on it: nothing in the map names its hash any more. One
/// that moves, is cut down or waits on a quest keeps its hash, and its part.
#[test]
fn a_still_sign_leaves_its_solid_part_to_both_its_looks() {
    fn names(b: &Byml, hash: u64) -> usize {
        match b {
            Byml::U64(h) => usize::from(*h == hash),
            Byml::Map(m) => m.values().map(|v| names(v, hash)).sum(),
            Byml::Array(a) => a.iter().map(|v| names(v, hash)).sum(),
            _ => 0,
        }
    }
    let Some((romfs, signs)) = signs() else {
        return;
    };
    let mut files: BTreeMap<&str, HashMap<u64, &Sign>> = BTreeMap::new();
    for sign in &signs {
        files.entry(&sign.file).or_default().insert(sign.hash, sign);
    }
    let mut left = 0;
    for (file, here) in files {
        let mut doc = crate::checks::load_banc(&romfs, file).unwrap();
        place(&mut doc.root, &here).unwrap();
        let was = doc.root.clone();
        left += leave_solid(&mut doc.root, &here).unwrap();
        let actors = crate::checks::actors(&doc.root).unwrap();
        let stands = |hash: u64| actors.iter().filter(|a| hash_of(a) == Some(hash)).count();
        for (&hash, sign) in &here {
            assert_eq!(stands(place::twin(sign)), 1, "{sign:?}");
            let named = names(&was, hash);
            let own = names(&doc.root, marked(hash));
            match names(&doc.root, hash) {
                0 => assert_eq!((stands(marked(hash)), own), (1, named)),
                kept => assert_eq!((stands(hash), own, kept), (1, 0, named)),
            }
            let moves = [
                actor::OBJ_SHADOW_TEMPLE_STATUE_A_01,
                actor::OBJ_TOMBSTONE_A_02,
                actor::OBJ_SIGN_BOARD_A_01,
            ];
            if sign.gate.is_some() || moves.iter().any(|a| **a == sign.actor) {
                assert_eq!(stands(hash), 1, "{sign:?}");
            }
        }
    }
    assert_eq!(left, 43);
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
