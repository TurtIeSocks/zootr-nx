use std::collections::{BTreeSet, HashMap};

use ounce_formats::{EventKind, Flowchart, Link, Params, Value};

use super::flow::give;
use super::*;
use crate::checks::{Drop, is_child};
use crate::flows::{self, GAME_DATA, IS_BOOL, Rewrites, SET_BOOL, param};
use crate::game::dev_dump;
use crate::gifts::levels;
use crate::known::{field, flow, map};
use crate::world::Era;

/// The game's fish, or `None` without a dump.
fn fish() -> Option<(Romfs, Vec<Fish>)> {
    let romfs = dev_dump()?;
    let fish = find(&romfs).unwrap();
    Some((romfs, fish))
}

fn at(actor: &Name, file: &str, hash: u64) -> Fish {
    Fish {
        actor: actor.get().to_owned(),
        file: file.into(),
        hash,
        pos: [1.4, -2.6, 3.5],
    }
}

#[test]
fn a_fish_holder_is_told_from_others() {
    assert!(is_holder(HOLDER) && is_holder(LOACH_HOLDER));
    assert!(!is_holder("Cow") && !is_holder("Pond"));
    assert_eq!(flag_at(HOLDER, 7), Some("Rando_Fish_Got_7".into()));
    assert_eq!(flag_at("Cow", 7), None);
}

#[test]
fn a_fish_spot_sets_its_landed_bool_at_its_placement() {
    let bass = at(BASS, "Banc/FakeArea/FakeMap_Child_Static.bcett.byml.zs", 9);
    let spot = bass.spot();
    assert_eq!(spot.flag, murmur3(b"Rando_Fish_Landed_9"));
    assert_eq!(spot.placed, 9);
    assert_eq!(spot.twin, 0);
    assert_eq!(spot.at, [1, -3, 4]);
    assert_eq!(flags(&[bass]), ["Rando_Fish_Landed_9", "Rando_Fish_Got_9"]);
    assert_eq!(at(LOACH, "x", 1).holder(), LOACH_HOLDER);
}

#[test]
fn the_pond_places_eighteen_bass_and_a_loach_at_each_age() {
    let Some((_, fish)) = fish() else { return };
    assert_eq!(fish.len(), 38);
    for child in [true, false] {
        let age: Vec<&Fish> = fish.iter().filter(|f| is_child(&f.file) == child).collect();
        let loach = age.iter().filter(|f| f.holder() == LOACH_HOLDER).count();
        assert_eq!((age.len(), loach), (19, 1), "child {child}");
    }
    let checks = checks(&fish);
    assert!(checks.iter().all(is_fish));
    let hashes: BTreeSet<u64> = checks.iter().map(|c| c.hash).collect();
    assert_eq!(hashes.len(), 38);
}

/// Every fish is named, its age and kind in its name, and a child fish
/// shares its number with the adult one in its spot.
#[test]
fn every_fish_is_named_by_age_and_spot() {
    let Some((_, fish)) = fish() else { return };
    let name = |f: &Fish| crate::check_names::of(f.hash).unwrap_or_else(|| panic!("{}", f.hash));
    for f in &fish {
        let age = if is_child(&f.file) { "Child" } else { "Adult" };
        let kind = if f.holder() == LOACH_HOLDER {
            "Loach"
        } else {
            "Bass"
        };
        assert!(
            name(f).starts_with(&format!("LH {age} Pond {kind}")),
            "{}",
            name(f)
        );
    }
    for c in fish.iter().filter(|f| is_child(&f.file)) {
        let twin =
            (fish.iter()).find(|a| !is_child(&a.file) && crate::checks::flat(a.pos, c.pos) < 0.5);
        let twin = twin.unwrap_or_else(|| panic!("no adult fish at {:?}", c.pos));
        assert_eq!(name(c).replace("Child", "Adult"), name(twin));
    }
}

#[test]
fn every_fish_has_a_rule_with_the_setting_at_its_age() {
    let Some((_, fish)) = fish() else { return };
    let book = crate::rules::Book::load().unwrap();
    for f in &fish {
        let rule = book
            .check(f.hash)
            .unwrap_or_else(|| panic!("no rule for fish {}", f.hash));
        assert!(rule.optional, "fish {}", f.hash);
        let (place, era) = rule.place.clone().unwrap();
        let (want, era_want) = match is_child(&f.file) {
            true => (map::HYRULE_FIELD_CHILD.get(), Era::Child),
            false => (map::HYRULE_FIELD_ADULT.get(), Era::Adult),
        };
        assert_eq!((place.as_str(), era), (want, era_want), "fish {}", f.hash);
    }
}

#[test]
fn no_fish_without_the_setting() {
    let Some(romfs) = dev_dump() else { return };
    assert!(dealt(&romfs, false).unwrap().is_empty());
    assert_eq!(dealt(&romfs, true).unwrap().len(), 38);
    let mut rewrites = Rewrites::new();
    give_all(&romfs, &mut rewrites, &[], &HashMap::new(), false);
    assert!(rewrites.is_empty());
}

fn parse(data: &[u8]) -> Flowchart {
    Flowchart::parse(data).unwrap().unwrap()
}

/// [`give`] with the pouch question, progressive items on or off.
fn give_all(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    fish: &[Fish],
    drops: &HashMap<u64, Drop>,
    progressive: bool,
) {
    let model = levels::model(&crate::events::Flows::shared(romfs).unwrap()).unwrap();
    let level = levels::Level {
        model: &model,
        lines: crate::progressive::Lines {
            progressive,
            ..Default::default()
        },
    };
    give(romfs, rewrites, fish, drops, level).unwrap();
}

fn value<'a>(params: &'a Params, key: &str) -> Option<&'a Value> {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn named(params: &Params, key: &str) -> String {
    param(params, key).unwrap().to_owned()
}

/// The actor and the action or query an event runs.
fn runs(flow: &Flowchart, e: u16) -> (&str, &str) {
    match &flow.events[e as usize].kind {
        EventKind::Action { actor, action, .. } => {
            let a = flow.actor_of(*actor);
            (&a.name, &a.actions[*action as usize])
        }
        EventKind::Switch { actor, query, .. } => {
            let a = flow.actor_of(*actor);
            (&a.name, &a.queries[*query as usize])
        }
        other => panic!("event {e} runs nothing: {other:?}"),
    }
}

/// Before the size talk, each fish in turn: landed and not got, set got,
/// grant its item, show the get window, then let it go with no size talk.
/// A fish not landed, or got, asks of the next fish. Past the last, the
/// size talk as before.
#[test]
fn the_catch_gives_each_fish_landed_and_not_got_then_lets_it_go() {
    let Some((romfs, fish)) = fish() else { return };
    let drops: HashMap<u64, Drop> = (fish.iter().zip(0..))
        .map(|(f, i)| (f.hash, Drop::from(format!("Item_Test_{i:02}"))))
        .collect();
    let mut rewrites = Rewrites::new();
    give_all(&romfs, &mut rewrites, &fish, &drops, false);
    let name = flow::MINI_GAME_FISHING;
    let flow = parse(&rewrites[&flows::rel(name)]);
    assert_eq!(parse(&flow.to_bytes()), flow);
    let before = flows::load(&romfs, name).unwrap().unwrap();
    let size = |f: &Flowchart| {
        (0u16..).zip(&f.events).find_map(|(i, e)| match &e.kind {
            EventKind::SubFlow {
                entry_point, next, ..
            } if entry_point == flow::SET_FISH_SIZE => Some((i, *next)),
            _ => None,
        })
    };
    let (call, after) = size(&flow).unwrap();
    let EventKind::SubFlow {
        params: talk_args, ..
    } = &flow.events[call as usize].kind
    else {
        unreachable!()
    };
    assert_eq!(
        size(&before).unwrap().1,
        after,
        "the size talk goes on as before"
    );
    // Whatever led to the size talk leads to the first fish's question.
    let into = before.links_to(size(&before).unwrap().0);
    let switch = |e: u16| match &flow.events[e as usize].kind {
        EventKind::Switch { cases, params, .. } => (cases.clone(), params.clone()),
        other => panic!("event {e} isn't a question: {other:?}"),
    };
    let action = |e: u16| match &flow.events[e as usize].kind {
        EventKind::Action { next, params, .. } => (*next, params.clone()),
        other => panic!("event {e} isn't an action: {other:?}"),
    };
    let [Link::Next(from)] = into[..] else {
        panic!("{into:?}")
    };
    let EventKind::Join {
        next: Some(mut head),
        ..
    } = flow.events[from as usize].kind
    else {
        panic!("event {from} isn't the join before the size talk")
    };
    for f in &fish {
        assert_eq!(runs(&flow, head), flows::said(IS_BOOL));
        let (cases, params) = switch(head);
        assert_eq!(named(&params, GAME_DATA), f.landed());
        let [(0, got), (1, skip)] = cases[..] else {
            panic!("{cases:?}")
        };
        let (cases, params) = switch(got);
        assert_eq!(named(&params, GAME_DATA), f.got());
        let [(0, done), (1, mark)] = cases[..] else {
            panic!("{cases:?}")
        };
        assert_eq!(done, skip, "a fish got, or not landed, goes on alike");
        assert_eq!(runs(&flow, mark), flows::said(SET_BOOL));
        let (grant, params) = action(mark);
        assert_eq!(named(&params, GAME_DATA), f.got());
        assert_eq!(value(&params, field::VALUE), Some(&Value::Bool(vec![true])));
        let grant = grant.unwrap();
        assert_eq!(runs(&flow, grant), flows::said(flows::GRANT));
        let (mut line, params) = action(grant);
        assert_eq!(
            param(&params, flows::ACTOR),
            Some(drops[&f.hash].item.as_str())
        );
        for id in crate::grant::GET_LINES.iter() {
            let (next, params) = action(line.unwrap());
            assert_eq!(param(&params, field::MESSAGE_ID), Some(id.as_str()));
            line = next;
        }
        let Some(EventKind::SubFlow {
            entry_point,
            params,
            next,
            ..
        }) = line.map(|l| &flow.events[l as usize].kind)
        else {
            panic!("after the get window, {line:?} isn't the let-go")
        };
        assert_eq!(entry_point, flow::RELEASE.get());
        assert_eq!(
            params, talk_args,
            "the let-go takes the size talk's fishman"
        );
        assert_eq!(*next, after, "then the catch ends as the size talk would");
        head = skip;
    }
    assert_eq!(head, call);
}

/// A fish dealt a line's item gives the level Link needs.
#[test]
fn a_fish_dealt_a_line_item_gives_the_level_link_needs() {
    let Some((romfs, fish)) = fish() else { return };
    let hookshot = crate::known::item::HOOKSHOT.get();
    let drops: HashMap<u64, Drop> = [(fish[0].hash, Drop::from(hookshot.to_string()))].into();
    let mut rewrites = Rewrites::new();
    give_all(&romfs, &mut rewrites, &fish[..1], &drops, true);
    let flow = parse(&rewrites[&flows::rel(flow::MINI_GAME_FISHING)]);
    let granted: BTreeSet<String> = flows::running(&flow, flows::GRANT)
        .into_iter()
        .filter_map(|g| match &flow.events[g as usize].kind {
            EventKind::Action { params, .. } => param(params, flows::ACTOR).map(str::to_owned),
            _ => None,
        })
        .collect();
    let line = [hookshot, crate::known::item::LONGSHOT.get()];
    assert!(line.iter().all(|i| granted.contains(*i)), "{granted:?}");
}
