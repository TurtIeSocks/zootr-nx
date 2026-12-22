//! What our source uses of the game's quests: each `Quest::Step`.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::code::{code, line, word_after, word_before};
use crate::{Dump, Lock, Quest, Quests, Step, files};

/// What to scan, under the workspace's root.
const SCANNED: [&str; 2] = ["crates", "app/src-tauri"];
/// The crates that make the API, whose tests use made-up names.
const OURS: [&str; 3] = ["crates/oot-api", "crates/oot-api-macros", "crates/oot-dump"];

/// Our Rust source under the workspace's `root`, by its path from there.
pub(crate) fn sources(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    let ours = |rel: &str| !rel.ends_with("/target") && !OURS.contains(&rel);
    let mut found = Vec::new();
    for dir in SCANNED {
        found.extend(files(root, dir, ours)?);
    }
    found.retain(|(rel, _)| rel.ends_with(".rs"));
    Ok(found)
}

/// Each quest step the Rust source `text` uses, in our spelling, with its
/// line. A comment holds none.
fn uses(text: &str, quests: &Quests) -> Vec<(usize, String, String)> {
    let code = code(text);
    let step = |(at, _)| {
        let quest = word_before(&code[..at]);
        let step = word_after(&code[at + 2..]);
        // A lowercase word is a function's name, not a step's.
        let used = quests.contains_key(quest) && step.starts_with(|c: char| c.is_ascii_uppercase());
        used.then(|| (line(&code, at), quest.to_owned(), step.to_owned()))
    };
    code.match_indices("::").filter_map(step).collect()
}

/// Whether the Rust source `text` takes `quest` from `oot_api`, by a `use` or
/// by its path. A type of our own can have a quest's name, as the Door of Time
/// setting does.
fn takes(text: &str, quest: &str) -> bool {
    let code = code(text);
    let mut paths = code.split("oot_api::").skip(1);
    paths.any(|path| match path.strip_prefix('{') {
        Some(group) => {
            let names = group.split('}').next().unwrap_or(group);
            names.split(',').any(|name| name.trim() == quest)
        }
        None => word_after(path) == quest,
    })
}

/// A lock holding what the source under `root` uses, read from `dump`. A
/// step the game doesn't have is an error, by its file and line, only where
/// the file takes that quest from `oot_api`, since elsewhere it's another
/// type's.
pub fn lock(root: &Path, dump: &Dump) -> Result<Lock> {
    let quests = dump.quests()?;
    let mut lock = Lock::default();
    for (rel, path) in sources(root)? {
        let text = std::fs::read_to_string(path)?;
        for (line, quest, step) in uses(&text, &quests) {
            let steps = &quests[&quest].steps;
            let named = |s: &Step| s.name.as_ref() == Some(&step);
            let Some(at) = steps.iter().position(named) else {
                if !takes(&text, &quest) {
                    continue;
                }
                bail!("{rel}:{line}: {quest} has no step {step}");
            };
            let locked = (lock.quests)
                .entry(quest)
                .or_insert_with_key(|q| nameless(&quests[q]));
            locked.steps[at].name = Some(step);
        }
    }
    Ok(lock)
}

/// `quest` with no step named.
fn nameless(quest: &Quest) -> Quest {
    let mut quest = quest.clone();
    quest.steps.iter_mut().for_each(|s| s.name = None);
    quest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture;

    fn found(name: &str, text: &str) -> Vec<(usize, String, String)> {
        let quests = Dump::open(&fixture::dump(name)).unwrap().quests().unwrap();
        uses(text, &quests)
    }

    #[test]
    fn each_use_is_found_with_its_line() {
        let text = "\
thief: 335,
(\"event:fake\", SageOfFake::Step02), oot_api::GetFakeStone::Complete,
";
        let want = [("SageOfFake", "Step02"), ("GetFakeStone", "Complete")]
            .map(|(quest, step)| (2, quest.to_owned(), step.to_owned()));
        assert_eq!(found("uses-found", text), want);
    }

    #[test]
    fn what_only_looks_like_a_use_is_not_one() {
        let text = "\
let x = 1; // SageOfFake::Step02
/// [`SageOfFake::Step02`]
let y = \"SageOfFake::Step02\";
use oot_api::SageOfFake;
MySageOfFake::Step02; SageOfFake::saved(3); Other::Step02;
";
        assert_eq!(found("uses-none", text), []);
    }

    /// A workspace with `text` as one crate's source.
    fn workspace(name: &str, text: &str) -> scratch::Scratch {
        let root = scratch::dir(name);
        for (rel, text) in [
            ("crates/fake/src/a/b.rs", text),
            ("crates/fake/src/notes.txt", "SageOfFake::Step09"),
            ("crates/fake/target/x.rs", "SageOfFake::Step09"),
            ("crates/oot-api/src/lib.rs", "SageOfFake::Step09"),
        ] {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        root
    }

    #[test]
    fn the_lock_names_only_the_steps_in_use() {
        let ws = workspace("uses-lock", "SageOfFake::Step01; SageOfFake::Step01");
        let dump = Dump::open(&fixture::dump("uses-lock-dump")).unwrap();
        let lock = lock(&ws, &dump).unwrap();
        assert_eq!(lock.quests.keys().collect::<Vec<_>>(), ["SageOfFake"]);
        let named: Vec<_> = lock.quests["SageOfFake"]
            .steps
            .iter()
            .map(|s| s.name.as_deref())
            .collect();
        assert_eq!(named, [None, None, Some("Step01"), None, None]);
    }

    /// Our Door of Time setting has a quest's name, in files that use other
    /// parts of the API.
    #[test]
    fn a_type_of_our_own_with_a_quests_name_is_not_a_use() {
        let text = "use oot_api::{Check, GetFakeStone};
use crate::settings::SageOfFake;
SageOfFake::Open; SageOfFake::Step01";
        let ws = workspace("uses-own", text);
        let dump = Dump::open(&fixture::dump("uses-own-dump")).unwrap();
        let lock = lock(&ws, &dump).unwrap();
        let named = (lock.quests["SageOfFake"].steps.iter()).filter_map(|s| s.name.as_deref());
        assert_eq!(named.collect::<Vec<_>>(), ["Step01"]);
    }

    #[test]
    fn a_use_the_game_does_not_have_is_an_error_by_its_line() {
        let dump = Dump::open(&fixture::dump("uses-wrong-dump")).unwrap();
        for text in [
            "\noot_api::SageOfFake::Step09",
            "use oot_api::{Check, SageOfFake};\nSageOfFake::Step09",
        ] {
            let ws = workspace("uses-wrong", text);
            let err = lock(&ws, &dump).unwrap_err().to_string();
            assert_eq!(
                err,
                "crates/fake/src/a/b.rs:2: SageOfFake has no step Step09"
            );
        }
    }
}
