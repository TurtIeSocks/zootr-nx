//! A check's rule and zone in a moved place. A check may stand in more
//! than one room or part (both ages' maps), and logic takes its kind's
//! need in every copy or in none, so a save reaches the copies that must
//! agree with it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use super::{Edits, Fields, Files, Rule, drawn, kept, load, rule, saved, zone};
use crate::rules::Book;
use crate::rules::rooms::edit::CheckEdit;
use crate::rules::rooms::{Check, Key, Room};

/// Sets check `hash`, standing in part `part` of the room at `leaf`: its
/// rule and its zone, and its rule in its other copies ([`save`]).
/// Returns the files written.
pub fn set_check(
    dir: &Path,
    leaf: &str,
    hash: u64,
    part: Key,
    to: &Rule,
    zone_: Key,
) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    let c = (room.file.check(hash, Some(part)))
        .with_context(|| format!("{leaf} has no check {hash} in {part}"))?;
    let mut edits = Edits::default();
    let moved = zone(&book, room, &c.origin, zone_)?;
    save(&mut edits, &book, room, c, Some(to), moved)?;
    edits.write(dir, files)
}

/// Writes `edit` into each of `checks` (its moved room's leaf, its hash),
/// where it's drawn. Returns the files written.
pub(in crate::rules::rooms) fn set_checks(
    dir: &Path,
    files: Files,
    book: &Book,
    checks: &[(String, u64)],
    edit: &CheckEdit,
) -> Result<Vec<PathBuf>> {
    let mut edits = Edits::default();
    for (leaf, hash) in checks {
        let room = drawn(book, leaf)?;
        let c = (room.file.check(*hash, None))
            .with_context(|| format!("{leaf} has no check {hash}"))?;
        let to = (edit.needs.is_some() || edit.why.is_some()).then(|| Rule::Own {
            needs: edit.needs.clone().unwrap_or_else(|| c.needs.clone()),
            why: edit.why.clone().unwrap_or_else(|| c.why.clone()),
        });
        if let Some(Rule::Own { needs, why }) = &to {
            ensure!(
                !needs.is_empty() && !why.is_empty(),
                "{leaf}: check {hash} takes its kind's need: a rule of its own needs both a need and a why"
            );
        }
        let moved = match edit.part {
            Some(part) => zone(book, room, &c.origin, part)?,
            None => Default::default(),
        };
        save(&mut edits, book, room, c, to.as_ref(), moved)?;
    }
    edits.write(dir, files)
}

/// Adds the save of check `c` of `room` to `edits`: the fields and keys
/// of `moved`, and rule `to` when given. The rule reaches a copy of the
/// check elsewhere that would stop agreeing with it: back to the kind's,
/// each copy; one of its own, each copy with none or with the rule `c`
/// had. A copy with a rule that differs keeps it.
fn save(
    edits: &mut Edits,
    book: &Book,
    room: &Room,
    c: &Check,
    to: Option<&Rule>,
    moved: (Fields, Vec<&'static str>),
) -> Result<()> {
    let (mut fields, mut drop) = moved;
    if let Some(to) = to {
        let all = || {
            (book.rooms.iter().filter(|r| r.drawn))
                .flat_map(|r| &r.file.check)
                .filter(|o| o.hash == c.hash)
        };
        ensure!(
            !matches!(to, Rule::Kind) || !all().any(|o| o.fetched),
            "it's fetched from another zone too, so it says its own rule: `always` for none"
        );
        let (set, gone) = match to {
            Rule::Kind => (vec![], vec!["needs", "why"]),
            Rule::Own { needs, why } => (rule(&kept(book, room, needs)?, why), vec![]),
        };
        let changed = set != rule(&c.needs, &c.why);
        let follows = |o: &&Check| match to {
            Rule::Kind => o.own(),
            Rule::Own { .. } => changed && (!o.own() || o.needs == c.needs),
        };
        // A copy it's fetched from asks by how far it is: it goes its own way.
        let copies = all().filter(|o| o.origin != c.origin && !o.fetched && !c.fetched);
        for o in copies.filter(follows) {
            edits.change(&o.origin, "[[check]]", set.clone(), saved(&gone));
        }
        fields.extend(set);
        drop.extend(gone);
    }
    edits.change(&c.origin, "[[check]]", fields, saved(&drop));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::data;
    use crate::rules::rooms::edit;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{MAIN, part_of};

    /// Every copy of check `hash`: its room's leaf, its part, its need and
    /// its why.
    fn copies(book: &Book, hash: u64) -> Vec<(String, Key, String, String)> {
        (book.rooms.iter())
            .flat_map(|r| r.file.check.iter().map(move |c| (r, c)))
            .filter(|(_, c)| c.hash == hash)
            .map(|(r, c)| {
                let (needs, why) = (c.needs.clone(), c.why.clone());
                (r.leaf.clone(), part_of(c.part), needs, why)
            })
            .collect()
    }

    /// A check drawn in two rooms, neither copy with a rule of its own.
    fn twice(book: &Book) -> u64 {
        (book.rooms.iter().filter(|r| r.drawn && r.live))
            .flat_map(|r| &r.file.check)
            .map(|c| c.hash)
            .find(|&h| {
                let all = copies(book, h);
                all.len() == 2 && all[0].0 != all[1].0 && all.iter().all(|c| c.2.is_empty())
            })
            .expect("a moved check on both ages' maps")
    }

    fn own(needs: &str) -> Rule {
        Rule::Own {
            needs: needs.into(),
            why: "Fake shot".into(),
        }
    }

    fn needs(dir: &Path, hash: u64) -> [String; 2] {
        let all = copies(&Book::load_from(dir).unwrap(), hash);
        [all[0].2.clone(), all[1].2.clone()]
    }

    /// A check on both ages' maps takes a rule of its own in both, both
    /// change while they're alike, and both go back to the kind's need.
    #[test]
    fn a_rule_reaches_a_checks_copy_in_the_other_map() {
        needs_names!();
        let dir = deku_scratch("check-copies", &[]);
        let before = data::read(&dir).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let hash = twice(&book);
        let all = copies(&book, hash);
        let set = |i: usize, to: &Rule| {
            let (leaf, part, ..) = &all[i];
            set_check(&dir, leaf, hash, *part, to, *part).unwrap();
        };
        set(0, &own("bow"));
        assert_eq!(needs(&dir, hash), ["bow", "bow"]);
        set(1, &own("bombs"));
        assert_eq!(needs(&dir, hash), ["bombs", "bombs"]);
        set(0, &Rule::Kind);
        assert_eq!(needs(&dir, hash), ["", ""]);
        // As they were, but for the `guess` marks a save clears.
        let plain = |files: Vec<(String, String)>| -> Vec<(String, String)> {
            (files.into_iter())
                .map(|(p, t)| (p, t.replace("guess = true\n", "")))
                .collect()
        };
        assert!(plain(data::read(&dir).unwrap()) == plain(before));
    }

    /// A copy whose rule differs keeps it when the other's changes.
    #[test]
    fn a_copy_with_a_rule_that_differs_keeps_it() {
        needs_names!();
        let dir = deku_scratch("check-differs", &[]);
        let book = Book::load_from(&dir).unwrap();
        let hash = twice(&book);
        let all = copies(&book, hash);
        set_check(&dir, &all[0].0, hash, all[0].1, &own("bow"), all[0].1).unwrap();
        let path = dir.join(format!("{}/checks.drawn.toml", all[1].0));
        let text = std::fs::read_to_string(&path).unwrap();
        let at = text.find(&format!("hash = {hash}\n")).unwrap();
        let (head, tail) = text.split_at(at);
        let tail = tail.replacen("needs = \"bow\"", "needs = \"always\"", 1);
        std::fs::write(&path, format!("{head}{tail}")).unwrap();
        assert_eq!(needs(&dir, hash), ["bow", "always"]);
        set_check(&dir, &all[0].0, hash, all[0].1, &own("bombs"), all[0].1).unwrap();
        assert_eq!(needs(&dir, hash), ["bombs", "always"]);
    }

    /// The Selection card writes a moved place's drawn entries, never one
    /// of yours over them, so the popup can still take the rule back.
    #[test]
    fn many_checks_are_set_where_they_are_drawn() {
        needs_names!();
        let dir = deku_scratch("check-selection", &[]);
        let book = Book::load_from(&dir).unwrap();
        let (room, c) = (book.rooms.iter().filter(|r| r.drawn && r.live))
            .find_map(|r| {
                let c = (r.file.check.iter())
                    .find(|c| !c.own() && c.part.is_none() && copies(&book, c.hash).len() == 1)?;
                (!r.file.part.is_empty()).then_some((r, c))
            })
            .expect("a moved room of two parts with a check of its kind's need");
        let (leaf, hash, part) = (room.leaf.clone(), c.hash, room.file.part[0].key);
        let checks = [(leaf.clone(), hash)];
        let mut change = CheckEdit {
            needs: Some("bow".into()),
            ..Default::default()
        };
        let err = edit::set_checks(&dir, &checks, &change).unwrap_err();
        assert!(err.to_string().contains("both a need and a why"), "{err}");
        change.why = Some("Fake shot".into());
        change.part = Some(part);
        let wrote = edit::set_checks(&dir, &checks, &change).unwrap();
        assert!(wrote.iter().all(|p| p.ends_with("checks.drawn.toml")));
        let now = copies(&Book::load_from(&dir).unwrap(), hash);
        assert_eq!((now[0].1, now[0].2.as_str()), (part, "bow"));
        set_check(&dir, &leaf, hash, part, &Rule::Kind, MAIN).unwrap();
        let now = copies(&Book::load_from(&dir).unwrap(), hash);
        assert_eq!((now[0].1, now[0].2.as_str()), (MAIN, ""));
    }
}
