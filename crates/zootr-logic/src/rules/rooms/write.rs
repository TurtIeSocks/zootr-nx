//! `zootr logic room-set` and `room-add`: entries of yours written into a
//! room's leaf, each into the standard file its table belongs in, line by
//! line, so comments and order stay. Nothing is written unless every rule
//! and room file still loads. Spots are checked against the floor only by
//! derive, so a write loads no geometry.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use super::{Key, MAIN, Room, RoomFile, Via, draw, room_part};
use crate::dungeon::Dungeon;
use crate::rules::data::Origin;
use crate::rules::set::{block, quote};
use crate::rules::{Book, data};

/// A spot entry `room-add` writes. Spots are `x,y,z`.
pub enum Add {
    Link {
        from: String,
        to: String,
        via: String,
        needs: String,
        why: String,
    },
    Flag {
        hash: u32,
        name: Option<String>,
        at: String,
        needs: String,
        why: String,
    },
    Floor {
        at: String,
        why: String,
    },
}

/// A dungeon's rooms under `dir`, by number, with their names.
pub fn rooms(dir: &Path, dungeon: Dungeon) -> Result<Vec<(u32, String)>> {
    let book = Book::load_from(dir)?;
    Ok((book.rooms.iter())
        .filter(|r| r.node == dungeon.name().get())
        .map(|r| (r.file.room, r.file.name.clone()))
        .collect())
}

/// Sets a check's confirmed rule in `room`: its need and why, with
/// `evidence` added to what the entry had. Without any evidence the
/// entry is a guess. Returns the file written.
pub fn set_check(
    dir: &Path,
    dungeon: Dungeon,
    room: u32,
    hash: u64,
    needs: &str,
    why: &str,
    evidence: Option<&str>,
) -> Result<PathBuf> {
    write(dir, dungeon, room, "checks", |base, confirmed, text| {
        ensure!(
            base.file.check.iter().any(|c| c.hash == hash),
            "room {room} has no check {hash}"
        );
        let old = confirmed.and_then(|f| f.check.iter().find(|c| c.hash == hash));
        let mut lines = vec![format!("hash = {hash}")];
        // A check's name is written once: kept where it is.
        if let Some(c) = old.filter(|c| !c.name.is_empty()) {
            lines.push(format!("name = {}", quote(&c.name)));
        }
        lines.extend([
            format!("needs = {}", quote(needs)),
            format!("why = {}", quote(why)),
        ]);
        if let Some(ok) = old.and_then(|c| c.quest_gate_ok.as_deref()) {
            lines.push(format!("quest-gate-ok = {}", quote(ok)));
        }
        if let Some(part) = old.and_then(|c| c.part) {
            lines.push(format!("part = {}", quote(&part.to_string())));
        }
        if let Some(at) = old.and_then(|c| c.part_at) {
            lines.push(format!("part-at = {}", quote(&at.to_string())));
        }
        let kept = old.map(|c| c.evidence.as_slice()).unwrap_or_default();
        lines.extend(evidence_lines(kept, evidence));
        Ok(put(text, "[[check]]", &lines))
    })
}

/// Adds a spot entry to `room` of a place not moved: derive reads it, and a
/// moved place isn't derived again. A flag replaces your flag with its
/// hash, keeping that one's evidence; its name defaults to the derived
/// one's. Returns the file written.
pub fn add(
    dir: &Path,
    dungeon: Dungeon,
    room: u32,
    entry: &Add,
    evidence: Option<&str>,
) -> Result<PathBuf> {
    let kind = match entry {
        Add::Link { .. } => "links",
        Add::Flag { .. } => "flags",
        Add::Floor { .. } => "spots",
    };
    write(dir, dungeon, room, kind, |base, confirmed, text| {
        ensure!(
            !base.drawn,
            "{}: a moved place: draw it there, or edit its drawn files",
            base.leaf
        );
        let (table, mut lines, kept) = match entry {
            Add::Link {
                from,
                to,
                via,
                needs,
                why,
            } => (
                "[[link]]",
                vec![
                    format!("from = {}", quote(from)),
                    format!("to = {}", quote(to)),
                    format!("via = {}", quote(via)),
                    format!("needs = {}", quote(needs)),
                    format!("why = {}", quote(why)),
                ],
                &[][..],
            ),
            Add::Flag {
                hash,
                name,
                at,
                needs,
                why,
            } => {
                let old = confirmed.and_then(|f| f.flag.iter().find(|f| f.hash == *hash));
                let name = (name.clone())
                    .or_else(|| old.map(|f| f.name.clone()))
                    .or_else(|| {
                        (base.file.flag.iter())
                            .find(|f| f.hash == *hash)
                            .map(|f| f.name.clone())
                    })
                    .with_context(|| format!("flag #{hash:08x} has no name here: give --name"))?;
                (
                    "[[flag]]",
                    vec![
                        format!("hash = 0x{hash:08x}"),
                        format!("name = {}", quote(&name)),
                        format!("at = {}", quote(at)),
                        format!("needs = {}", quote(needs)),
                        format!("why = {}", quote(why)),
                    ],
                    old.map(|f| f.evidence.as_slice()).unwrap_or_default(),
                )
            }
            Add::Floor { at, why } => (
                "[[floor]]",
                vec![
                    format!("at = {}", quote(at)),
                    format!("why = {}", quote(why)),
                ],
                &[][..],
            ),
        };
        lines.extend(evidence_lines(kept, evidence));
        Ok(match entry {
            Add::Flag { .. } => put(text, table, &lines),
            _ => append(text, table, &lines),
        })
    })
}

/// Reads `room`'s leaf under `dir`, has `edit` make the text of its
/// `kind` file of yours from the room as loaded and that file as it is,
/// then writes it if every file still loads with it.
fn write(
    dir: &Path,
    dungeon: Dungeon,
    room: u32,
    kind: &str,
    edit: impl FnOnce(&Room, Option<&RoomFile>, &str) -> Result<String>,
) -> Result<PathBuf> {
    let missing = || format!("{} has no room {room}", dungeon.label());
    let found = |r: &Room| r.node == dungeon.name().get() && r.file.room == room;
    write_at(dir, found, missing, kind, |base, _, text| {
        let path = format!("{}/{kind}.toml", base.leaf);
        let confirmed = (!text.is_empty())
            .then(|| RoomFile::piece(&path, text, room, kind).map(|(_, f)| f))
            .transpose()
            .with_context(|| path.clone())?;
        edit(base, confirmed.as_ref(), fresh(text))
    })
    .map(|(path, _)| path)
}

/// Reads the leaf of the room `found` picks under `dir`, has `edit` make
/// the text of its `kind` file of yours (empty when it has none) from the
/// room as loaded (and every room, for one it names), then writes it if
/// every file still loads with it. Returns the file written and its new
/// text.
fn write_at(
    dir: &Path,
    found: impl Fn(&Room) -> bool,
    missing: impl FnOnce() -> String,
    kind: &str,
    edit: impl FnOnce(&Room, &[Room], &str) -> Result<String>,
) -> Result<(PathBuf, String)> {
    let (mut files, book) = draw::load(dir)?;
    let base = book.rooms.iter().find(|r| found(r)).with_context(missing)?;
    let path = format!("{}/{kind}.toml", base.leaf);
    let at = files.iter().position(|(p, _)| *p == path);
    let text = at.map(|i| files[i].1.clone()).unwrap_or_default();
    let new = edit(base, &book.rooms, &text)?;
    match at {
        Some(i) => files[i].1 = new.clone(),
        None => files.push((path.clone(), new.clone())),
    }
    Book::from_tree(&data::pairs(&files))
        .context("the edited room files don't load, nothing written")?;
    let out = dir.join(&path);
    fs::create_dir_all(out.parent().context("a room file's folder")?)?;
    fs::write(&out, &new)?;
    Ok((out, new))
}

/// Writes an entry of yours over the derived check `hash` at the room
/// leaf `leaf`, its needs and why the derived entry's, with no evidence
/// (a guess): dev mode's Override. An entry of the check's already there,
/// one that only names it, takes the rule. Returns the file and the line
/// the entry starts on.
pub fn override_check(dir: &Path, leaf: &str, hash: u64) -> Result<(PathBuf, u32)> {
    let key = format!("hash = {hash}");
    let missing = || format!("{leaf} is no room's leaf");
    let (path, text) = write_at(
        dir,
        |r| r.leaf == leaf,
        missing,
        "checks",
        |room, _, text| {
            let derived = (room.file.check(hash, None))
                .with_context(|| format!("{leaf} derives no check {hash}"))?;
            not_moved(room, &derived.origin)?;
            ensure!(
                !derived.confirmed,
                "check {hash} has an entry of yours at {}",
                derived.origin
            );
            let lines = [
                format!("needs = {}", quote(&derived.needs)),
                format!("why = {}", quote(&derived.why)),
            ];
            Ok(match block(text, "[[check]]", &key) {
                Some(range) => {
                    let mut all: Vec<String> = text.lines().map(String::from).collect();
                    all.splice(range.end..range.end, lines);
                    all.join("\n") + "\n"
                }
                None => append(
                    fresh(text),
                    "[[check]]",
                    &[[key.clone()].as_slice(), &lines].concat(),
                ),
            })
        },
    )?;
    Ok((path.clone(), line_of(&text, "[[check]]", &key, &path)?))
}

/// Writes an entry of yours over the derived link `from` the room at
/// `leaf` to room `to` and its part `to_part` by `via`, its needs and why
/// the derived link's, with no evidence (a guess): dev mode's Override.
/// Returns the file and the line the entry starts on.
pub fn override_link(
    dir: &Path,
    leaf: &str,
    from: Key,
    to: u32,
    to_part: Key,
    via: Via,
) -> Result<(PathBuf, u32)> {
    link_over(dir, leaf, from, to, to_part, via, None)
}

/// [`override_link`], its need `needs` where given in place of the
/// derived link's.
pub(super) fn link_over(
    dir: &Path,
    leaf: &str,
    from: Key,
    to: u32,
    to_part: Key,
    via: Via,
    needs: Option<&str>,
) -> Result<(PathBuf, u32)> {
    let to_text = match to_part {
        MAIN => to.to_string(),
        _ => quote(&room_part(to, to_part)),
    };
    let key = match from {
        MAIN => format!("to = {to_text}"),
        f => format!("from = {}", quote(&f.to_string())),
    };
    let missing = || format!("{leaf} is no room's leaf");
    let (path, text) = write_at(
        dir,
        |r| r.leaf == leaf,
        missing,
        "links",
        |room, rooms, text| {
            let derived = (room.file.link((from, to, to_part, via))).with_context(|| {
                let to = room_part(to, to_part);
                format!("{leaf} has no link to {to} by {}", via.word())
            })?;
            not_moved(room, &derived.origin)?;
            ensure!(
                super::tree::is_baseline(&derived.origin.path),
                "that link has an entry of yours at {}",
                derived.origin
            );
            let pin = |n, part| -> Result<String> {
                Ok(quote(&super::pins::spot(rooms, room, n, part)?.to_string()))
            };
            let mut lines = vec![];
            if from != MAIN {
                lines.push(format!("from = {}", quote(&from.to_string())));
                lines.push(format!("from-at = {}", pin(room.file.room, from)?));
            }
            lines.push(format!("to = {to_text}"));
            if to_part != MAIN {
                lines.push(format!("to-at = {}", pin(to, to_part)?));
            }
            lines.extend([
                format!("needs = {}", quote(needs.unwrap_or(&derived.needs))),
                format!("via = {}", quote(via.word())),
                format!("why = {}", quote(&derived.why)),
            ]);
            Ok(append(fresh(text), "[[link]]", &lines))
        },
    )?;
    let line = (text.lines().enumerate())
        .filter(|(_, l)| *l == "[[link]]")
        .map(|(i, _)| i)
        .last()
        .filter(|&i| text.lines().nth(i + 1) == Some(key.as_str()))
        .with_context(|| format!("{}: the new link isn't at its end", path.display()))?;
    Ok((path, u32::try_from(line + 1)?))
}

/// Refuses an entry of yours over a moved place's: the one at `drawn` is
/// yours to edit (hand-owned places spec).
fn not_moved(room: &Room, drawn: &Origin) -> Result<()> {
    ensure!(!room.drawn, "{}: a moved place: edit {drawn}", room.leaf);
    Ok(())
}

/// A file of yours' text, or a new one's first line.
pub(super) fn fresh(text: &str) -> &str {
    match text {
        "" => "# Settled by playtest.\n",
        t => t,
    }
}

/// The 1-based line of the `table` entry keyed by `key` in `text`.
fn line_of(text: &str, table: &str, key: &str, path: &Path) -> Result<u32> {
    let range =
        block(text, table, key).with_context(|| format!("{}: no {table} {key}", path.display()))?;
    Ok(u32::try_from(range.start + 1)?)
}

/// `kept` and then `new` as an `evidence` array, or nothing at all (a
/// guess). A blank `new` adds nothing.
fn evidence_lines(kept: &[String], new: Option<&str>) -> Vec<String> {
    let new = new.map(str::trim).filter(|e| !e.is_empty());
    let all: Vec<&str> = (kept.iter().map(String::as_str)).chain(new).collect();
    if all.is_empty() {
        return vec![];
    }
    let mut out = vec!["evidence = [".to_owned()];
    out.extend(all.iter().map(|e| format!("    {},", quote(e))));
    out.push("]".to_owned());
    out
}

/// `text` with the `table` entry keyed by `lines[0]` replaced by `lines`,
/// or added at the end when it has none.
fn put(text: &str, table: &str, lines: &[String]) -> String {
    match block(text, table, &lines[0]) {
        Some(range) => {
            let mut all: Vec<String> = text.lines().map(String::from).collect();
            let block = std::iter::once(table.to_owned()).chain(lines.iter().cloned());
            all.splice(range, block);
            all.join("\n") + "\n"
        }
        None => append(text, table, lines),
    }
}

/// `text` with a new `table` entry at the end.
pub(super) fn append(text: &str, table: &str, lines: &[String]) -> String {
    format!("{}\n\n{table}\n{}\n", text.trim_end(), lines.join("\n"))
}

/// The logic folder copied to a scratch one.
#[cfg(any(test, feature = "fixture"))]
pub fn scratch(tag: &str) -> scratch::Scratch {
    copied(tag, |_| true)
}

/// The logic folder copied to a scratch one with the Deku Tree and `more`
/// for its only places: a book of them all takes a second to load. Hyrule
/// Field comes too, for the bean the player's own words name.
#[cfg(any(test, feature = "fixture"))]
pub fn deku_scratch(tag: &str, more: &[oot_api::Area]) -> scratch::Scratch {
    use oot_api::Area;
    let places = [Area::DekuTree, Area::HyruleField];
    let kept = (places.iter().chain(more)).map(|a| format!("{}{a}/", super::tree::AREAS));
    let kept: Vec<String> = kept.collect();
    copied(tag, |name| {
        !name.starts_with(super::tree::AREAS) || kept.iter().any(|k| name.starts_with(k))
    })
}

/// Each file of the logic folder `keep` wants, by its path in it, copied
/// to a scratch one.
#[cfg(any(test, feature = "fixture"))]
fn copied(tag: &str, keep: impl Fn(&str) -> bool) -> scratch::Scratch {
    let dir = scratch::dir(&format!("zootr-room-write-{tag}"));
    for (name, text) in data::read(Path::new(data::LOGIC_DIR)).unwrap() {
        if !keep(&name) {
            continue;
        }
        let p = dir.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    dir
}

/// [`deku_scratch`], with the Deku Tree turned back into a derived place
/// (`undraw`). A test of how derive's files load or are overridden takes
/// its subject from it, since every place in the data moves to drawn.
#[cfg(test)]
pub fn derived_scratch(tag: &str) -> scratch::Scratch {
    let dir = deku_scratch(tag, &[]);
    undraw(&dir, oot_api::Area::DekuTree);
    dir
}

/// Turns `place`, drawn in the data folder `dir`, back into a derived
/// place: its `.drawn.toml` files end `.derived.toml` again, a check that
/// took its kind's need gets one and a why (derive writes both for every
/// check), and its `place.toml` loses `drawn = true`.
#[cfg(any(test, feature = "fixture"))]
pub fn undraw(dir: &Path, place: oot_api::Area) {
    use super::tree::{AREAS, DERIVED, DRAWN, PLACE, is_derived_keys};
    let folder = format!("{AREAS}{place}/");
    for (name, text) in data::read(dir).unwrap() {
        if let Some(stem) = (name.strip_prefix(&folder)).and_then(|n| n.strip_suffix(DRAWN)) {
            fs::remove_file(dir.join(&name)).unwrap();
            let to = dir.join(format!("{folder}{stem}{DERIVED}"));
            fs::write(to, own_needs(&text)).unwrap();
        } else if name.starts_with(&folder) && is_derived_keys(&name) {
            // It names the drawn rooms' parts, which a derive may not make.
            fs::remove_file(dir.join(&name)).unwrap();
        }
    }
    let path = dir.join(format!("{folder}{PLACE}"));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("drawn = true\n"), "{place} is drawn");
    fs::write(&path, text.replace("drawn = true\n", "")).unwrap();
}

/// `text` with `needs = "always"` and a why under each `[[check]]` that
/// has no need.
#[cfg(any(test, feature = "fixture"))]
fn own_needs(text: &str) -> String {
    let mut out: Vec<&str> = vec![];
    let mut tables = text.split_inclusive('\n').peekable();
    while let Some(line) = tables.next() {
        out.push(line);
        if line.trim_end() != "[[check]]" {
            continue;
        }
        let at = out.len();
        let mut needs = false;
        while let Some(next) = tables.next_if(|l| !l.starts_with("[[")) {
            needs |= next.starts_with("needs = ");
            out.push(next);
        }
        if !needs {
            out.insert(at, "needs = \"always\"\nwhy = \"its kind's\"\n");
        }
    }
    out.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# Settled by playtest.\nroom = 1\nname = \"Fake Hall\"\n\n# A note.\n[[check]]\nhash = 18000000000000000001\nname = \"Gate chest\"\nneeds = \"always\"\nwhy = \"open\"\nevidence = [\n    \"playtest, the maintainer: one\",\n]\n\n[[flag]]\nhash = 0x0000000a\nname = \"Fake flag\"\nneeds = \"always\"\nwhy = \"set\"\n";

    fn lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn put_replaces_a_whole_entry_evidence_and_all() {
        let new = lines(&[
            "hash = 18000000000000000001",
            "name = \"Gate chest\"",
            "needs = \"bombs\"",
            "why = \"blast it\"",
        ]);
        let got = put(FILE, "[[check]]", &new);
        assert!(got.contains("# A note.\n[[check]]\nhash = 18000000000000000001\nname = \"Gate chest\"\nneeds = \"bombs\"\nwhy = \"blast it\"\n\n[[flag]]"));
        assert!(!got.contains("evidence"));
        let _: RoomFile = toml::from_str(&got).unwrap();
    }

    #[test]
    fn put_adds_an_entry_it_doesnt_find() {
        let new = lines(&["hash = 0x0000000b", "name = \"Other\""]);
        let got = put(FILE, "[[flag]]", &new);
        assert!(got.starts_with(FILE.trim_end()));
        assert!(got.ends_with("\n\n[[flag]]\nhash = 0x0000000b\nname = \"Other\"\n"));
    }

    #[test]
    fn evidence_keeps_the_old_and_adds_the_new() {
        let kept = vec!["one".to_owned()];
        assert_eq!(
            evidence_lines(&kept, Some(" two ")),
            lines(&["evidence = [", "    \"one\",", "    \"two\",", "]"])
        );
        assert!(evidence_lines(&[], Some("  ")).is_empty());
        assert!(evidence_lines(&[], None).is_empty());
    }

    const DEKU: Dungeon = Dungeon::DekuTree;

    #[test]
    fn a_check_is_set_in_a_new_checks_file_and_a_bad_need_writes_nothing() {
        needs_names!();
        let dir = deku_scratch("check", &[]);
        let book = Book::load_from(&dir).unwrap();
        let room = (book.rooms.iter())
            .filter(|r| r.node == DEKU.name().get())
            .find(|r| !r.file.check.is_empty())
            .unwrap();
        // Every Deku room may have checks of yours already: start this one bare.
        let _ = fs::remove_file(dir.join(confirmed_path(room)));
        let book = Book::load_from(&dir).unwrap();
        let room = (book.rooms.iter())
            .find(|r| r.node == DEKU.name().get() && r.file.room == room.file.room)
            .unwrap();
        let (number, hash) = (room.file.room, room.file.check[0].hash);
        let path = dir.join(confirmed_path(room));
        assert!(set_check(&dir, DEKU, number, hash, "child and (", "x", None).is_err());
        assert!(!path.exists());
        let wrote = set_check(&dir, DEKU, number, hash, "always", "open", None).unwrap();
        assert_eq!(wrote, path);
        let book = Book::load_from(&dir).unwrap();
        let check = (book.rooms.iter())
            .find(|r| r.node == DEKU.name().get() && r.file.room == number)
            .and_then(|r| r.file.check.iter().find(|c| c.hash == hash))
            .unwrap();
        assert_eq!((check.needs.as_str(), check.guess), ("always", true));
        set_check(
            &dir,
            DEKU,
            number,
            hash,
            "always",
            "open",
            Some("playtest, the maintainer: seen"),
        )
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("[[check]]").count(), 1, "{text}");
        assert!(text.contains("the maintainer: seen"));
    }

    #[test]
    fn an_override_copies_the_derived_check_and_says_its_line() {
        needs_names!();
        let dir = derived_scratch("override-check");
        let book = Book::load_from(&dir).unwrap();
        let (leaf, derived) = (book.rooms.iter().filter(|r| r.live && !r.drawn))
            .find_map(|r| {
                let c = r.file.check.iter().find(|c| !c.confirmed)?;
                Some((r.leaf.clone(), (c.hash, c.needs.clone(), c.why.clone())))
            })
            .unwrap();
        let (hash, needs, why) = derived;
        let (path, line) = override_check(&dir, &leaf, hash).unwrap();
        assert!(path.ends_with(format!("{leaf}/checks.toml")));
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let at = usize::try_from(line).unwrap() - 1;
        assert_eq!(lines[at], "[[check]]", "{text}");
        assert_eq!(lines[at + 1], format!("hash = {hash}"));
        assert!(text.contains(&format!("needs = {}", quote(&needs))));
        assert!(text.contains(&format!("why = {}", quote(&why))));
        let book = Book::load_from(&dir).unwrap();
        let mine = (book.rooms.iter().find(|r| r.leaf == leaf))
            .and_then(|r| r.file.check.iter().find(|c| c.hash == hash))
            .unwrap();
        assert!(mine.confirmed && mine.guess && mine.replaced.is_some());
        // Now it has one of yours: a second refuses and writes nothing.
        assert!(override_check(&dir, &leaf, hash).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn an_override_copies_the_derived_link() {
        needs_names!();
        let dir = derived_scratch("override-link");
        let book = Book::load_from(&dir).unwrap();
        let (leaf, link) = (book.rooms.iter().filter(|r| r.live))
            .find_map(|r| {
                let l = (r.file.link.iter())
                    .find(|l| l.origin.path.ends_with(super::super::tree::DERIVED))?;
                Some((r.leaf.clone(), l.clone()))
            })
            .unwrap();
        let (path, line) =
            override_link(&dir, &leaf, link.from, link.to, link.to_part, link.via).unwrap();
        assert!(path.ends_with(format!("{leaf}/links.toml")));
        let text = fs::read_to_string(&path).unwrap();
        let at = usize::try_from(line).unwrap() - 1;
        assert_eq!(text.lines().nth(at), Some("[[link]]"), "{text}");
        let book = Book::load_from(&dir).unwrap();
        let mine = (book.rooms.iter().find(|r| r.leaf == leaf))
            .and_then(|r| {
                (r.file.link.iter()).find(|l| {
                    (l.from, l.to, l.to_part, l.via) == (link.from, link.to, link.to_part, link.via)
                })
            })
            .unwrap();
        assert_eq!(mine.origin.path, format!("{leaf}/links.toml"));
        assert_eq!(
            (mine.needs.as_str(), mine.guess),
            (link.needs.as_str(), true)
        );
        assert!(override_link(&dir, &leaf, link.from, link.to, link.to_part, link.via).is_err());
    }

    fn confirmed_path(room: &super::super::Room) -> String {
        format!("{}/checks.toml", room.leaf)
    }

    /// Logic reads a moved place's drawn entries, never a spot of yours: one
    /// added there would change nothing.
    #[test]
    fn a_spot_is_refused_in_a_moved_place() {
        needs_names!();
        let dir = deku_scratch("add-moved", &[]);
        let before = data::read(&dir).unwrap();
        let floor = Add::Floor {
            at: "1,2,3".into(),
            why: "a ledge".into(),
        };
        let err = add(&dir, DEKU, 0, &floor, None).unwrap_err().to_string();
        assert!(err.contains("a moved place"), "{err}");
        assert!(data::read(&dir).unwrap() == before, "nothing written");
    }

    #[test]
    fn a_checks_part_outlives_a_new_rule() {
        needs_names!();
        let dir = derived_scratch("check-part");
        let book = Book::load_from(&dir).unwrap();
        let (leaf, room, hash, part) = (book.rooms.iter())
            .filter(|r| r.node == DEKU.name().get())
            .find_map(|r| {
                let c = r.file.check.iter().find(|c| !c.confirmed)?;
                Some((&r.leaf, r.file.room, c.hash, r.file.part.first()?.key))
            })
            .expect("a derived check in a room of two parts");
        let edit = super::super::edit::CheckEdit {
            part: Some(part),
            ..Default::default()
        };
        super::super::edit::set_checks(&dir, &[(leaf.clone(), hash)], &edit).unwrap();
        let mine = || {
            let book = Book::load_from(&dir).unwrap();
            let room = book.rooms.iter().find(|r| &r.leaf == leaf).unwrap();
            let c = room.file.check.iter().find(|c| c.hash == hash).unwrap();
            (c.part, c.part_at, c.needs.clone())
        };
        let (_, at, _) = mine();
        assert!(at.is_some());
        set_check(&dir, DEKU, room, hash, "bow", "a shot", None).unwrap();
        assert_eq!(mine(), (Some(part), at, "bow".to_owned()));
    }

    #[test]
    fn a_floor_claim_is_added_and_a_bad_via_refused() {
        needs_names!();
        let dir = derived_scratch("add");
        let floor = Add::Floor {
            at: "1,2,3".into(),
            why: "a ledge".into(),
        };
        let path = add(&dir, DEKU, 0, &floor, None).unwrap();
        assert!(path.ends_with("spots.toml"), "{}", path.display());
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.ends_with("[[floor]]\nat = \"1,2,3\"\nwhy = \"a ledge\"\n"),
            "{text}"
        );
        let link = Add::Link {
            from: "1,2,3".into(),
            to: "4,5,6".into(),
            via: "teleport".into(),
            needs: "always".into(),
            why: "x".into(),
        };
        assert!(add(&dir, DEKU, 0, &link, None).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        assert!(add(&dir, DEKU, 99, &floor, None).is_err());
    }
}
