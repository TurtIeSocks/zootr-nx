use std::collections::{BTreeSet, HashMap};

use ounce_formats::{EventKind, Flowchart, Link, Params, Value};
use ounce_romfs::Romfs;

use super::flow::give;
use super::*;
use crate::checks::Drop;
use crate::flows::{self, GAME_DATA, IS_BOOL, Rewrites, SET_BOOL, held, param};
use crate::game::dev_dump;
use crate::gifts::levels;
use crate::known::{ItemName, entry, field, flow};

/// The game's fish, or `None` without a dump.
fn fish() -> Option<(Romfs, Vec<Fish>)> {
    let romfs = dev_dump()?;
    let fish = find(&romfs).unwrap();
    Some((romfs, fish))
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
        .map(|(f, i)| {
            (
                f.hash,
                Drop::from(ItemName::of(&format!("Item_Test_{i:02}"))),
            )
        })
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
            } if entry_point == entry::SET_FISH_SIZE => Some((i, *next)),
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
        let [(EventKind::YES, got), (EventKind::NO, skip)] = cases[..] else {
            panic!("{cases:?}")
        };
        let (cases, params) = switch(got);
        assert_eq!(named(&params, GAME_DATA), f.got());
        let [(EventKind::YES, done), (EventKind::NO, mark)] = cases[..] else {
            panic!("{cases:?}")
        };
        assert_eq!(done, skip, "a fish got, or not landed, goes on alike");
        assert_eq!(runs(&flow, mark), flows::said(SET_BOOL));
        let (grant, params) = action(mark);
        assert_eq!(named(&params, GAME_DATA), f.got());
        assert_eq!(held(&params, field::VALUE), Some(&Value::Bool(vec![true])));
        let grant = grant.unwrap();
        assert_eq!(runs(&flow, grant), flows::said(flows::GRANT));
        let (mut line, params) = action(grant);
        assert_eq!(
            param(&params, flows::ACTOR),
            Some(drops[&f.hash].item.get())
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
        assert_eq!(entry_point, entry::RELEASE.get());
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
    let hookshot = crate::known::item::HOOKSHOT;
    let drops: HashMap<u64, Drop> = [(fish[0].hash, Drop::from(hookshot))].into();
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
