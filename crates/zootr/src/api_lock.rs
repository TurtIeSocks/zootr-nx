//! Holds `oot-api` to the game and to our source.

use std::path::Path;

use oot_dump::names::{checks, placements};
use oot_dump::{Dump, LOCK, Lock, uses};

use crate::carpenters::CLEARED;
use crate::game::DEV_DUMP;

/// The workspace, from the folder tests run in.
const ROOT: &str = "../..";

fn committed() -> String {
    std::fs::read_to_string(Path::new(ROOT).join(LOCK)).unwrap()
}

fn dump() -> Option<Dump> {
    let dump = Path::new(DEV_DUMP);
    dump.exists().then(|| Dump::open(dump).unwrap())
}

/// What a machine with no dump builds with: every quest step our source
/// uses, and nothing it doesn't.
#[test]
fn the_api_lock_is_fresh() {
    let Some(dump) = dump() else { return };
    let fresh = uses::lock(Path::new(ROOT), &dump).unwrap();
    assert!(
        committed() == fresh.to_string(),
        "{LOCK} is out of date: run `zootr api lock`"
    );
}

/// The values compiled in, which come from the dump where there is one, are
/// the lock's.
#[test]
fn the_api_lock_answers_as_the_dump_does() {
    let lock = Lock::parse(&committed()).unwrap();
    let quest = (lock.quests.values()).find(|q| q.name == CLEARED.quest());
    let steps = &quest.expect("the lock has the carpenters' quest").steps;
    let at = (steps.iter()).position(|s| s.name.as_deref() == Some(CLEARED.name()));
    let at = at.expect("the lock names its step");
    for (i, step) in steps.iter().enumerate() {
        assert_eq!(CLEARED.reached(step.saved), i >= at, "step {i}");
        assert_eq!(CLEARED.still_before(step.saved), i < at, "step {i}");
    }
}

/// A build with no dump takes the list at its word.
#[test]
fn every_listed_placement_is_in_the_game() {
    let Some(dump) = dump() else { return };
    let root = Path::new(ROOT);
    let placed = dump.placements().unwrap();
    let mut listed = placements(root, &checks(root).unwrap()).unwrap();
    listed.retain(|_, hash| !placed.contains(hash));
    assert!(listed.is_empty(), "the game doesn't place {listed:?}");
}
