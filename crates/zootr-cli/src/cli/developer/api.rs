//! `zootr api`: the locks that a machine with no dump builds from: `oot-api`'s,
//! the one for the names in `zootr_game::known`, what each check holds, and a
//! project's own.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Subcommand;
use oot_dump::known::{NAMES_LOCK, Names};
use oot_dump::uses::Scan;
use oot_dump::{CHECKS_LOCK, ChecksLock, Dump, Held, LOCK, Lock, OOT_DUMP, Quests, dump_at, root};
use zootr_game::durable;
use zootr_game::game::Game;
use zootr_logic::holders::vanilla;
use zootr_logic::rules::Book;

#[derive(Subcommand)]
pub enum ApiCommand {
    /// Write the three locks again from the dump a build here reads: each quest
    /// step and each of the game's names our source uses, and what each check
    /// holds. Run it after using a new step or name, or adding a check. A name
    /// the game doesn't have is an error, and leaves the locks as they were.
    /// With no dump, it only takes the names no longer used out of theirs.
    Lock {
        /// A project of yours that uses `oot-api`: write its `oot.lock` instead,
        /// with what its code uses, for its `OOT_LOCK` to name.
        #[arg(long, value_name = "DIR")]
        project: Option<PathBuf>,
    },
}

/// What a project's own lock is called, in its folder.
const THEIRS: &str = "oot.lock";

pub(super) fn api(ApiCommand::Lock { project }: ApiCommand) -> Result<()> {
    let root = root(&std::env::current_dir()?)?;
    let at = dump_at(&root, std::env::var_os(OOT_DUMP).as_deref())?;
    let dump = at.as_deref().map(Dump::open).transpose()?;
    if let Some(project) = project {
        let dump = dump.context("a project's lock is made from its dump: name it in OOT_DUMP")?;
        let (quests, names) = used(&root, &Scan::project(&project)?, &dump)?;
        return write(&project.join(THEIRS), Lock { quests, names });
    }
    let ours = Scan::ours(&root)?;
    let (Some(at), Some(dump)) = (at, dump) else {
        println!("with no dump to read, {LOCK} and {CHECKS_LOCK} are left as they are");
        return write(&root.join(NAMES_LOCK), ours.names(&root, None)?.into());
    };
    let (quests, names) = used(&root, &ours, &dump)?;
    let checks = held(&Game::open(at)?)?;
    write(&root.join(LOCK), quests.into())?;
    write(&root.join(NAMES_LOCK), names.into())?;
    let count = checks.0.len();
    replace(&root.join(CHECKS_LOCK), &checks, &format!("{count} checks"))
}

/// What each check holds in `game`.
fn held(game: &Game) -> Result<ChecksLock> {
    let checks = vanilla::all(game, Book::built_in()?)?.into_iter();
    let held = checks.map(|(check, vanilla)| {
        let item = vanilla.item.map(|item| item.0.0);
        let maps = vanilla.maps.iter().map(|map| map.0.0).collect();
        (check.hash(), Held { item, maps })
    });
    Ok(ChecksLock(held.collect()))
}

/// What the source in `scan` uses of `dump`'s game.
fn used(root: &Path, scan: &Scan, dump: &Dump) -> Result<(Quests, Names)> {
    Ok((scan.quests(dump)?, scan.names(root, Some(dump))?))
}

/// Writes `lock` to `path`, and says what's in it.
fn write(path: &Path, lock: Lock) -> Result<()> {
    let (quests, names) = (lock.quests.len(), lock.names.iter().count());
    let counts = [(quests, "quests"), (names, "names")].into_iter();
    let counts: Vec<_> = (counts.filter(|(count, _)| *count > 0))
        .map(|(count, what)| format!("{count} {what}"))
        .collect();
    let held = match counts.is_empty() {
        true => "nothing of the game's is used".to_owned(),
        false => counts.join(", "),
    };
    replace(path, &lock, &held)
}

/// Writes `lock` to `path`, and says it has `held`.
fn replace(path: &Path, lock: &impl ToString, held: &str) -> Result<()> {
    let shown = path.display().to_string();
    durable::replace(path, lock.to_string()).context(shown.clone())?;
    println!("{shown}: {held}");
    Ok(())
}

/// Holds the committed locks to the game and to our source, and a hash that has
/// a name to being written by it.
#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use oot_dump::names::{checks, placements};
    use oot_dump::typed;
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
        let quests = Scan::ours(Path::new(ROOT)).unwrap().quests(&dump);
        assert!(
            committed(LOCK) == Lock::from(quests.unwrap()).to_string(),
            "{LOCK} is out of date: run `zootr api lock`"
        );
    }

    #[test]
    fn the_examples_lock_is_fresh() {
        const EXAMPLE: &str = "examples/outside";
        let Some(dump) = dump() else { return };
        let root = Path::new(ROOT);
        let scan = Scan::project(&root.join(EXAMPLE)).unwrap();
        let (quests, names) = used(root, &scan, &dump).unwrap();
        assert!(
            committed(&format!("{EXAMPLE}/{THEIRS}")) == Lock { quests, names }.to_string(),
            "it is out of date: run `zootr api lock --project {EXAMPLE}`"
        );
    }

    /// Every name our source uses, and none it doesn't. With no dump, a name
    /// the lock lacks has already stopped the build, and a wrong hash waits for
    /// a run with one.
    #[test]
    fn the_names_lock_is_fresh() {
        let root = Path::new(ROOT);
        let names = Scan::ours(root).unwrap().names(root, dump().as_ref());
        assert!(
            committed(NAMES_LOCK) == Lock::from(names.unwrap()).to_string(),
            "{NAMES_LOCK} is out of date: run `zootr api lock`"
        );
    }

    /// A name goes by hand only while the game's files don't give it and our
    /// source uses it.
    #[test]
    fn every_name_by_hand_is_needed() {
        let root = Path::new(ROOT);
        let used = Scan::ours(root).unwrap().listed().unwrap();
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
