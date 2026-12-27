use std::collections::BTreeSet;

use ounce_formats::ainb::Graph;
use ounce_formats::{Byml, BymlDoc};

use super::*;
use crate::checks::TRANSLATE;
use crate::checks::{actors, hash_of, linked, load_banc, reference, references, str_field, vec3};
use crate::game::dev_dump;
use crate::gamedata::got_flag;
use crate::graphs::logic as graph_file;
use crate::known::{actor, area, map};
use crate::own_graph;
use crate::placed::static_file;
use crate::settings::Settings;

/// The flag node `at` of `g` reads, by way of an inverter or straight.
fn reads<'a>(g: &'a Graph, at: usize, input: &str) -> Option<(&'a str, bool)> {
    let source = g.nodes[at].input(input)?.sources.first()?.node;
    let from = &g.nodes[source];
    match from.str(field::GAME_DATA_NAME_BOOL) {
        Some(flag) => Some((flag, false)),
        None => reads(g, source, "Bool").map(|(flag, not)| (flag, !not)),
    }
}

/// Each door is locked and barred from the lobby alone, by the lack of its
/// own medallion, and its point to ask goes once Link holds it.
#[test]
fn each_door_asks_its_own_medallion() {
    let Some(romfs) = dev_dump() else { return };
    let dir = scratch::dir("zootr-trial-doors");
    let mut builder = ounce_romfs::ModBuilder::new(&romfs, &dir).unwrap();
    write_logic(&romfs, &mut builder).unwrap();
    for t in &TRIALS {
        let g = Graph::parse(&builder.read(&graph_file(t.graph)).unwrap()).unwrap();
        let named = |name: &str| {
            let is = |n: &ounce_formats::ainb::Node| n.str(field::INSTANCE_NAME) == Some(name);
            g.nodes.iter().position(is).unwrap()
        };
        let set = named(t.set);
        let flag = got_flag(t.point.item);
        assert_eq!(
            reads(&g, set, t.lobby.lock()),
            Some((&*flag, true)),
            "{:?}",
            t.door
        );
        let bars = |side: Side| g.nodes[set].input(side.no_bars()).unwrap().value.clone();
        let (lobby, trial) = match t.lobby {
            Side::Plus => (Side::Plus, Side::Minus),
            Side::Minus => (Side::Minus, Side::Plus),
        };
        assert_eq!(bars(lobby), ounce_formats::ainb::Value::Bool(false));
        assert_eq!(bars(trial), ounce_formats::ainb::Value::Bool(true));
        let g = Graph::parse(&builder.read(&own_graph::file(t.point.name)).unwrap()).unwrap();
        let point = field::CHECK_ATTENTION_ACTOR_FC75;
        let point = (g.nodes.iter())
            .position(|n| n.str(field::INSTANCE_NAME) == Some(point))
            .unwrap();
        assert_eq!(reads(&g, point, field::LOGIC_DELETE), Some((&*flag, false)));
    }
}

/// The map as a seed with the setting on writes it.
fn barred(romfs: &ounce_romfs::Romfs) -> BymlDoc {
    let settings = Settings::from([(Setting::TrialsNeedMedallions, true.into())]);
    let game = NewGame::from_settings(&settings).unwrap();
    let rel = static_file(area::INSIDE_GANON_CASTLE, map::INSIDE_GANON_CASTLE);
    let mut doc = load_banc(romfs, &rel).unwrap();
    assert!(place(&rel, &mut doc.root, &game).unwrap());
    doc
}

/// The six doors' bars hang where the game hangs its own: each links to two,
/// and the logic that runs it a point beside it is run by a graph of its own.
#[test]
fn each_door_has_its_bars_and_its_point() {
    let Some(romfs) = dev_dump() else { return };
    let doc = barred(&romfs);
    let all = actors(&doc.root).unwrap();
    let find = |hash: u64| all.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
    let at = |a: &Byml| vec3(a, TRANSLATE).unwrap();
    for t in &TRIALS {
        let door = find(t.door.hash());
        let hung: Vec<_> = (linked(door).map(find))
            .filter(|a| str_field(a, "Gyaml") == Some(actor::OBJ_SWITCH_SHUTTER_A_02.get()))
            .collect();
        assert_eq!(hung.len(), 2, "{:?}", t.door);
        for bars in hung {
            let ([x, _, z], [a, _, b]) = (at(door), at(bars));
            assert!((((x - a).hypot(z - b)) - 0.44).abs() < 0.01, "{:?}", t.door);
        }
        let groups = doc.root.as_map().unwrap()[field::AI_GROUPS.get()]
            .as_array()
            .unwrap();
        let runs = own_graph::runs(t.point.name)["Logic"].clone();
        let group = (groups.iter())
            .find(|g| g.as_map().unwrap()["Logic"] == runs)
            .map(references)
            .unwrap();
        let point = (group.iter())
            .find(|r| str_field(r, "Id") == Some(field::CHECK_ATTENTION_ACTOR_FC75))
            .and_then(reference)
            .unwrap();
        // The lobby's centre is nearer the point than the door.
        let far = |[x, _, z]: [f32; 3]| x.hypot(z + 21.0);
        assert!(far(at(find(point))) < far(at(door)), "{:?}", t.door);
    }
}

/// Each group's placements are in the map's lists of what comes and goes
/// together, as the game's own are. With the bars left out of them the castle
/// never finished loading (live, 2026-12-26).
#[test]
fn a_door_its_bars_and_its_point_come_and_go_together() {
    let Some(romfs) = dev_dump() else { return };
    let doc = barred(&romfs);
    let root = doc.root.as_map().unwrap();
    let placed: BTreeSet<_> = (actors(&doc.root).unwrap().iter())
        .filter_map(hash_of)
        .collect();
    for key in [field::SIMULTANEOUS_GROUPS, field::FAR_DELETE_GROUPS] {
        let lists: Vec<BTreeSet<_>> = (root[key.get()].as_array().unwrap().iter())
            .map(|l| {
                l.as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|h| h.as_int().ok())
                    .collect()
            })
            .collect();
        for group in root[field::AI_GROUPS.get()].as_array().unwrap() {
            let named: BTreeSet<_> = (references(group).iter().filter_map(reference))
                .filter(|h| placed.contains(h))
                .collect();
            let listed = named.len() < 2 || lists.iter().any(|l| named.is_subset(l));
            assert!(listed, "{key}: {named:?}");
        }
    }
}
