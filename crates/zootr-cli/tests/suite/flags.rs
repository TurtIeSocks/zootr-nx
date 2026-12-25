//! The flag map of the whole game: what reaches what across its flows, its
//! maps, its logic graphs and its actor packs.

use std::collections::HashMap;

use oot_api::{Ability, Placement};
use zootr_game::game::dev_dump;
use zootr_game::known::{actor, field, flag, module};
use zootr_logic::flagmap::{Graph, Kind, Link};
use zootr_logic::gates::{self, Atom};

/// The Deku Tree's room B opens once its scrub is beaten: no graph
/// writes the flag, the scrub's talk does, named by its placement's
/// `DamageEventName`.
#[test]
fn a_scrub_that_plays_its_talk_sets_its_rooms_flag() {
    let Some(g) = Graph::dev() else {
        return;
    };
    let by = g.played_by(flag::INSIDE_THE_DEKU_TREE_ROOM_B_CLEARED.get());
    assert_eq!(by.len(), 1, "{by:?}");
    let scrub = g.find(&format!(
        "placement:{} {}",
        actor::ENEMY_SCRUB_DEKU.get(),
        by[0]
    ));
    assert!(scrub.is_ok());
}

/// Gold Skulltulas by day had three blockers, each connected to the
/// Gold Skulltula: the night module that places it, its own graph,
/// and the day question and emit timer that graph runs.
#[test]
fn the_gold_skulltula_reaches_all_three_blockers() {
    let Some(g) = Graph::dev() else {
        return;
    };
    let find = |id: String| g.find(&id).unwrap_or_else(|e| panic!("{e:#}"));
    let path = |a: usize, b: usize| !g.trace(a, b).paths.is_empty();
    let gold = actor::ENEMY_SKULLTULA_GOLD.get();
    let skulltula = find(format!("actor:{gold}"));
    let night = module::GIMMICK_NIGHTTIME_SKULLTULA_GOLD_APPEAR_05A9.get();
    let night = find(format!("graph:{night}.logic.module"));
    assert!(path(night, skulltula), "the night module");
    let own = find(format!("graph:{gold}/{gold}.utility.root"));
    assert!(path(skulltula, own), "its own graph");
    let day = find(format!("class:{}", field::QUERY_TIME_DIVISION));
    assert!(path(day, own), "its day question");
    let timer = find(format!("class:{}", field::EXECUTE_SKULLTULA_GOLD_EMIT_TIME));
    assert!(path(timer, own), "its emit timer");
}

#[test]
fn the_night_module_deletes_each_gold_skulltula_it_places() {
    let Some(g) = Graph::dev() else {
        return;
    };
    let module = format!(
        "graph:{}.logic.module",
        module::GIMMICK_NIGHTTIME_SKULLTULA_GOLD_APPEAR_05A9.get()
    );
    let module = g.find(&module).unwrap();
    let gold = format!("placement:{} ", actor::ENEMY_SKULLTULA_GOLD.get());
    let deletes = (g.edges.iter())
        .filter(|e| e.from == module && e.link == Link::Drives)
        .filter(|e| g.nodes[e.to].id.starts_with(&gold))
        .filter(|e| e.label.contains(&**field::LOGIC_DELETE))
        .count();
    assert!(deletes >= 10, "{deletes} Gold Skulltulas deleted");
}

/// Every flag, enum, BoolExp and actor a chest's gate reads reaches the
/// chest through the graph.
#[test]
fn every_chest_gate_is_a_path() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let g = Graph::dev().unwrap();
    let ids: HashMap<u64, usize> = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.kind == Kind::Placement)
        .filter_map(|(i, n)| Some((n.name.rsplit(' ').next()?.parse().ok()?, i)))
        .collect();
    let mut missing = Vec::new();
    for gate in gates::trace(&romfs).unwrap() {
        let chest = ids[&gate.hash];
        for atom in gate.expr.atoms() {
            let from = match atom {
                Atom::Flag(name)
                | Atom::Exp(name)
                | Atom::Enum { name, .. }
                | Atom::After { name, .. } => g.find(&format!("state:{name}")).ok(),
                Atom::Actor { hash: Some(h), .. } => ids.get(h).copied(),
                _ => continue,
            };
            if from.is_none_or(|f| g.trace(f, chest).paths.is_empty()) {
                missing.push(format!("{atom:?} -> {}", gate.hash));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "{} not paths: {:?}",
        missing.len(),
        &missing[..missing.len().min(10)]
    );
}

/// The Spirit Temple's Triforce marks name their events in their packs
/// alone: each plays its own, and the flag it sets waits on Zelda's
/// Lullaby, the song its flow asks for before it sets it.
#[test]
fn a_mark_plays_the_event_its_pack_names_and_its_flag_waits_on_the_song() {
    let Some(g) = Graph::dev() else {
        return;
    };
    let mark = Placement::SpiritTempleCompassRoomMark.hash();
    let id = format!("placement:{} {mark}", actor::OBJ_TRI_FORCE_POINT_A_07.get());
    let plays = g.around(g.find(&id).unwrap(), None);
    assert!(
        plays.edges.iter().any(|l| l.link == Link::Plays),
        "the mark plays its pack's event"
    );
    let chest = g.played_with(flag::SPIRIT_TEMPLE_ROOM15_T_BOX_ON);
    assert_eq!(chest.get(&mark), Some(&Some(Ability::ZeldasLullaby.word())));
    let door = g.played_with(flag::SPIRIT_TEMPLE_ROOM29_UNLOCKED);
    assert_eq!(
        door.get(&Placement::SpiritTempleBossKeyRoomMark.hash()),
        Some(&Some(Ability::ZeldasLullaby.word()))
    );
}
