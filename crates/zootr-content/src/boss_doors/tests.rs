use std::collections::BTreeSet;

use ounce_formats::ainb::Graph;

use super::*;
use crate::checks::{TRANSLATE, actors, hash_of, load_banc, reference, references, vec3};
use crate::game::dev_dump;
use crate::graphs::logic;
use crate::keys;
use crate::known::{AreaName, MapName, field};
use crate::own_graph;
use crate::placed::static_file;
use crate::settings::{GanonsBossKey, Settings};
use crate::text::Says;

fn hinting() -> NewGame {
    let settings = Settings::from([(Setting::BossDoorHints, true.into())]);
    NewGame::from_settings(&settings).unwrap()
}

/// The flag node `input` of `g`'s node `at` reads.
fn reads<'a>(g: &'a Graph, at: usize, input: &str) -> Option<&'a str> {
    let source = g.nodes[at].input(input)?.sources.first()?.node;
    g.nodes[source].str(field::GAME_DATA_NAME_BOOL)
}

/// Each point goes with its own dungeon's boss key, and the Fire Temple's
/// waits for the chain, which the door's own graph hangs by the same flag.
#[test]
fn each_point_asks_its_own_boss_key() {
    let Some(romfs) = dev_dump() else { return };
    let dir = scratch::dir("zootr-boss-doors");
    let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
    write_logic(&romfs, &mut builder).unwrap();
    for d in &DOORS {
        let file = own_graph::file(d.point.name);
        let g = Graph::parse(&builder.read(&file).unwrap()).unwrap();
        let point = field::CHECK_ATTENTION_ACTOR_FC75.get();
        let is = |n: &ounce_formats::ainb::Node| n.str(field::INSTANCE_NAME) == Some(point);
        let point = g.nodes.iter().position(is).unwrap();
        let key = keys::boss_flag(d.dungeon);
        assert_eq!(reads(&g, point, field::LOGIC_DELETE), Some(&*key));
        let shut = d.point.shut.map(|f| f.get());
        assert_eq!(reads(&g, point, field::LOGIC_CREATE), shut);
    }
    let fire = crate::known::module::FIRE_TEMPLE_LEVEL_ROOM_02_PREFAB_BDC7;
    let g = Graph::parse(&romfs.read(&logic(fire)).unwrap()).unwrap();
    let hangs = flag::FIRE_TEMPLE_ROOM02_CREATE_CHAIN.get();
    let asks = |n: &ounce_formats::ainb::Node| n.str(field::GAME_DATA_NAME_BOOL) == Some(hangs);
    assert!(g.nodes.iter().any(asks));
}

/// Each point stands in the hallway, beside its lock, and comes and goes
/// with it: a placement left out of the map's lists hangs its load.
#[test]
fn each_door_has_its_point_in_the_hallway() {
    let Some(romfs) = dev_dump() else { return };
    let game = hinting();
    // Where Link comes up to each door.
    let halls = [
        [0.0, -37.5],
        [-36.0, 0.0],
        [-4.5, -67.2],
        [-138.5, 15.0],
        [0.0, -73.0],
        [0.1, -3.5],
    ];
    for (d, [hx, hz]) in DOORS.iter().zip(halls) {
        let rel = static_file(&d.dungeon.area(), &map_of(d));
        let mut doc = load_banc(&romfs, &rel).unwrap();
        let before = actors(&doc.root).unwrap().len();
        assert!(!place(&rel, &mut doc.root, &NewGame::default()).unwrap());
        assert!(place(&rel, &mut doc.root, &game).unwrap(), "{rel}");
        let all = actors(&doc.root).unwrap();
        assert_eq!(all.len(), before + 2);
        let at = |hash: u64| {
            let found = all.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            vec3(found, TRANSLATE).unwrap()
        };
        let root = doc.root.as_map().unwrap();
        let runs = own_graph::runs(d.point.name)["Logic"].clone();
        let group = (root[field::AI_GROUPS.get()].as_array().unwrap().iter())
            .find(|g| g.as_map().unwrap()["Logic"] == runs)
            .map(references)
            .unwrap();
        let ours: BTreeSet<u64> = group.iter().filter_map(reference).collect();
        let far = |[x, _, z]: [f32; 3]| (x - hx).hypot(z - hz);
        for own in &ours {
            assert!(far(at(*own)) < far(at(d.lock.hash())), "{:?}", d.lock);
        }
        for key in [field::SIMULTANEOUS_GROUPS, field::FAR_DELETE_GROUPS] {
            let Some(lists) = root.get(key.get()) else {
                continue;
            };
            for list in lists.as_array().unwrap() {
                let list: BTreeSet<u64> = (list.as_array().unwrap().iter())
                    .filter_map(|h| h.as_int().ok())
                    .collect();
                let with = list.contains(&d.lock.hash());
                assert_eq!(with, ours.is_subset(&list), "{key} of {rel}");
            }
        }
    }
}

fn map_of(d: &Door) -> MapName {
    let AreaName(name) = d.dungeon.area();
    MapName(name)
}

/// Only the castle's door says a goal gives its key, and only when one does.
#[test]
fn the_castle_s_door_tells_of_a_goal() {
    let told = |settings: Settings| -> Vec<bool> {
        let game = NewGame::from_settings(&settings).unwrap();
        (captions(&game).new.iter())
            .map(|l| matches!(&l.says, Says::Text(t) if t.ends_with(BY_GOAL)))
            .collect()
    };
    assert_eq!(told(Settings::default()), [false; 6]);
    let goal = Settings::from([(
        Setting::GanonsBossKey,
        GanonsBossKey::EveryBoss.word().into(),
    )]);
    assert_eq!(told(goal), [false, false, false, false, false, true]);
}
