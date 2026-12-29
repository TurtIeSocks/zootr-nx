//! Puzzles the maintainer called mapped (unmapped signs spec): a room's
//! rules cover them without naming a flag or a thing of theirs, so the map
//! puts no sign on them. A note for the editor: logic and derive never
//! read it.

use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};
use schemars::JsonSchema;
use serde::Deserialize;

use super::edit::room_at;
use super::write::append;
use super::{Origin, draw};
use crate::rules::data::debug_but_origin;
use crate::rules::set::{file_or_new, quote, write_checked};

/// A puzzle no rule needs to name.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mapped {
    /// Its logic graph, by its name's hash.
    pub graph: u32,
    /// How the rules cover it, or why they needn't.
    pub why: String,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Mapped { graph, why });

/// Adds `yours` to a room's: each says why, and none twice.
pub(super) fn lay(base: &mut Vec<Mapped>, yours: Vec<Mapped>) -> Result<()> {
    for m in yours {
        let what = format!("{}: mapped puzzle {:#010x}", m.origin, m.graph);
        ensure!(!m.why.trim().is_empty(), "{what} has no `why`");
        ensure!(
            base.iter().all(|b| b.graph != m.graph),
            "{what} is noted twice"
        );
        base.push(m);
    }
    Ok(())
}

/// Notes that the rules cover the puzzle of `graph` in the room at `leaf`,
/// and `why`, in that room's own actors file. Returns the file written.
pub fn set_mapped(dir: &Path, leaf: &str, graph: u32, why: &str) -> Result<PathBuf> {
    let (mut files, book) = draw::load(dir)?;
    room_at(&book, leaf)?;
    let i = file_or_new(&mut files, format!("{leaf}/actors.toml"), "");
    let lines = [
        format!("graph = {graph:#010x}"),
        format!("why = {}", quote(why.trim())),
    ];
    files[i].1 = append(&files[i].1, "[[mapped]]", &lines)
        .trim_start()
        .to_owned();
    Ok(write_checked(dir, &files, &[i])?.remove(0))
}

#[cfg(test)]
mod tests {
    use super::super::write::deku_scratch;
    use super::*;
    use crate::rules::Book;

    /// A puzzle called mapped is kept with its room, in a file it makes or
    /// one there already, once, and with a reason.
    #[test]
    fn a_puzzle_is_noted_as_mapped_once_with_a_reason() {
        needs_names!();
        let dir = deku_scratch("mapped", &[]);
        let book = Book::load_from(&dir).unwrap();
        let mut deku = (book.rooms.iter()).filter(|r| r.leaf.contains("deku-tree"));
        let has = |leaf: &str| dir.join(leaf).join("actors.toml").exists();
        let with = deku.clone().find(|r| has(&r.leaf)).unwrap();
        let without = deku.find(|r| !has(&r.leaf)).unwrap();
        for room in [with, without] {
            set_mapped(&dir, &room.leaf, 0xfa4e, " fake \"reason\" ").unwrap();
            let book = Book::load_from(&dir).unwrap();
            let file = &room_at(&book, &room.leaf).unwrap().file;
            let noted: Vec<_> = (file.mapped.iter())
                .map(|m| (m.graph, m.why.as_str()))
                .collect();
            assert_eq!(noted, [(0xfa4e, "fake \"reason\"")]);
            assert_eq!(file.pushable.len(), room.file.pushable.len());
        }
        assert!(set_mapped(&dir, &with.leaf, 0xfa4e, "again").is_err());
        assert!(set_mapped(&dir, &with.leaf, 0xfa4f, " ").is_err());
    }
}
