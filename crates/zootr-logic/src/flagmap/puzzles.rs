//! What each logic graph the maps place moves, and on which flags: the
//! puzzles a map's rules have to cover (unmapped signs spec).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_game::breakables::POTS;
use zootr_game::per_dump::PerDump;

use super::scene::game_data;
use crate::flags::played_flag;
use crate::gates;
use crate::known::item;

/// One logic graph, whichever copies of it the maps place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub graph: String,
    /// The GameData it reads and writes, by name.
    pub flags: BTreeSet<String>,
    /// Each thing it moves: its placement's hash, and its actor.
    pub moves: BTreeMap<u64, String>,
}

/// What only counts, shows or drops: no part of a puzzle.
const ASIDE: &[&str] = &["TriForcePoint", "FairySpirit", "EnemyCounter"];

/// Whether `name` is a thing a puzzle moves, and no foe, sound or marker.
fn moved(name: &str) -> bool {
    ["Obj_", "Land_"].iter().any(|p| name.starts_with(p))
        && !ASIDE.iter().any(|a| name.contains(a))
        && name != item::OBJ_HEART_CONTAINER.get()
        && !POTS.iter().any(|p| name == p.get())
}

/// Every graph that moves something on a flag, by name: read once a dump.
pub fn puzzles(romfs: &Romfs) -> Result<Arc<Vec<Puzzle>>> {
    static KEPT: PerDump<Arc<Vec<Puzzle>>> = PerDump::new();
    KEPT.get(romfs, || Ok(Arc::new(read(&gates::wiring(romfs)?))))
}

fn read(wiring: &gates::Wiring) -> Vec<Puzzle> {
    let mut moves: BTreeMap<&str, BTreeMap<u64, String>> = BTreeMap::new();
    for placed in &wiring.placed {
        let things = (placed.actors.iter()).filter(|(.., name)| moved(name));
        (moves.entry(&placed.graph).or_default())
            .extend(things.map(|(_, hash, name)| (*hash, name.clone())));
    }
    let navi = played_flag("Navi");
    (moves.into_iter())
        .filter(|(_, moves)| !moves.is_empty())
        .filter_map(|(graph, moves)| {
            let flags: BTreeSet<String> = (wiring.graphs[graph].nodes.iter())
                .flat_map(game_data)
                .map(|(_, flag)| flag.into_owned())
                // One that only says Navi spoke.
                .filter(|flag| !flag.starts_with(&navi))
                .collect();
            let graph = graph.to_owned();
            (!flags.is_empty()).then_some(Puzzle {
                graph,
                flags,
                moves,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_puzzle_moves_objects_and_no_foe_counter_or_drop() {
        needs_names!();
        assert!(moved("Obj_FakeLift_A_01") && moved("Land_FakeFloor_A_01"));
        for aside in ["Enemy_FakeKeese", "Obj_FakeEnemyCounter_A"] {
            assert!(!moved(aside), "{aside}");
        }
        assert!(!moved(item::OBJ_HEART_CONTAINER.get()) && !moved(POTS[0].get()));
    }
}
