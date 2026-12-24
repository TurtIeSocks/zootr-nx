//! Keeps the game's own names out of our source as text. A name is written
//! as a `known::*` const (`n!(0x…)`), or in the logic vocabulary. This scans
//! a checkout and finds each game-shaped identifier. The first scan knows
//! the game's prefixes. The second asks the dump, so a name with any prefix
//! (or none) is found too. The tests below run both over this checkout, and
//! `zootr probe guard` over any other.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

/// The prefixes the game's identifiers start with.
const PREFIXES: [&str; 8] = ["Item", "TBox", "Obj", "Armor", "Npc", "Enemy", "Dm", "Beat"];

/// Where a checkout keeps its [`Lists`], from the workspace root.
const LISTS: &str = "crates/zootr-game/src/known/guard.toml";

/// What the guard scans and skips: `guard.toml`, read from the tree being
/// scanned, so a checkout is judged by its own lists whichever build scans
/// it. A key this build doesn't know is skipped.
#[derive(Deserialize)]
struct Lists {
    /// What to scan, under the workspace root.
    scanned: Vec<Scanned>,
    /// Files the guard skips: its own examples.
    own_examples: Vec<String>,
    /// Files that hold a name as text because nothing can read it from the
    /// dump there.
    no_dump: Vec<String>,
}

#[derive(Deserialize)]
struct Scanned {
    folder: String,
    extension: String,
}

impl Lists {
    fn read(root: &Path) -> Result<Self> {
        let file = root.join(LISTS);
        let text = std::fs::read_to_string(&file)
            .with_context(|| format!("reading {}", file.display()))?;
        let lists: Self =
            toml::from_str(&text).with_context(|| format!("parsing {}", file.display()))?;
        // The lists are the scanned branch's own, so none may lead the scan
        // out of its checkout, by `..`, a full path or a link. A folder
        // that isn't there fails in the scan.
        let real = root.canonicalize()?;
        for Scanned { folder, .. } in &lists.scanned {
            if let Ok(dir) = root.join(folder).canonicalize() {
                ensure!(
                    dir.starts_with(&real),
                    "{} scans `{folder}`, outside the checkout",
                    file.display()
                );
            }
        }
        Ok(lists)
    }
}

/// What both scans found under a root, each a `file:line: name`.
pub struct Found {
    /// Identifiers shaped like the game's, by its prefixes.
    pub shaped: Vec<String>,
    /// Words that are, exactly, names in the dump.
    pub in_dump: Vec<String>,
}

/// Both scans over the checkout at `root`, by its own lists. `in_dump` says
/// whether a word is a name in the dump.
pub fn scan(root: &Path, in_dump: impl Fn(&str) -> bool) -> Result<Found> {
    let lists = Lists::read(root)?;
    let texts = scanned_texts(root, &lists)?;
    Ok(Found {
        shaped: each_line(&texts, names_in),
        in_dump: each_line(&texts, |line| dump_names_in(line, &in_dump)),
    })
}

/// Whether `word`, what follows a prefix and its `_`, is a game name. Made-up
/// fixtures (`Item_A`, `Dm_X_0000`) and bare prefixes (`Item_Melody_`, for a
/// name that goes on) are not.
fn is_name(word: &str) -> bool {
    if !word.starts_with(|c: char| c.is_ascii_uppercase()) || word.ends_with('_') {
        return false;
    }
    !word.split('_').all(|part| {
        part.bytes().all(|b| b.is_ascii_digit())
            || (part.len() == 1 && part.starts_with(|c: char| c.is_ascii_uppercase()))
    })
}

/// The game names in `line`, as written. A part marked `Fake`
/// (`Item_FakeBow`) makes a test's name read as made up, and one marked
/// `Rando` names an actor of our own.
fn names_in(line: &str) -> Vec<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut found = Vec::new();
    for prefix in PREFIXES {
        for (at, _) in line.match_indices(prefix) {
            let (before, after) = (&line[..at], &line[at + prefix.len()..]);
            let Some(rest) = after.strip_prefix('_') else {
                continue;
            };
            if before.ends_with(word) {
                continue;
            }
            let end = rest.find(|c: char| !word(c)).unwrap_or(rest.len());
            let made_up =
                (rest[..end].split('_')).any(|p| p.starts_with("Fake") || p.starts_with("Rando"));
            if is_name(&rest[..end]) && !made_up {
                found.push(format!("{prefix}_{}", &rest[..end]));
            }
        }
    }
    found
}

/// The files with `extension` under `dir`. A link is never followed: the
/// checkout may be someone's branch, and a link could lead out of it or
/// back into itself.
pub(crate) fn files(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) -> Result<()> {
    let listing = || format!("listing {}", dir.display());
    for entry in std::fs::read_dir(dir).with_context(listing)? {
        let entry = entry.with_context(listing)?;
        let path = entry.path();
        let name = entry.file_name();
        // The entry's own type, not what a link points at.
        let kind = entry.file_type().with_context(listing)?;
        if kind.is_dir() {
            if name != "target"
                && name != "node_modules"
                && !name.to_string_lossy().starts_with('.')
            {
                files(&path, extension, out)?;
            }
        } else if kind.is_file() && path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
    Ok(())
}

/// Each scanned file under `root` as `(relative path, text)`, sorted. Fails
/// rather than call clean what it couldn't read, or a listed folder with
/// nothing in it to scan.
fn scanned_texts(root: &Path, lists: &Lists) -> Result<Vec<(String, String)>> {
    let mut paths = Vec::new();
    for Scanned { folder, extension } in &lists.scanned {
        let before = paths.len();
        files(&root.join(folder), extension, &mut paths)?;
        ensure!(
            paths.len() > before,
            "`{folder}` has no .{extension} file to scan"
        );
    }
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let rel = path.strip_prefix(root).unwrap_or(&path);
        let rel = rel.to_string_lossy().replace('\\', "/");
        let skipped = lists.own_examples.iter().chain(&lists.no_dump);
        if skipped.into_iter().any(|p| rel.starts_with(p.as_str())) {
            continue;
        }
        let text = std::fs::read_to_string(&path).with_context(|| format!("reading {rel}"))?;
        out.push((rel, text));
    }
    Ok(out)
}

/// Every `file:line: name` in `texts`, for each name `find` finds in a line.
pub(crate) fn each_line(
    texts: &[(String, String)],
    find: impl Fn(&str) -> Vec<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (rel, text) in texts {
        for (i, line) in text.lines().enumerate() {
            let found = find(line).into_iter();
            out.extend(found.map(|name| format!("{rel}:{}: {name}", i + 1)));
        }
    }
    out
}

/// The identifier-shaped words in `line` with an underscore, as written:
/// `[A-Z][A-Za-z0-9]*(_[A-Za-z0-9]+)+`, whole (not part of a longer word).
fn underscored_words(line: &str) -> Vec<&str> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let shaped = |w: &str| {
        w.starts_with(|c: char| c.is_ascii_uppercase())
            && w.contains('_')
            && w.split('_').skip(1).all(|part| !part.is_empty())
    };
    line.split(|c: char| !word(c))
        .filter(|w| shaped(w))
        .collect()
}

/// The words of `line` that `in_dump` says are names in the dump, unless
/// one is a made-up fixture.
fn dump_names_in(line: &str, in_dump: impl Fn(&str) -> bool) -> Vec<String> {
    let real = |name: &&str| {
        let rest = name.split_once('_').map_or("", |(_, rest)| rest);
        is_name(rest) && in_dump(name)
    };
    let words = underscored_words(line).into_iter();
    words.filter(real).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This checkout's workspace root.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn no_game_name_is_written_as_text() {
        let found = scan(&root(), |_| false).unwrap().shaped;
        assert!(
            found.is_empty(),
            "game names written as text. Use a `known::*` const (`n!(0x…)`, hash \
             from `zootr probe hash`), a logic vocabulary word, a glyph in the \
             app, or a made-up name like `Item_A` in a test:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn a_game_shaped_name_is_found_and_a_fixture_is_not() {
        let name = |prefix: &str, rest: &str| format!("{prefix}_{rest}");
        let real = format!("let x = \"{}\";", name("Item", "Hookshot"));
        assert_eq!(names_in(&real), [name("Item", "Hookshot")]);
        let path = format!(
            "{}/{}.pack",
            name("Pack", "Actor"),
            name("Enemy", "Stinger_02")
        );
        assert_eq!(names_in(&path), [name("Enemy", "Stinger_02")]);
        for fine in [
            "Item_A",
            "Npc_N_02",
            "Dm_X_0000",
            "Item_Melody_{s}",
            "Mt_Item_FakeMedal_Forest",
            "Objective_FakeThing",
            "Item_FakeBow",
            "Item_RandoFakeBag_Small",
            "Obj_FakeHeart_Piece",
            "Item_",
            "Obj_lower",
        ] {
            assert!(names_in(fine).is_empty(), "{fine}");
        }
    }

    #[test]
    fn no_dump_name_is_written_as_text() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let found = scan(&root(), crate::known::is_dump_name).unwrap().in_dump;
        assert!(
            found.is_empty(),
            "names from the game's data written as text. Use a `known::*` const \
             (`n!(0x…)`, hash from `zootr probe hash`), say it in words in a \
             comment, or a made-up name like `Map_A` in a test:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn an_underscored_word_is_found_whole_and_a_fixture_is_not_a_hit() {
        let name = |a: &str, b: &str| format!("{a}_{b}");
        let line = format!(
            "f(\"{}\", x{}, {}_);",
            name("Map", "FakeReal"),
            name("Y", "z"),
            "Item"
        );
        assert_eq!(underscored_words(&line), [name("Map", "FakeReal")]);
        let has = |n: &str| n == name("Map", "FakeReal");
        let hits = |text: &str| dump_names_in(text, has);
        assert_eq!(hits(&line), [name("Map", "FakeReal")]);
        assert!(hits(&name("Map", "Other")).is_empty());
        assert!(hits(&name("Map", "A")).is_empty());
    }

    #[test]
    fn a_checkout_is_judged_by_its_own_lists() {
        let dir = scratch::dir("guard-lists");
        let lists = dir.join(LISTS);
        std::fs::create_dir_all(lists.parent().unwrap()).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let name = format!("{}_{}", "Map", "FakeReal");
        std::fs::write(dir.join("src/kept.rs"), &name).unwrap();
        std::fs::write(dir.join("src/skipped.rs"), &name).unwrap();
        let text = r#"
            scanned = [{ folder = "src", extension = "rs" }]
            own_examples = []
            no_dump = ["src/skipped.rs"]
            a_key_of_a_later_build = true
        "#;
        std::fs::write(&lists, text).unwrap();
        let kept = [format!("src/kept.rs:1: {name}")];
        let found = scan(&dir, |word| word == name).unwrap();
        assert_eq!(found.in_dump, kept);
        assert!(found.shaped.is_empty());

        // Nor do its lists or its links lead the scan out of it.
        #[cfg(unix)]
        {
            let outside = scratch::dir("guard-outside");
            std::fs::create_dir_all(&*outside).unwrap();
            std::fs::write(outside.join("far.rs"), &name).unwrap();
            std::os::unix::fs::symlink(&*outside, dir.join("src/far")).unwrap();
            std::os::unix::fs::symlink(&dir, dir.join("src/around")).unwrap();
            let found = scan(&dir, |word| word == name).unwrap();
            assert_eq!(found.in_dump, kept, "a link is not followed");
            std::os::unix::fs::symlink(&*outside, dir.join("out")).unwrap();
            std::fs::write(&lists, text.replace("\"src\"", "\"out\"")).unwrap();
            assert!(
                scan(&dir, |_| false).is_err(),
                "a folder that is a link out"
            );
        }
        // A listed folder with nothing to scan isn't a clean one.
        std::fs::write(&lists, text.replace("\"src\"", "\"crate\"")).unwrap();
        assert!(scan(&dir, |_| false).is_err(), "a folder that isn't there");
        std::fs::write(&lists, text.replace("\"rs\"", "\"ts\"")).unwrap();
        assert!(scan(&dir, |_| false).is_err(), "a folder with no such file");
        // Nor is one with a file that can't be read.
        std::fs::write(&lists, text).unwrap();
        std::fs::write(dir.join("src/odd.rs"), b"\xff").unwrap();
        assert!(scan(&dir, |_| false).is_err(), "a file that isn't text");
        std::fs::write(&lists, text.replace("\"src\"", "\"..\"")).unwrap();
        assert!(
            scan(&dir, |_| false).is_err(),
            "a folder above the checkout"
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert!(scan(&dir, |_| false).is_err(), "a tree with no lists");
    }
}
