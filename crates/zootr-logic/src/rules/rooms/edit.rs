//! The map's Rooms layer's edits (map rooms layer spec): a link's need,
//! a part's name, and one change to many checks, each written as entries
//! of yours line by line, so comments and order stay. Nothing is written unless every rule
//! and room file still loads with all of it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use super::write::{append, fresh, link_over};
use super::{Key, MAIN, Room, Via, draw, part_of, pins, tree};
use crate::rules::Book;
use crate::rules::set::{
    block, by_path_last_first, file_or_new, quote, set_at, set_in, write_checked,
};

/// A link of the room at `leaf`, as the room's files key it.
pub struct LinkAt<'a> {
    pub leaf: &'a str,
    pub from: Key,
    pub to: u32,
    pub to_part: Key,
    pub via: Via,
}

/// One change to many checks: each field given is set, the rest kept.
#[derive(Clone, Debug, Default)]
pub struct CheckEdit {
    pub needs: Option<String>,
    pub why: Option<String>,
    /// The part of its room to move it to.
    pub part: Option<Key>,
}

/// The room at `leaf` in `book`.
pub(super) fn room_at<'b>(book: &'b Book, leaf: &str) -> Result<&'b Room> {
    (book.rooms.iter())
        .find(|r| r.leaf == leaf)
        .with_context(|| format!("{leaf} is no room's leaf"))
}

/// Sets link `at`'s need: in its entry of yours where it has one, else in
/// a new entry over the derived link, its why the derived one's, with no
/// evidence (a guess). Returns the file written.
pub fn set_link(dir: &Path, at: &LinkAt, needs: &str) -> Result<PathBuf> {
    let (mut files, book) = draw::load(dir)?;
    let room = room_at(&book, at.leaf)?;
    let needs = &draw::kept(&book, room, needs)?;
    let link = draw::link(room, at)?;
    if tree::is_baseline(&link.origin.path) {
        let (path, _) = link_over(
            dir,
            at.leaf,
            at.from,
            at.to,
            at.to_part,
            at.via,
            Some(needs),
        )?;
        return Ok(path);
    }
    let i = set_at(
        &mut files,
        &link.origin,
        "[[link]]",
        vec![("needs", quote(needs))],
    )?;
    Ok(write_checked(dir, &files, &[i])?.remove(0))
}

/// Writes `edit` into each of `checks` (its room's leaf, its hash): into
/// its entry of yours where it has one, else into a new entry over the
/// derived check, which keeps the derived need and why `edit` doesn't set
/// (with no evidence, a guess). A check moved off its room's main part
/// names its new part's spot. In a moved place the drawn entry itself
/// takes the change ([`draw::set_checks`]). A check in two parts of its
/// room is refused: it has a rule in each. All or nothing. Returns the
/// files written.
pub fn set_checks(dir: &Path, checks: &[(String, u64)], edit: &CheckEdit) -> Result<Vec<PathBuf>> {
    ensure!(
        edit.needs.is_some() || edit.why.is_some() || edit.part.is_some(),
        "nothing to set"
    );
    let (mut files, book) = draw::load(dir)?;
    let moved: BTreeSet<bool> = (checks.iter())
        .map(|(leaf, _)| Ok(room_at(&book, leaf)?.drawn))
        .collect::<Result<_>>()?;
    ensure!(
        moved.len() < 2,
        "only some of these checks are in a moved place: write them apart"
    );
    for (leaf, hash) in checks {
        let copies = (room_at(&book, leaf)?.file.check.iter()).filter(|c| c.hash == *hash);
        let parts: Vec<String> = copies.map(|c| part_of(c.part).to_string()).collect();
        ensure!(
            parts.len() < 2,
            "{leaf}: check {hash} stands in parts {}, each with its own rule: set it from its card",
            parts.join(" and ")
        );
    }
    if moved.contains(&true) {
        return draw::set_checks(dir, files, &book, checks, edit);
    }
    let mut yours = vec![];
    let mut fresh_ones = vec![];
    for (leaf, hash) in checks {
        let room = room_at(&book, leaf)?;
        let check = (room.file.check(*hash, None))
            .with_context(|| format!("{leaf} has no check {hash}"))?;
        let mut fields = vec![];
        let needs = (edit.needs.as_deref())
            .map(|n| draw::kept(&book, room, n))
            .transpose()?;
        let kept = |set: &Option<String>, derived: &str| match (set, check.confirmed) {
            (Some(s), _) => Some(quote(s)),
            (None, false) => Some(quote(derived)),
            (None, true) => None,
        };
        fields.extend(kept(&needs, &check.needs).map(|n| ("needs", n)));
        fields.extend(kept(&edit.why, &check.why).map(|w| ("why", w)));
        if let Some(part) = edit.part {
            fields.push(("part", quote(&part.to_string())));
            if part != MAIN {
                let spot = pins::spot(&book.rooms, room, room.file.room, part)?;
                fields.push(("part-at", quote(&spot.to_string())));
            }
        }
        match check.confirmed {
            true => yours.push((check.origin.clone(), fields)),
            false => fresh_ones.push((format!("{leaf}/checks.toml"), *hash, fields)),
        }
    }
    // An entry gains lines at its end.
    yours.sort_by(|(a, _), (b, _)| by_path_last_first(a, b));
    let mut changed = BTreeSet::new();
    for (origin, fields) in yours {
        changed.insert(set_at(&mut files, &origin, "[[check]]", fields)?);
    }
    for (path, hash, fields) in fresh_ones {
        let i = file_or_new(&mut files, path, "");
        let key = format!("hash = {hash}");
        let text = &files[i].1;
        files[i].1 = match block(text, "[[check]]", &key) {
            Some(range) => set_in(text, range, fields),
            None => {
                let lines: Vec<String> = std::iter::once(key)
                    .chain(fields.iter().map(|(k, v)| format!("{k} = {v}")))
                    .collect();
                append(fresh(text), "[[check]]", &lines)
            }
        };
        changed.insert(i);
    }
    write_checked(dir, &files, &changed.into_iter().collect::<Vec<_>>())
}

/// Names part `part` of the room at `leaf` in words: in its
/// `[[part-name]]` of yours where it has one, else in a new one in the
/// leaf's spots, pinned to the part's spot past the main part, or in a
/// moved place in its drawn spots. Returns the file written.
pub fn set_part_name(dir: &Path, leaf: &str, part: Key, name: &str) -> Result<PathBuf> {
    let name = name.trim();
    ensure!(!name.is_empty(), "a part's name says something");
    let (mut files, book) = draw::load(dir)?;
    let room = room_at(&book, leaf)?;
    let at = match part {
        MAIN => None,
        _ => Some(
            (room.file.part.iter())
                .find(|p| p.key == part)
                .with_context(|| format!("{leaf} has no part {part}"))?
                .at,
        ),
    };
    let had = (room.file.part_name.iter()).find(|n| room.file.part_named(n) == Some(part));
    let i = match had {
        Some(n) => set_at(
            &mut files,
            &n.origin,
            "[[part-name]]",
            vec![("name", quote(name))],
        )?,
        None if room.drawn => {
            return Ok(draw::name_part(dir, files, leaf, part, name)?.remove(0));
        }
        None => {
            let path = format!("{leaf}/spots.toml");
            let i = file_or_new(&mut files, path, "");
            let lines: Vec<String> =
                std::iter::once(format!("part = {}", quote(&part.to_string())))
                    .chain(at.map(|a| format!("at = {}", quote(&a.to_string()))))
                    .chain([format!("name = {}", quote(name))])
                    .collect();
            files[i].1 = append(fresh(&files[i].1), "[[part-name]]", &lines);
            i
        }
    };
    Ok(write_checked(dir, &files, &[i])?.remove(0))
}

#[cfg(test)]
mod tests {
    use super::super::write::{deku_scratch, derived_scratch};
    use super::*;
    use crate::rules::data;
    use crate::rules::switches::Switches;
    use crate::rules::tricks;

    /// A live room's leaf and a derived check of it on its main part, and
    /// one on another part, with that part's key.
    fn two_checks(book: &Book) -> (String, u64, u64, Key) {
        (book.rooms.iter())
            .filter(|r| r.live && !r.drawn)
            .find_map(|r| {
                let derived = |c: &&super::super::Check| !c.confirmed;
                let main = (r.file.check.iter())
                    .filter(derived)
                    .find(|c| c.part.unwrap_or(MAIN) == MAIN)?;
                let other = (r.file.check.iter())
                    .filter(derived)
                    .find(|c| c.part.is_some_and(|p| p != MAIN))?;
                Some((r.leaf.clone(), main.hash, other.hash, other.part?))
            })
            .expect("a live room with checks on two parts")
    }

    /// A place written out shows on the check's card, which gives its file's
    /// text, and is saved as written. Without it the rule doesn't load.
    #[test]
    fn a_written_scope_shows_and_is_saved_as_written() {
        needs_names!();
        let dir = deku_scratch("written-scope", &[]);
        let book = Book::load_from(&dir).unwrap();
        let scoped = |needs: &str| tricks::unscoped(needs) != needs;
        let (leaf, hash, needs) = (book.rooms.iter())
            .flat_map(|r| r.file.check.iter().map(move |c| (r, c)))
            .find(|(_, c)| scoped(&c.needs))
            .map(|(r, c)| (r.leaf.clone(), c.hash, c.needs.clone()))
            .expect("a check of Hyrule Field's asks for Lake Hylia's water");
        let shown = Switches::of(&book, None).show(&needs);
        assert_eq!(shown, needs);
        let set = |needs: String| {
            let needs = Some(needs);
            let edit = CheckEdit {
                needs,
                ..Default::default()
            };
            set_checks(&dir, &[(leaf.clone(), hash)], &edit)
        };
        let typed = format!("bow and ({shown})");
        set(typed.clone()).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let check = room_at(&book, &leaf).unwrap().file.check(hash, None);
        assert_eq!(check.unwrap().needs, typed);
        assert!(set(tricks::unscoped(&shown)).is_err());
    }

    #[test]
    fn set_checks_writes_every_check_in_one_go_and_moves_one_to_a_part() {
        needs_names!();
        let dir = derived_scratch("set-checks");
        let book = Book::load_from(&dir).unwrap();
        let (leaf, main, other, part) = two_checks(&book);
        let edit = CheckEdit {
            needs: Some("hookshot".into()),
            why: Some("from the ledge".into()),
            part: Some(part),
        };
        let checks = [(leaf.clone(), main), (leaf.clone(), other)];
        set_checks(&dir, &checks, &edit).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &leaf).unwrap();
        for hash in [main, other] {
            let c = room.file.check.iter().find(|c| c.hash == hash).unwrap();
            assert!(c.confirmed && c.guess, "{hash}: a guess of yours");
            assert_eq!(
                (c.needs.as_str(), c.why.as_str()),
                ("hookshot", "from the ledge")
            );
            assert_eq!(c.part, Some(part));
        }
        // Again, now into the entries of yours just written.
        let edit = CheckEdit {
            needs: Some("bow".into()),
            ..Default::default()
        };
        set_checks(&dir, &checks, &edit).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &leaf).unwrap();
        for hash in [main, other] {
            let c = room.file.check.iter().find(|c| c.hash == hash).unwrap();
            assert_eq!(
                (c.needs.as_str(), c.why.as_str()),
                ("bow", "from the ledge")
            );
        }
    }

    /// The rule box offers a switch by its short name: a file keeps its hash,
    /// in a place not moved too.
    #[test]
    fn a_switch_typed_by_name_is_kept_by_its_hash() {
        needs_names!();
        let dir = derived_scratch("set-switch");
        let book = Book::load_from(&dir).unwrap();
        let (leaf, check, ..) = two_checks(&book);
        let room = room_at(&book, &leaf).unwrap();
        let place = book.places.iter().find(|p| p.holds(&room.node));
        let switches = Switches::of(&book, place);
        let (flag, name) = switches.names().next().unwrap();
        let (typed, stored) = (format!("switch:{name}"), format!("flag:#{flag:08x}"));
        let edit = CheckEdit {
            needs: Some(typed.clone()),
            ..Default::default()
        };
        set_checks(&dir, &[(leaf.clone(), check)], &edit).unwrap();
        let link = room.file.link.first().unwrap();
        let at = LinkAt {
            leaf: &leaf,
            from: link.from,
            to: link.to,
            to_part: link.to_part,
            via: link.via,
        };
        set_link(&dir, &at, &typed).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let file = &room_at(&book, &leaf).unwrap().file;
        let kept = file.check.iter().find(|c| c.hash == check).unwrap();
        assert_eq!(kept.needs, stored);
        assert!(file.link.iter().any(|l| l.needs == stored));
    }

    /// A check in two parts of a room has a rule in each, and a selection
    /// says only which check: neither rule is written over by guess.
    #[test]
    fn a_check_in_two_parts_is_left_to_its_own_card() {
        needs_names!();
        let dir = deku_scratch("set-two-parts", &[]);
        let book = Book::load_from(&dir).unwrap();
        let (leaf, hash, part) = (book.rooms.iter())
            .filter(|r| r.drawn)
            .find_map(|r| {
                let on_main = |c: &&super::super::Check| c.part.unwrap_or(MAIN) == MAIN;
                let c = r.file.check.iter().find(on_main)?;
                Some((r.leaf.clone(), c.hash, r.file.part.first()?.key))
            })
            .expect("a check on the main part of a room of two");
        let path = dir.join(format!("{leaf}/checks.drawn.toml"));
        let text = std::fs::read_to_string(&path).unwrap();
        let copied = format!("{text}\n[[check]]\nhash = {hash}\npart = \"{part}\"\nguess = true\n");
        std::fs::write(&path, copied).unwrap();
        let before = data::read(&dir).unwrap();
        let edit = CheckEdit {
            needs: Some("bow".into()),
            why: Some("Fake shot".into()),
            ..Default::default()
        };
        let err = set_checks(&dir, &[(leaf, hash)], &edit).unwrap_err();
        assert!(err.to_string().contains("in parts"), "{err}");
        assert!(data::read(&dir).unwrap() == before, "nothing written");
    }

    #[test]
    fn set_checks_writes_nothing_when_one_need_doesnt_load() {
        needs_names!();
        let dir = derived_scratch("set-checks-bad");
        let book = Book::load_from(&dir).unwrap();
        let (leaf, main, other, _) = two_checks(&book);
        let before = data::read(&dir).unwrap();
        let edit = CheckEdit {
            needs: Some("no-such-word".into()),
            ..Default::default()
        };
        let checks = [(leaf.clone(), main), (leaf, other)];
        assert!(set_checks(&dir, &checks, &edit).is_err());
        assert!(data::read(&dir).unwrap() == before, "nothing written");
    }

    #[test]
    fn set_link_overrides_a_derived_link_then_edits_its_entry_of_yours() {
        needs_names!();
        let dir = derived_scratch("set-link");
        let book = Book::load_from(&dir).unwrap();
        let (room, link) = (book.rooms.iter())
            .filter(|r| r.live && !r.drawn)
            .find_map(|r| {
                let l = (r.file.link.iter()).find(|l| l.origin.path.ends_with(tree::DERIVED))?;
                Some((r, l))
            })
            .unwrap();
        let at = LinkAt {
            leaf: &room.leaf,
            from: link.from,
            to: link.to,
            to_part: link.to_part,
            via: link.via,
        };
        let find = |book: &Book| {
            let room = room_at(book, at.leaf).unwrap();
            let key = (at.from, at.to, at.to_part, at.via);
            (room.file.link.iter())
                .find(|l| (l.from, l.to, l.to_part, l.via) == key)
                .unwrap()
                .clone()
        };
        set_link(&dir, &at, "hookshot").unwrap();
        let mine = find(&Book::load_from(&dir).unwrap());
        assert!(!mine.origin.path.ends_with(tree::DERIVED));
        assert_eq!((mine.needs.as_str(), mine.guess), ("hookshot", true));
        set_link(&dir, &at, "bow").unwrap();
        let again = find(&Book::load_from(&dir).unwrap());
        assert_eq!((again.needs.as_str(), again.origin), ("bow", mine.origin));
    }

    #[test]
    fn set_part_name_names_a_part_then_renames_it_in_place() {
        needs_names!();
        let dir = deku_scratch("set-part-name", &[]);
        let book = Book::load_from(&dir).unwrap();
        let (leaf, part) = (book.rooms.iter())
            .filter(|r| r.drawn)
            .find_map(|r| Some((r.leaf.clone(), r.file.part.first()?.key)))
            .expect("a room of two parts");
        let path = dir.join(format!("{leaf}/spots.drawn.toml"));
        let text = std::fs::read_to_string(&path).unwrap();
        let tables = text.trim_end().split("\n\n");
        let unnamed: Vec<&str> = tables.filter(|t| !t.starts_with("[[part-name]]")).collect();
        std::fs::write(&path, unnamed.join("\n\n") + "\n").unwrap();
        let book = Book::load_from(&dir).unwrap();
        assert!(room_at(&book, &leaf).unwrap().file.part_name.is_empty());
        set_part_name(&dir, &leaf, part, "Fake Ledge").unwrap();
        set_part_name(&dir, &leaf, MAIN, "Fake Floor").unwrap();
        let book = Book::load_from(&dir).unwrap();
        let names = room_at(&book, &leaf).unwrap().file.part_names();
        assert_eq!(names.get(&part), Some(&"Fake Ledge"));
        assert_eq!(names.get(&MAIN), Some(&"Fake Floor"));
        set_part_name(&dir, &leaf, part, "Fake Shelf").unwrap();
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &leaf).unwrap();
        assert_eq!(room.file.part_names().get(&part), Some(&"Fake Shelf"));
        assert_eq!(room.file.part_name.len(), 2, "renamed in place");
        assert!(set_part_name(&dir, &leaf, part, " ").is_err());
    }
}
