use std::collections::{BTreeSet, HashMap};

use ounce_formats::{EventKind, Flowchart, Link, Params, Value};
use ounce_romfs::Romfs;

use super::flow::give;
use super::*;
use crate::checks::Dropped;
use crate::fairies::built::{action, asks, runs};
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
    assert_eq!(checks(&find(&romfs).unwrap()).len(), 38);
    let mut rewrites = Rewrites::new(&romfs);
    give_all(&mut rewrites, &[], &HashMap::new(), false);
    assert!(rewrites.is_empty());
}

fn parse(data: &[u8]) -> Flowchart {
    Flowchart::parse(data).unwrap().unwrap()
}

/// [`give`] with the pouch question, progressive items on or off.
fn give_all(
    rewrites: &mut Rewrites,
    fish: &[Fish],
    drops: &HashMap<u64, Dropped>,
    progressive: bool,
) {
    let model = levels::model(&crate::events::Flows::shared(rewrites.romfs()).unwrap()).unwrap();
    let level = levels::Level {
        model: &model,
        lines: crate::progressive::Lines {
            progressive,
            ..Default::default()
        },
    };
    give(rewrites, fish, drops, level).unwrap();
}

fn named(params: &Params, key: &str) -> String {
    param(params, key).unwrap().to_owned()
}

/// Before the size talk, each fish in turn: landed and not got, set got,
/// grant its item, show the get window and the counter, then let it go with no size talk.
/// A fish not landed, or got, asks of the next fish. Past the last, the
/// size talk as before.
#[test]
fn the_catch_gives_each_fish_landed_and_not_got_then_lets_it_go() {
    let Some((romfs, fish)) = fish() else { return };
    let drops: HashMap<u64, Dropped> = (fish.iter().zip(0..))
        .map(|(f, i)| {
            (
                f.hash,
                Dropped::from(ItemName::of(&format!("Item_Test_{i:02}"))),
            )
        })
        .collect();
    let mut rewrites = Rewrites::new(&romfs);
    give_all(&mut rewrites, &fish, &drops, false);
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
        let (asked, got, skip) = asks(&flow, head);
        assert_eq!(asked, f.landed());
        let (asked, done, mark) = asks(&flow, got);
        assert_eq!(asked, f.got());
        assert_eq!(done, skip, "a fish got, or not landed, goes on alike");
        assert_eq!(runs(&flow, mark), flows::said(SET_BOOL));
        let (grant, params) = action(&flow, mark);
        assert_eq!(named(params, GAME_DATA), f.got());
        assert_eq!(held(params, field::VALUE), Some(&Value::Bool(vec![true])));
        let grant = grant.unwrap();
        assert_eq!(runs(&flow, grant), flows::said(flows::GRANT));
        let (mut line, params) = action(&flow, grant);
        assert_eq!(param(params, flows::ACTOR), Some(drops[&f.hash].item.get()));
        for id in crate::grant::GET_LINES.iter() {
            let (next, params) = action(&flow, line.unwrap());
            assert_eq!(param(params, field::MESSAGE_ID), Some(id.as_str()));
            line = next;
        }
        let (line, params) = action(&flow, line.unwrap());
        let counted = param(params, field::ACTOR_NAME);
        assert_eq!(counted, Some(drops[&f.hash].item.get()));
        let Some(EventKind::SubFlow {
            entry_point,
            params,
            next,
            ..
        }) = line.map(|l| &flow.events[l as usize].kind)
        else {
            panic!("after the counter, {line:?} isn't the let-go")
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
    let drops: HashMap<u64, Dropped> = [(fish[0].hash, Dropped::from(hookshot))].into();
    let mut rewrites = Rewrites::new(&romfs);
    give_all(&mut rewrites, &fish[..1], &drops, true);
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
