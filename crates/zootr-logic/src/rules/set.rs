//! `zootr logic set`: one check's entry in the rule files, edited line by
//! line so comments and order stay. `toml_edit` refuses hashes above
//! `i64::MAX`, which most check hashes are. An entry is found by where the
//! loaded [`Book`] says it's written.

use std::cmp::{Ordering, Reverse};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::{Book, data};
use crate::vocab;
use crate::world::Era;

/// What `logic set` changes. `None` leaves a field as it is.
#[derive(Default)]
pub struct Edit {
    pub name: Option<String>,
    pub needs: Option<String>,
    pub place: Option<(String, Era)>,
}

/// Sets a check's fields in the rule files under `dir`, then loads every
/// file as the game would and writes only if that works. The entry edited
/// is the check's hand rule. A check with no hand rule gets one on the
/// entry that names it, else in its place's root `checks.toml`; `new`
/// names its area and generated name, read only then. A name is set
/// where the check's name is written, since it's written once. A check a
/// live room rules is refused: its rule is the room's. Returns the files
/// written.
pub fn set(
    dir: &Path,
    hash: u64,
    edit: &Edit,
    new: impl FnOnce() -> Result<(String, String)>,
) -> Result<Vec<PathBuf>> {
    let mut tree = data::read(dir)?;
    let book = Book::from_tree(&data::pairs(&tree)).context("the rules don't load as they are")?;
    let named = crate::check_names::origin_in(&data::pairs(&tree), hash)?;
    let hand = book.check(hash).filter(|e| !e.room);
    // The name goes where it's written, when it's written elsewhere.
    let (name, rest) = split_name(edit);
    let mut written = vec![];
    let named_apart = named
        .as_ref()
        .filter(|n| hand.is_none_or(|h| h.origin != **n));
    if let (Some(origin), Some(name)) = (named_apart, &name) {
        written.push(set_at(&mut tree, origin, "[[check]]", fields(name))?);
    }
    let rule = match named_apart {
        Some(_) => rest,
        None => Edit {
            name: edit.name.clone(),
            ..rest
        },
    };
    let rule_edits = rule.name.is_some() || rule.needs.is_some() || rule.place.is_some();
    match (hand, book.check(hash)) {
        (Some(entry), _) => {
            if rule_edits {
                written.push(set_at(
                    &mut tree,
                    &entry.origin,
                    "[[check]]",
                    fields(&rule),
                )?);
            }
        }
        (None, Some(e)) if rule_edits => anyhow::bail!(
            "check {hash} is ruled by its room at {}: set it there with `logic room-set`",
            e.origin
        ),
        (None, Some(_)) => {}
        (None, None) => {
            let rule = Edit {
                needs: Some(rule.needs.clone().unwrap_or_else(|| "always".to_owned())),
                ..rule
            };
            match &named {
                // A name-only entry becomes the rule.
                Some(origin) => {
                    written.push(set_at(&mut tree, origin, "[[check]]", fields(&rule))?)
                }
                None => {
                    let (area, name) = new()?;
                    let path = place_file(&book, &area)?;
                    let at = match tree.iter().position(|(p, _)| *p == path) {
                        Some(at) => at,
                        None => {
                            tree.push((path, String::new()));
                            tree.len() - 1
                        }
                    };
                    tree[at].1 = append(&tree[at].1, hash, &name, &rule);
                    written.push(at);
                }
            }
        }
    }
    written.dedup();
    write_checked(dir, &tree, &written)
}

/// An edit's name alone, as its own edit, and the rest of it.
fn split_name(edit: &Edit) -> (Option<Edit>, Edit) {
    let name = (edit.name.clone()).map(|n| Edit {
        name: Some(n),
        ..Default::default()
    });
    let rest = Edit {
        name: None,
        needs: edit.needs.clone(),
        place: edit.place.clone(),
    };
    (name, rest)
}

/// Sets `fields` in the `table` entry at `origin` in `tree`. Returns its
/// file's index.
pub(super) fn set_at(
    tree: &mut [(String, String)],
    origin: &data::Origin,
    table: &str,
    fields: Vec<(&str, String)>,
) -> Result<usize> {
    let at = file_at(tree, &origin.path)?;
    let range = entry_at(&tree[at].1, table, origin.line)
        .with_context(|| format!("no {table} at {origin}"))?;
    tree[at].1 = set_in(&tree[at].1, range, fields);
    Ok(at)
}

/// The root `checks.toml` of the place whose maps hold `area`, a map's
/// node, or whose folder is its name.
fn place_file(book: &Book, area: &str) -> Result<String> {
    let folder = super::rooms::folder(area);
    let place = (book.places.iter())
        .find(|p| p.holds(area))
        .or_else(|| book.places.iter().find(|p| p.folder == folder))
        .with_context(|| format!("no place holds {area}: add its rule by hand"))?;
    Ok(format!("{}/checks.toml", place.path()))
}

/// Which of `tree`'s files is at `path`.
pub(super) fn file_at(tree: &[(String, String)], path: &str) -> Result<usize> {
    (tree.iter().position(|(p, _)| p == path)).with_context(|| format!("no {path}"))
}

/// Which of `tree`'s files is at `path`, a new one of `header` pushed
/// where none is.
pub(super) fn file_or_new(tree: &mut Vec<(String, String)>, path: String, header: &str) -> usize {
    file_at(tree, &path).unwrap_or_else(|_| {
        tree.push((path, header.to_owned()));
        tree.len() - 1
    })
}

/// By path, then each file's last entry first, so an edit moves no line
/// one still to come starts on.
pub(super) fn by_path_last_first(a: &data::Origin, b: &data::Origin) -> Ordering {
    (&a.path, Reverse(a.line)).cmp(&(&b.path, Reverse(b.line)))
}

/// The lines of the `table` entry whose table line is line `line`, from
/// 1, of `text`.
pub(super) fn entry_at(text: &str, table: &str, line: u32) -> Option<Range<usize>> {
    let start = usize::try_from(line).ok()?.checked_sub(1)?;
    entries(text, table).find(|r| r.start == start)
}

/// Writes files `at` of the edited `tree` under `dir`, only if every file
/// still loads. Returns their paths.
pub(super) fn write_checked(
    dir: &Path,
    tree: &[(String, String)],
    at: &[usize],
) -> Result<Vec<PathBuf>> {
    Book::from_tree(&data::pairs(tree)).context("the edited rules don't load, nothing written")?;
    let mut out = vec![];
    for &at in at {
        let path = dir.join(&tree[at].0);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, &tree[at].1)?;
        out.push(path);
    }
    Ok(out)
}

/// The lines of the `table` entry whose line after the table line is
/// `key`, from its table line to the blank, comment or table line after it.
pub(super) fn block(text: &str, table: &str, key: &str) -> Option<Range<usize>> {
    let lines: Vec<&str> = text.lines().collect();
    entries(text, table).find(|r| lines.get(r.start + 1) == Some(&key))
}

/// Each `table` entry's lines, from its table line to the blank, comment
/// or table line after it.
fn entries(text: &str, table: &str) -> std::vec::IntoIter<Range<usize>> {
    let lines: Vec<&str> = text.lines().collect();
    let end = |at: usize| {
        (at + 1..lines.len())
            .find(|&i| {
                let l = lines[i].trim();
                l.is_empty() || l.starts_with('[') || l.starts_with('#')
            })
            .unwrap_or(lines.len())
    };
    (0..lines.len())
        .filter(|&i| lines[i] == table)
        .map(|at| at..end(at))
        .collect::<Vec<_>>()
        .into_iter()
}

/// A way into a place whose need `logic set-exit` or `set-inside` sets.
pub enum Way {
    Exit { from: String, to: String },
    Inside { place: String },
}

impl Way {
    /// Where its entry is written in `book`, its places named by their
    /// words.
    fn origin<'a>(&self, book: &'a Book) -> Result<&'a data::Origin> {
        let found = match self {
            Way::Exit { from, to } => {
                let (from, to) = (vocab::node(from)?, vocab::node(to)?);
                (book.exits.iter())
                    .find(|e| e.from == from && e.to == to)
                    .map(|e| &e.origin)
            }
            Way::Inside { place } => {
                let place = vocab::node(place)?;
                (book.insides.iter())
                    .find(|e| e.place == place)
                    .map(|e| &e.origin)
            }
        };
        found.context("no such exit or inside rule")
    }

    fn table(&self) -> &'static str {
        match self {
            Way::Exit { .. } => "[[exit]]",
            Way::Inside { .. } => "[[inside]]",
        }
    }
}

/// Sets a hand exit's or inside rule's need in the rule files under
/// `dir`, then writes only if every file still loads. Returns the file.
/// An exit written once for every map under a folder is set for them all.
pub fn set_way(dir: &Path, way: &Way, needs: &str) -> Result<PathBuf> {
    let mut tree = data::read(dir)?;
    let book = Book::from_tree(&data::pairs(&tree)).context("the rules don't load as they are")?;
    let origin = way.origin(&book)?.clone();
    let at = set_at(
        &mut tree,
        &origin,
        way.table(),
        vec![("needs", quote(needs))],
    )?;
    let mut written = write_checked(dir, &tree, &[at])?;
    Ok(written.remove(0))
}

/// `text` with `fields` set in the entry at `range`.
pub(super) fn set_in(text: &str, range: Range<usize>, fields: Vec<(&str, String)>) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    set_lines(&mut lines, range, fields);
    lines.join("\n") + if text.ends_with('\n') { "\n" } else { "" }
}

/// Each `key = value` set in `range`: replaced where its line is, added
/// at the end of the entry where it isn't.
pub(super) fn set_lines(
    lines: &mut Vec<String>,
    mut range: Range<usize>,
    fields: Vec<(&str, String)>,
) {
    for (key, value) in fields {
        let line = format!("{key} = {value}");
        let prefix = format!("{key} = ");
        match range.clone().find(|&i| lines[i].starts_with(&prefix)) {
            Some(i) => lines[i] = line,
            None => {
                lines.insert(range.end, line);
                range.end += 1;
            }
        }
    }
}

/// The `key = value` lines an edit writes, values quoted as TOML strings.
fn fields(edit: &Edit) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if let Some(name) = &edit.name {
        out.push(("name", quote(name)));
    }
    if let Some(needs) = &edit.needs {
        out.push(("needs", quote(needs)));
    }
    if let Some((place, era)) = &edit.place {
        out.push(("place", quote(place)));
        out.push(("era", quote(&era.to_string())));
    }
    out
}

/// `s` as a TOML string.
pub fn quote(s: &str) -> String {
    toml::Value::String(s.to_owned()).to_string()
}

/// `text` with a new entry for `hash` at the end. A rule needs a name and
/// a need: `name` and `always` unless the edit gives them.
fn append(text: &str, hash: u64, name: &str, edit: &Edit) -> String {
    let edit = Edit {
        name: Some(edit.name.clone().unwrap_or_else(|| name.to_owned())),
        needs: Some(edit.needs.clone().unwrap_or_else(|| "always".to_owned())),
        place: edit.place.clone(),
    };
    let mut out = match text.trim_end() {
        "" => String::new(),
        text => format!("{text}\n\n"),
    };
    out += &format!("[[check]]\nhash = {hash}\n");
    for (key, value) in fields(&edit) {
        out += &format!("{key} = {value}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::rooms::tree::AREAS;

    /// The lines of `hash`'s `[[check]]` entry.
    fn check(text: &str, hash: u64) -> Option<Range<usize>> {
        block(text, "[[check]]", &format!("hash = {hash}"))
    }

    const FILE: &str = "# Fake Hill.\n\n# By the gate.\n[[check]]\nhash = 18000000000000000001\nname = \"Gate chest\"\nneeds = \"always\"\n\n[[check]]\nhash = 7\nname = \"Hill pot\"\nneeds = \"child\"\n";

    #[test]
    fn an_edit_changes_its_lines_and_keeps_the_rest() {
        let edit = Edit {
            needs: Some("adult".into()),
            place: Some(("fake-hill".into(), Era::Adult)),
            ..Default::default()
        };
        let at = entry_at(FILE, "[[check]]", 4).unwrap();
        let got = set_in(FILE, at, fields(&edit));
        assert_eq!(
            got,
            FILE.replace(
                "needs = \"always\"\n",
                "needs = \"adult\"\nplace = \"fake-hill\"\nera = \"adult\"\n"
            )
        );
        let named = Edit {
            name: Some("Hill \"pot\"".into()),
            ..Default::default()
        };
        let pot = check(FILE, 7).unwrap();
        assert_eq!(entry_at(FILE, "[[check]]", 9), Some(pot.clone()));
        let got = set_in(FILE, pot, fields(&named));
        assert!(got.ends_with("name = 'Hill \"pot\"'\nneeds = \"child\"\n"));
        // Only a table line at the line given.
        assert_eq!(entry_at(FILE, "[[check]]", 5), None);
        assert_eq!(entry_at(FILE, "[[exit]]", 4), None);
    }

    #[test]
    fn a_check_with_no_entry_gets_one_at_the_end() {
        let edit = Edit {
            needs: Some("child".into()),
            ..Default::default()
        };
        let got = append(FILE, 9, "Fake Hill Rock", &edit);
        assert!(got.starts_with(FILE));
        let entry = "[[check]]\nhash = 9\nname = \"Fake Hill Rock\"\nneeds = \"child\"\n";
        assert!(got.ends_with(&format!("\n\n{entry}")));
        assert!(check(&got, 9).is_some());
        assert_eq!(check(FILE, 9), None);
        // A new file starts with it.
        assert_eq!(append("", 9, "Fake Hill Rock", &edit), entry);
    }

    #[test]
    fn a_new_check_goes_to_its_place_s_root_file() {
        needs_names!();
        let book = Book::load().unwrap();
        let well = crate::known::map::BOTTOM_OF_THE_WELL.get();
        assert_eq!(
            place_file(&book, well).unwrap(),
            "areas/bottom-of-the-well/checks.toml"
        );
        assert!(place_file(&book, "FakeField").is_err());
    }

    /// The data tree built in, written under a scratch dir.
    fn scratch_tree(name: &str) -> scratch::Scratch {
        let dir = scratch::dir(name);
        for (path, text) in data::BUILT_IN {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    #[test]
    fn a_need_that_doesnt_parse_is_refused_and_nothing_written() {
        needs_names!();
        let dir = scratch_tree("zootr-logic-set");
        let book = Book::load().unwrap();
        // A hand rule moved into a place's files.
        let (hash, entry) = (book.checks())
            .find(|(_, e)| !e.room && e.origin.path.starts_with(AREAS))
            .unwrap();
        let path = dir.join(&entry.origin.path);
        let text = fs::read_to_string(&path).unwrap();
        let bad = Edit {
            needs: Some("child and (".into()),
            ..Default::default()
        };
        let none = || unreachable!("the check has an entry");
        assert!(set(&dir, hash, &bad, none).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        let good = Edit {
            needs: Some("always".into()),
            ..Default::default()
        };
        assert_eq!(
            set(&dir, hash, &good, none).unwrap(),
            std::slice::from_ref(&path)
        );
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(written.lines().count(), text.lines().count());
        let line = usize::try_from(entry.origin.line).unwrap();
        assert_eq!(
            written.lines().nth(line),
            Some(format!("hash = {hash}").as_str())
        );
        // A check a live room rules is the room's.
        if let Some((room, _)) = (book.checks()).find(|(_, e)| e.room) {
            let err = set(&dir, room, &good, none).unwrap_err().to_string();
            assert!(err.contains("room-set"), "{err}");
        }
    }

    /// A name is written once: `logic set` sets it where it's written, and
    /// a rule for a check named alone takes its name-only entry.
    #[test]
    fn a_name_is_set_where_it_is_written() {
        needs_names!();
        let dir = scratch_tree("zootr-logic-set-name");
        // Every check in the data has a rule, so one silver rupee's spot
        // loses its drawn entry here: named alone, with no rule.
        let room = dir.join("areas/ice-cavern/room-03-spinning-blade-room/checks.drawn.toml");
        let text = fs::read_to_string(&room).unwrap();
        let blocks = text.split("\n\n");
        let kept: Vec<&str> = blocks
            .filter(|b| !b.contains("hash = 12272902984026919757\n"))
            .collect();
        fs::write(&room, kept.join("\n\n")).unwrap();
        let tree = data::read(&dir).unwrap();
        let book = Book::from_tree(&data::pairs(&tree)).unwrap();
        // A check named alone, with no rule of its own anywhere.
        let (hash, origin) = (crate::check_names::all().keys())
            .filter(|h| book.check(**h).is_none())
            .filter_map(|&h| {
                let o = crate::check_names::origin_in(&data::pairs(&tree), h).unwrap()?;
                Some((h, o))
            })
            .find(|(h, o)| {
                // Named alone: no `setting` or `impossible` the book drops.
                let text = fs::read_to_string(dir.join(&o.path)).unwrap();
                let at = (text.find(&format!("hash = {h}\n")))
                    .or_else(|| text.find(&format!("hash = {h:#x}\n")));
                let entry = at.map(|i| text[i..].split("\n\n").next().unwrap().to_owned());
                entry.is_some_and(|e| e.lines().count() == 2)
            })
            .unwrap();
        let path = dir.join(&origin.path);
        let lines_before = fs::read_to_string(&path).unwrap().lines().count();
        let edit = Edit {
            name: Some("KF Fake Renamed Chest".into()),
            needs: Some("child".into()),
            ..Default::default()
        };
        let none = || unreachable!("the check is named");
        assert_eq!(
            set(&dir, hash, &edit, none).unwrap(),
            std::slice::from_ref(&path)
        );
        let tree = data::read(&dir).unwrap();
        let book = Book::from_tree(&data::pairs(&tree)).unwrap();
        let entry = book.check(hash).unwrap();
        assert_eq!(entry.origin, origin, "the name-only entry is the rule");
        let named = crate::check_names::origin_in(&data::pairs(&tree), hash).unwrap();
        assert_eq!(named, Some(origin));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("name = \"KF Fake Renamed Chest\"\nneeds = \"child\""));
        assert_eq!(text.lines().count(), lines_before + 1);
    }

    #[test]
    fn an_exit_is_set_where_it_is_written() {
        needs_names!();
        let dir = scratch_tree("zootr-logic-set-exit");
        let book = Book::load().unwrap();
        // One written for a folder: set once, through either map.
        let exit = (book.exits.iter())
            .find(|e| {
                fs::read_to_string(dir.join(&e.origin.path))
                    .unwrap()
                    .lines()
                    .nth(usize::try_from(e.origin.line).unwrap())
                    .is_some_and(|l| l.starts_with("from = ") && l.contains('/'))
            })
            .unwrap();
        let word = |node: &str| vocab::Place::from_name(node).unwrap().to_string();
        let way = Way::Exit {
            from: word(&exit.from),
            to: word(&exit.to),
        };
        let path = set_way(&dir, &way, "bow").unwrap();
        assert_eq!(path, dir.join(&exit.origin.path));
        let tree = data::read(&dir).unwrap();
        let book = Book::from_tree(&data::pairs(&tree)).unwrap();
        let set: Vec<_> = (book.exits.iter())
            .filter(|e| e.origin == exit.origin)
            .map(|e| e.needs.as_str())
            .collect();
        assert!(set.len() > 1 && set.iter().all(|n| *n == "bow"), "{set:?}");
        let none = Way::Exit {
            from: word(&exit.to),
            to: word(&exit.to),
        };
        assert!(set_way(&dir, &none, "bow").is_err());
    }
}
