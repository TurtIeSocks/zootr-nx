//! What our source uses of the game: each `Quest::Step`, and each name of a
//! list (`item::BOMB`).

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::code::{code, in_word, line, word_after, word_before};
use crate::known::{NAMES_TOML, Names, list};
use crate::{Dump, Lock, Quest, Quests, Step, files};

/// What to scan, under the workspace's root.
const SCANNED: [&str; 2] = ["crates", "app/src-tauri"];
/// The crates that make the API, whose tests use made-up names.
const OURS: [&str; 2] = ["crates/oot-api", "crates/oot-dump"];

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

/// What `code` takes from `module`, by a `use` or by its path: the rest of
/// each path, with where it is.
fn taken<'a>(code: &'a str, module: &'a str) -> impl Iterator<Item = (usize, &'a str)> {
    let after = move |(at, _): (usize, &str)| {
        let from = at + module.len();
        let path = code[from..].strip_prefix("::")?;
        (word_before(&code[..from]) == module).then_some((from + 2, path))
    };
    (code.match_indices(module).filter_map(after)).flat_map(|(at, path)| {
        let Some(group) = path.strip_prefix('{') else {
            return vec![(at, path)];
        };
        let (mut found, mut start, mut open) = (Vec::new(), 0, 0);
        for (i, c) in group.char_indices() {
            match c {
                '{' => open += 1,
                '}' if open > 0 => open -= 1,
                ',' | '}' if open == 0 => {
                    let one = group[start..i].trim_start();
                    found.push((at + 1 + i - one.len(), one));
                    start = i + 1;
                }
                _ => {}
            }
            if c == '}' && start == i + 1 {
                break;
            }
        }
        found
    })
}

/// Whether the Rust source `text` takes `quest` from `oot_api`. A type of our
/// own can have a quest's name, as the Door of Time setting does.
fn takes(text: &str, quest: &str) -> bool {
    taken(&code(text), "oot_api").any(|(_, path)| word_after(path) == quest)
}

/// A name of a list, `item::BOMB`, where our source uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    /// `FILE:LINE`.
    pub at: String,
    pub list: &'static str,
    pub name: String,
}

/// A name in a source file: its line, its list and its const.
type Named = (usize, &'static str, String);

/// Each path in the Rust source `text` that could be a name of a list, with
/// its line: `LIST::NAME`, and each one in a `LIST::{..}`. Other modules are
/// called `map` and `entry` too, so only the lists say which are names. An
/// error, by its line, is one that hides which name it is.
fn listed(text: &str) -> Result<Vec<Named>, (usize, String)> {
    let code = code(text);
    let renamed = |at, name| Err((line(&code, at), format!("`{name}` under another name")));
    let alias = |after: &str| after.trim_start().starts_with("as ");
    for (at, name) in code.match_indices("known") {
        if word_before(&code[..at + name.len()]) == name && alias(&code[at + name.len()..]) {
            return renamed(at, name);
        }
    }
    let known: Vec<_> = taken(&code, "known").collect();
    for &(at, path) in &known {
        let Some(list) = list(word_after(path)) else {
            continue;
        };
        let after = &path[list.len()..];
        let group = after.strip_prefix("::{").and_then(|g| g.split('}').next());
        let mut own = (group.into_iter().flat_map(|g| g.split(',')))
            .filter_map(|one| one.trim_start().strip_prefix("self"));
        if alias(after) || own.any(alias) {
            return renamed(at, list);
        }
    }
    let mut found = Vec::new();
    for (at, _) in code.match_indices("::") {
        let Some(list) = list(word_before(&code[..at])) else {
            continue;
        };
        let path = &code[at + 2..];
        let names = match path.strip_prefix('{') {
            Some(group) => group.split('}').next().unwrap_or(group),
            None => word_after(path),
        };
        let start = at + 2 + usize::from(path.starts_with('{'));
        // Every name, or the one a macro's caller says.
        let all = path.starts_with('*') || names.split(',').any(|n| n.trim() == "*");
        if all || path.starts_with('$') {
            let before = code[..at - list.len()].strip_suffix("::");
            let ours = match before {
                Some(path) => word_before(path) == "known",
                None => known.iter().any(|(_, path)| word_after(path) == list),
            };
            if ours {
                let sign = if all { '*' } else { '$' };
                return Err((line(&code, at), format!("`{list}::{sign}`")));
            }
        }
        for name in names.split(|c| !in_word(c)).filter(|n| !n.is_empty()) {
            // A lowercase word is a function's name, or the `as` of another.
            if !name.contains(|c: char| c.is_ascii_lowercase()) {
                let at = start + (name.as_ptr() as usize - names.as_ptr() as usize);
                found.push((line(&code, at), list, name.to_owned()));
            }
        }
    }
    Ok(found)
}

/// Each path in the source under `root` that could be a name of a list, as
/// [`listed`] finds them.
pub fn listed_names(root: &Path) -> Result<Vec<Use>> {
    let mut found = Vec::new();
    for (rel, path) in sources(root)? {
        let text = std::fs::read_to_string(path)?;
        let uses = listed(&text).map_err(|(line, what)| {
            anyhow::anyhow!("{rel}:{line}: {what} hides which names are used: write each one out")
        })?;
        found.extend((uses.into_iter()).map(|(line, list, name)| Use {
            at: format!("{rel}:{line}"),
            list,
            name,
        }));
    }
    Ok(found)
}

/// The names the source under `root` uses, for
/// [`NAMES_LOCK`](crate::known::NAMES_LOCK): from `dump`, else from the lock
/// itself, which then loses those no longer used. Those written by hand are
/// left out. One the lock has and the game doesn't is an error, by its file and
/// line.
pub fn names(root: &Path, dump: Option<&Dump>) -> Result<Names> {
    let (locked, hand) = (Names::lock(root, dump.is_some())?, Names::by_hand(root)?);
    let game = dump.map_or_else(|| Ok(locked.clone()), Dump::known)?;
    let mut names = Names::default();
    for Use { at, list, name } in listed_names(root)? {
        if hand.get(list, &name).is_some() {
            continue;
        }
        if let Some(known) = game.get(list, &name) {
            names.add(list, name, known.clone());
        } else if locked.get(list, &name).is_some() {
            bail!(
                "{at}: the game has no {list}::{name}. If it does, by another spelling or in a file we don't read, {NAMES_TOML} takes it"
            );
        }
    }
    Ok(names)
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
    use crate::known::NAMES_LOCK;
    use crate::lock::HEAD;
    use crate::{fixture, hash, write_all};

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
        let files = [
            ("crates/fake/src/a/b.rs", text),
            ("crates/fake/src/notes.txt", "SageOfFake::Step09"),
            ("crates/fake/target/x.rs", "SageOfFake::Step09"),
            ("crates/oot-api/src/lib.rs", "SageOfFake::Step09"),
        ];
        write_all(&root, &files);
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

    /// What [`listed`] finds in `text`, each as `LINE LIST::NAME`.
    fn lists(text: &str) -> Vec<String> {
        let found = listed(text).unwrap().into_iter();
        (found.map(|(line, list, name)| format!("{line} {list}::{name}"))).collect()
    }

    #[test]
    fn a_name_is_found_by_its_path_or_in_a_group() {
        let text = "\
use zootr_game::known::{actor, item::{self, FAKE_BOMB}};
use crate::known::map::{
    FAKE_HILL_ADULT,
    FAKE_HILL_CHILD as HILL,
};
give(item::FAKE_SHIELD); known::flag::FAKE_IS_OPEN.get();
";
        let want = [
            "1 item::FAKE_BOMB",
            "3 map::FAKE_HILL_ADULT",
            "4 map::FAKE_HILL_CHILD",
            "4 map::HILL",
            "6 item::FAKE_SHIELD",
            "6 flag::FAKE_IS_OPEN",
        ];
        assert_eq!(lists(text), want);
    }

    #[test]
    fn what_only_looks_like_a_name_is_not_one() {
        let text = "\
// item::FAKE_BOMB
let x = \"item::FAKE_BOMB\"; my_item::FAKE_BOMB; item::get(3); field::FAKE;
use crate::actor::*;
use crate::fake::{map as made};
";
        assert_eq!(lists(text), Vec::<String>::new());
    }

    #[test]
    fn a_use_that_hides_its_names_is_refused_by_its_line() {
        for (text, what) in [
            ("\nuse crate::known::item::*;", "`item::*`"),
            ("\nuse zootr_game::known::{map::*, item};", "`map::*`"),
            ("use known::actor;\nuse actor::*;", "`actor::*`"),
            (
                "\nuse crate::known::{self, item as i};",
                "`item` under another name",
            ),
            (
                "\nuse crate::known::map as maps;",
                "`map` under another name",
            ),
            (
                "\nuse known::item::{FAKE_BOMB, self as i};",
                "`item` under another name",
            ),
            (
                "\nuse zootr_game::{known as k, items};",
                "`known` under another name",
            ),
            (
                "use known::item;\nmacro_rules! m { ($n:ident) => { item::$n } }",
                "`item::$`",
            ),
        ] {
            assert_eq!(listed(text).unwrap_err(), (2, what.to_owned()), "{text}");
        }
    }

    /// A workspace whose source is `text`, whose lock has `locked`'s lines and
    /// which has one name by hand.
    fn named(name: &str, text: &str, locked: &str) -> scratch::Scratch {
        let ws = workspace(name, text);
        let hand = "[flag]\nFAKE_PART = \"00000000000000ab\"\n";
        write_all(&ws, &[(NAMES_LOCK, locked), (NAMES_TOML, hand)]);
        ws
    }

    /// `entry::TAKEN` is another module's, which no list has.
    const USED: &str = "item::FAKE_BOMB; flag::FAKE_PART; item::FAKE_BOMB; entry::TAKEN";

    #[test]
    fn the_names_lock_is_the_names_in_use() {
        let dump = Dump::open(&fixture::dump("uses-names-dump")).unwrap();
        // A conflict's line is skipped, and one no longer used goes.
        let ws = named(
            "uses-names",
            USED,
            "<<<<<<< HEAD\nactor NPC_FAKE 0000000000000001\n",
        );
        let lock = names(&ws, Some(&dump)).unwrap().to_string();
        let want = format!("{HEAD}\nitem FAKE_BOMB {:016x}\n", hash("Item_FakeBomb"));
        assert_eq!(lock, want);

        // With no dump the lock's own are asked.
        let ws = named(
            "uses-names-none",
            USED,
            &format!("{want}actor NPC_FAKE 0000000000000001\n"),
        );
        assert_eq!(names(&ws, None).unwrap().to_string(), want);
    }

    #[test]
    fn a_name_the_game_lost_is_an_error_by_its_line() {
        let dump = Dump::open(&fixture::dump("uses-lost-dump")).unwrap();
        let ws = named(
            "uses-lost",
            "\nitem::FAKE_GONE",
            "item FAKE_GONE 0000000000000001\n",
        );
        let err = names(&ws, Some(&dump)).unwrap_err().to_string();
        assert!(
            err.starts_with("crates/fake/src/a/b.rs:2: the game has no item::FAKE_GONE"),
            "{err}"
        );
    }
}
