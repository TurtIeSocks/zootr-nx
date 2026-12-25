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
    let mut rewrites = Rewrites::new(romfs);
    give(&mut rewrites, signs, &drops, level).unwrap();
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
            } if entry_point == crate::known::entry::GET_IN_EVENT_NOT_TURN_NOT_NPC.get() => {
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
    let charts = charts(&give_all(&romfs, &signs, item::OBJ_HEART_PIECE));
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

#[test]
fn a_back_side_read_grants_nothing() {
    let Some((romfs, signs)) = signs() else {
        return;
    };
    let charts = charts(&give_all(&romfs, &signs, item::OBJ_HEART_PIECE));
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
    let Some((romfs, signs)) = signs() else {
        return;
    };
    let mut down = std::collections::BTreeMap::new();
    for sign in &signs {
        let doc = crate::checks::load_banc(&romfs, &sign.file).unwrap();
        let actors = crate::checks::actors(&doc.root).unwrap();
        let placed = actors.iter().find(|a| hash_of(a) == Some(sign.hash));
        let gate = crate::world::presence_of(placed.unwrap());
        if let Some(gate) = gate.filter(|g| g.negated) {
            down.insert(sign.hash, gate.flag);
        }
    }
    for (check, quest) in place::TAKEN_DOWN {
        assert_eq!(down.remove(&check.hash()).as_deref(), Some(quest.get()));
    }
    let linked = &crate::pickups::variants::LINKED;
    let shared = |hash: &u64| linked.iter().any(|(_, main)| main.hash() == *hash);
    assert!(down.keys().all(shared), "{down:?}");
}

/// A sign a quest takes down stands by its Bool alone, and its twin only
/// until the quest is done.
#[test]
fn a_sign_its_quest_takes_down_stays_up_until_read() {
    let Some((romfs, signs)) = signs() else {
        return;
    };
    for (check, quest) in place::TAKEN_DOWN {
        let sign = signs.iter().find(|s| check == s.hash).unwrap();
        let mut doc = crate::checks::load_banc(&romfs, &sign.file).unwrap();
        place(&mut doc.root, &HashMap::from([(sign.hash, sign)])).unwrap();
        let actors = crate::checks::actors(&doc.root).unwrap();
        let gate = |hash: u64| {
            let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            crate::world::presence_of(a).map(|p| (p.flag, p.negated))
        };
        assert_eq!(gate(sign.hash), Some((sign.flag(), true)));
        let twin = Some((place::plain(sign), false));
        assert_eq!(gate(place::twin(sign)), twin);
        let gd = crate::gamedata::GameData::edited(&romfs, |root| {
            crate::gamedata::add_bools(root, &[sign.flag()])?;
            let exps: Vec<_> = exps(std::slice::from_ref(sign)).collect();
            crate::gamedata::add_exps(root, &exps)
        })
        .unwrap();
        let says = gd.expr(&place::plain(sign)).unwrap().unwrap();
        let done = ounce_formats::murmur3(quest.get());
        assert!(says.ends_with(&format!("&& !#{done:08x}")), "{says}");
    }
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
