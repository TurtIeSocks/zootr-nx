//! `zootr logic reviewed`: the maintainer signs a place off (hand-owned
//! places spec, A6). Each entry of its rooms marked unreviewed (`guess =
//! true`) loses the mark in the file it came from. Derive's own files keep
//! theirs: the next derive writes them again.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};

use crate::rules::halves::blocks;
use crate::rules::rooms::Room;
use crate::rules::rooms::tree::DERIVED;
use crate::rules::{Book, Origin};

/// Each file of `tree` whose marks the place `folder` clears, or its
/// rooms numbered `room` alone, with its text after.
pub fn reviewed(
    tree: &[(String, String)],
    book: &Book,
    folder: &str,
    room: Option<u32>,
) -> Result<Vec<(String, String)>> {
    let place = (book.places.iter())
        .find(|p| p.folder == folder)
        .with_context(|| format!("no place {folder}"))?;
    let origins: Vec<&Origin> = (book.rooms.iter())
        .filter(|r| place.holds(&r.node) && room.is_none_or(|n| r.file.room == n))
        .flat_map(guessed)
        .filter(|o| !o.path.ends_with(DERIVED))
        .collect();
    cleared(tree, &origins)
}

/// Each file of `tree` holding one of `origins`' entries, with its text
/// after those entries lose their `guess = true`.
pub(crate) fn cleared(
    tree: &[(String, String)],
    origins: &[&Origin],
) -> Result<Vec<(String, String)>> {
    let mut marked: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for o in origins {
        let line = usize::try_from(o.line)?.saturating_sub(1);
        marked.entry(&o.path).or_default().insert(line);
    }
    let mut out = vec![];
    for (path, at) in marked {
        let (_, text) = (tree.iter())
            .find(|(p, _)| p == path)
            .with_context(|| format!("{path} isn't in the data"))?;
        out.push((path.to_owned(), clear(text, &at)));
    }
    Ok(out)
}

/// Where each entry of `r` marked unreviewed came from.
pub(crate) fn guessed(r: &Room) -> Vec<&Origin> {
    let (f, s) = (&r.file, &r.spots);
    let marks = (f.link.iter().map(|e| (e.guess, &e.origin)))
        .chain(s.link.iter().map(|e| (e.guess, &e.origin)))
        .chain(f.check.iter().map(|e| (e.guess, &e.origin)))
        .chain(f.flag.iter().chain(&s.flag).map(|e| (e.guess, &e.origin)))
        .chain(f.bean.iter().map(|e| (e.guess, &e.origin)))
        .chain(f.rupee.iter().map(|e| (e.guess, &e.origin)));
    marks.filter(|(g, _)| *g).map(|(_, o)| o).collect()
}

/// `text` without the `guess = true` of each entry holding a line in `at`.
fn clear(text: &str, at: &BTreeSet<usize>) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut drop = BTreeSet::new();
    for b in blocks(&lines)
        .iter()
        .filter(|b| at.iter().any(|l| b.lines.contains(l)))
    {
        drop.extend(
            b.lines
                .clone()
                .filter(|&i| lines[i].trim() == "guess = true"),
        );
    }
    let kept: Vec<&str> = (lines.iter().enumerate())
        .filter(|(i, _)| !drop.contains(i))
        .map(|(_, l)| *l)
        .collect();
    kept.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the entries asked for lose their mark, and nothing else moves.
    #[test]
    fn a_reviewed_entry_loses_its_mark_alone() {
        let text = "[[link]]\nto = 1\nneeds = \"always\"\nguess = true\n\n[[link]]\nto = 2\nneeds = \"bombs\"\nguess = true\n";
        assert_eq!(
            clear(text, &BTreeSet::from([0])),
            "[[link]]\nto = 1\nneeds = \"always\"\n\n[[link]]\nto = 2\nneeds = \"bombs\"\nguess = true\n"
        );
    }
}
