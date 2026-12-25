//! `zootr api`: the locks that a machine with no dump builds from: `oot-api`'s,
//! and the one for the names in `zootr_game::known`.

use anyhow::{Context, Result};
use clap::Subcommand;
use oot_dump::known::NAMES_LOCK;
use oot_dump::{Dump, LOCK, OOT_DUMP, dump_at, root, uses};
use zootr_game::durable;

#[derive(Subcommand)]
pub enum ApiCommand {
    /// Write both locks again from the dump a build here reads: each quest step
    /// and each of the game's names our source uses, and nothing else. Run it
    /// after using a new one. One the game doesn't have is an error, and leaves
    /// the locks as they were. With no dump, it only takes the names no longer
    /// used out of theirs.
    Lock,
}

pub(super) fn api(ApiCommand::Lock: ApiCommand) -> Result<()> {
    let root = root(&std::env::current_dir()?)?;
    let dump = dump_at(&root, std::env::var_os(OOT_DUMP).as_deref())?;
    let dump = dump.as_deref().map(Dump::open).transpose()?;
    let lock = dump.as_ref().map(|d| uses::lock(&root, d)).transpose()?;
    let names = uses::names(&root, dump.as_ref())?;
    match lock {
        Some(lock) => {
            durable::replace(&root.join(LOCK), lock.to_string()).context(LOCK)?;
            println!("{LOCK}: {} quests", lock.quests.len());
        }
        None => println!("{LOCK}: left as it is, with no dump to read"),
    }
    durable::replace(&root.join(NAMES_LOCK), names.to_string()).context(NAMES_LOCK)?;
    println!("{NAMES_LOCK}: {} names", names.iter().count());
    Ok(())
}

/// Holds the committed locks to the game and to our source, and a hash that has
/// a name to being written by it.
#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use oot_dump::known::Names;
    use oot_dump::names::{checks, placements};
    use oot_dump::{Lock, typed};
    use zootr_edits::carpenters::CLEARED;
    use zootr_game::game::DEV_DUMP;

    use super::*;

    /// The workspace, from the folder tests run in.
    const ROOT: &str = "../..";

    fn committed(lock: &str) -> String {
        std::fs::read_to_string(Path::new(ROOT).join(lock)).unwrap()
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
            committed(LOCK) == fresh.to_string(),
            "{LOCK} is out of date: run `zootr api lock`"
        );
    }

    /// Every name our source uses, and none it doesn't. With no dump, a name
    /// the lock lacks has already stopped the build, and a wrong hash waits for
    /// a run with one.
    #[test]
    fn the_names_lock_is_fresh() {
        let fresh = uses::names(Path::new(ROOT), dump().as_ref()).unwrap();
        assert!(
            committed(NAMES_LOCK) == fresh.to_string(),
            "{NAMES_LOCK} is out of date: run `zootr api lock`"
        );
    }

    /// A name goes by hand only while the game's files don't give it and our
    /// source uses it.
    #[test]
    fn every_name_by_hand_is_needed() {
        let root = Path::new(ROOT);
        let used = uses::listed_names(root).unwrap();
        let game = dump().map(|d| d.known().unwrap()).unwrap_or_default();
        let hand = Names::by_hand(root).unwrap();
        for (list, name, known) in hand.iter() {
            let used = used.iter().any(|u| u.list == list && u.name == name);
            assert!(used, "nothing uses {list}::{name}");
            let given = game.iter().find(|(_, _, k)| k.hash == known.hash);
            let given = given.map(|(list, name, _)| format!("{list}::{name}"));
            assert_eq!(given, None, "is what the dump gives for {list}::{name}");
        }
    }

    /// The values compiled in, which come from the dump where there is one, are
    /// the lock's.
    #[test]
    fn the_api_lock_answers_as_the_dump_does() {
        let lock = Lock::parse(&committed(LOCK)).unwrap();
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

    /// A check or a listed placement is written by its name, never as a number.
    /// With the dump, so is every other placement in the game, which needs a
    /// name in the list first.
    #[test]
    fn no_placement_is_typed_as_a_number() {
        let root = Path::new(ROOT);
        let checks = checks(root).unwrap();
        let listed = placements(root, &checks).unwrap();
        let placed = dump().map(|d| d.placements().unwrap()).unwrap_or_default();
        let checks = (checks.named.iter()).map(|(ours, c)| (c.hash, format!("`Check::{ours}`")));
        let listed = (listed.iter()).map(|(ours, hash)| (*hash, format!("`Placement::{ours}`")));
        let names: BTreeMap<u64, String> = checks.chain(listed).collect();
        let named = |hash| {
            let other = || {
                let ask = "a placement: name it in crates/oot-api/placements.toml";
                placed.contains(&hash).then(|| ask.to_owned())
            };
            names.get(&hash).cloned().or_else(other)
        };
        let typed = typed(root, named).unwrap();
        assert!(typed.is_empty(), "\n{}", typed.join("\n"));
    }
}
