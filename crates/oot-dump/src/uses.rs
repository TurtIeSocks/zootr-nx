//! What our source uses of the game: each `placement!(HASH)` and each
//! `Quest::Step`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::{Dump, Lock, Quest, Quests, Step};

/// What to scan, under the workspace's root.
const SCANNED: [&str; 2] = ["crates", "app/src-tauri"];
/// The crates that make the API, whose tests use made-up names.
const OURS: [&str; 3] = ["crates/oot-api", "crates/oot-api-macros", "crates/oot-dump"];

/// A use and the line it's on.
#[derive(Debug, PartialEq, Eq)]
enum Use {
    Placement(u64),
    /// A quest and its step, in our spelling.
    Step(String, String),
}

/// Each use in the Rust source `text`, with its line. A comment holds none.
fn uses(text: &str, quests: &Quests) -> Vec<(usize, Use)> {
    // Comments go, newlines stay, so a use's line is the newlines before it.
    let code: Vec<&str> = (text.lines())
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .collect();
    let code = code.join("\n");
    let mut found = Vec::new();
    for (at, _) in code.match_indices(PLACEMENT) {
        let digits = code[at + PLACEMENT.len()..].trim_start();
        let end = digits.find(|c: char| !c.is_ascii_digit());
        let hash = digits[..end.unwrap_or(digits.len())].parse();
        if let Ok(hash) = hash
            && word_before(&code[..at]).is_empty()
        {
            found.push((at, Use::Placement(hash)));
        }
    }
    for (at, _) in code.match_indices("::") {
        let quest = word_before(&code[..at]);
        let step = word_after(&code[at + 2..]);
        // A lowercase word is a function's name, not a step's.
        if quests.contains_key(quest) && step.starts_with(|c: char| c.is_ascii_uppercase()) {
            found.push((at, Use::Step(quest.into(), step.into())));
        }
    }
    found.sort_by_key(|(at, _)| *at);
    (found.into_iter())
        .map(|(at, used)| (code[..at].matches('\n').count() + 1, used))
        .collect()
}

/// How a placement's use starts.
const PLACEMENT: &str = "placement!(";

fn in_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The word `text` ends in, empty when it ends in none.
fn word_before(text: &str) -> &str {
    &text[text.trim_end_matches(in_word).len()..]
}

/// The word `text` starts with, empty when it starts with none.
fn word_after(text: &str) -> &str {
    &text[..text.len() - text.trim_start_matches(in_word).len()]
}

/// The Rust files under `dir`, which is `rel` from the workspace's root, as
/// paths from there.
fn sources(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {rel}"))? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let rel = format!("{rel}/{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() && name != "target" && !OURS.contains(&&*rel) {
            sources(&entry.path(), &rel, out)?;
        } else if kind.is_file() && name.ends_with(".rs") {
            out.push((rel, entry.path()));
        }
    }
    Ok(())
}

/// A lock holding what the source under `root` uses, read from `dump`. A
/// use the game doesn't have is an error, by its file and line: a step only
/// where the file names `oot_api`, since elsewhere it's another type's.
pub fn lock(root: &Path, dump: &Dump) -> Result<Lock> {
    let (quests, placed) = (dump.quests()?, dump.placements()?);
    let mut files = Vec::new();
    for rel in SCANNED {
        if root.join(rel).is_dir() {
            sources(&root.join(rel), rel, &mut files)?;
        }
    }
    files.sort();
    let mut lock = Lock::default();
    for (rel, path) in files {
        let text = std::fs::read_to_string(path)?;
        for (line, used) in uses(&text, &quests) {
            match used {
                Use::Placement(hash) => {
                    let Some(actor) = placed.get(&hash) else {
                        bail!("{rel}:{line}: placement {hash} isn't in the game");
                    };
                    lock.placements.insert(hash, *actor);
                }
                Use::Step(quest, step) => {
                    let steps = &quests[&quest].steps;
                    let named = |s: &Step| s.name.as_ref() == Some(&step);
                    let Some(at) = steps.iter().position(named) else {
                        // A type of our own can have a quest's name, as the
                        // Door of Time setting does.
                        if !text.contains("oot_api") {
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
    use crate::{fixture, hash};

    fn found(name: &str, text: &str) -> Vec<(usize, Use)> {
        let quests = Dump::open(&fixture::dump(name)).unwrap().quests().unwrap();
        uses(text, &quests)
    }

    fn step(quest: &str, step: &str) -> Use {
        Use::Step(quest.into(), step.into())
    }

    #[test]
    fn each_use_is_found_with_its_line() {
        let text = "\
thief: placement!(335),
doors: &[placement!(336), oot_api::placement!(
    12345678901234567890
)],
(\"event:fake\", SageOfFake::Step02), oot_api::GetFakeStone::Complete,
";
        let want = [
            (1, Use::Placement(335)),
            (2, Use::Placement(336)),
            (2, Use::Placement(12345678901234567890)),
            (5, step("SageOfFake", "Step02")),
            (5, step("GetFakeStone", "Complete")),
        ];
        assert_eq!(found("uses-found", text), want);
    }

    #[test]
    fn what_only_looks_like_a_use_is_not_one() {
        let text = "\
// placement!(335) and SageOfFake::Step02
let x = 1; // SageOfFake::Step02
/// [`SageOfFake::Step02`]
use oot_api::SageOfFake;
MySageOfFake::Step02; SageOfFake::saved(3); Other::Step02;
my_placement!(335); placement!($hash);
";
        assert_eq!(found("uses-none", text), []);
    }

    /// A workspace with `text` as one crate's source.
    fn workspace(name: &str, text: &str) -> scratch::Scratch {
        let root = scratch::dir(name);
        for (rel, text) in [
            ("crates/fake/src/a/b.rs", text),
            ("crates/fake/src/notes.txt", "placement!(1)"),
            ("crates/fake/target/x.rs", "placement!(1)"),
            ("crates/oot-api/src/lib.rs", "placement!(1)"),
        ] {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        root
    }

    #[test]
    fn the_lock_names_only_the_steps_in_use() {
        let ws = workspace(
            "uses-lock",
            "placement!(335); SageOfFake::Step01; SageOfFake::Step01",
        );
        let dump = Dump::open(&fixture::dump("uses-lock-dump")).unwrap();
        let lock = lock(&ws, &dump).unwrap();
        assert_eq!(lock.placements, [(335, hash("Enemy_FakeThief"))].into());
        assert_eq!(lock.quests.keys().collect::<Vec<_>>(), ["SageOfFake"]);
        let named: Vec<_> = lock.quests["SageOfFake"]
            .steps
            .iter()
            .map(|s| s.name.as_deref())
            .collect();
        assert_eq!(named, [None, None, Some("Step01"), None, None]);
    }

    /// Our Door of Time setting has a quest's name.
    #[test]
    fn a_type_of_our_own_with_a_quests_name_is_not_a_use() {
        let ws = workspace("uses-own", "SageOfFake::Open; SageOfFake::Step01");
        let dump = Dump::open(&fixture::dump("uses-own-dump")).unwrap();
        let lock = lock(&ws, &dump).unwrap();
        let named = (lock.quests["SageOfFake"].steps.iter()).filter_map(|s| s.name.as_deref());
        assert_eq!(named.collect::<Vec<_>>(), ["Step01"]);
    }

    #[test]
    fn a_use_the_game_does_not_have_is_an_error_by_its_line() {
        let dump = Dump::open(&fixture::dump("uses-wrong-dump")).unwrap();
        for (text, want) in [
            (
                "\nplacement!(9)",
                "crates/fake/src/a/b.rs:2: placement 9 isn't in the game",
            ),
            (
                "oot_api::SageOfFake::Step09",
                "crates/fake/src/a/b.rs:1: SageOfFake has no step Step09",
            ),
        ] {
            let err = lock(&workspace("uses-wrong", text), &dump).unwrap_err();
            assert_eq!(err.to_string(), want);
        }
    }
}
