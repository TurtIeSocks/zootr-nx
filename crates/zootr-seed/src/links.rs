//! Saving an edit to a link in the checkout (draw the logic spec, 6): where
//! a small key's rule changed, its dungeon's key counts are worked out
//! again in the same save.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_logic::rules::chips::Chip;
use zootr_logic::rules::rooms::draw::{self, Files, LinkEdit};
use zootr_logic::rules::{Book, data};

use crate::key_counts::recount;

/// Makes `edit` in the logic folder `dir`, all of it or none. `romfs` opens
/// the game, which only a count of keys reads.
pub fn save(dir: &Path, edit: &LinkEdit, romfs: impl FnOnce() -> Result<Romfs>) -> Result<()> {
    let (before, book) = draw::load(dir)?;
    let after = edited(&before, &book, edit, romfs)?;
    draw::save(dir, &before, &after).map(drop)
}

/// `files`, which `book` was read from, with `edit` made and its keys
/// counted.
fn edited(
    files: &Files,
    book: &Book,
    edit: &LinkEdit,
    romfs: impl FnOnce() -> Result<Romfs>,
) -> Result<Files> {
    let node = &edit.room(book)?.node;
    let mut after = draw::relink(files.clone(), book, edit)?;
    if locks(book, node) != locks(&Book::from_tree(&data::pairs(&after))?, node) {
        recount(&romfs()?, book, &mut after, node)?;
    }
    Ok(after)
}

/// Each link of the map `node` that asks a small key: its two ends, its
/// rule and whether it's off.
fn locks(book: &Book, node: &str) -> Vec<(String, String, String, bool)> {
    let rooms = book.rooms.iter().filter(|r| r.node == node);
    let links = rooms.flat_map(|r| r.file.link.iter().map(move |l| (r, l)));
    (links.filter(|(_, l)| !Chip::named(&l.expr, |_| false).is_empty()))
        .map(|(r, l)| {
            let from = format!("{}{}", r.file.room, l.from);
            let to = format!("{}{}", l.to, l.to_part);
            (from, to, l.needs.clone(), l.off)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use anyhow::bail;
    use oot_api::Area;
    use zootr_logic::rules::rooms::draw::LinkChange;
    use zootr_logic::rules::rooms::edit::LinkAt;
    use zootr_logic::rules::rooms::write::deku_scratch;

    use super::*;

    /// Only a change to a door that asks a small key opens the game, to
    /// count its dungeon's keys again.
    #[test]
    fn only_a_key_doors_new_rule_opens_the_game() {
        needs_names!();
        let dir = deku_scratch("key-door", &[Area::ForestTemple]);
        let (files, book) = draw::load(&dir).unwrap();
        let mut links = (book.rooms.iter()).flat_map(|r| r.file.link.iter().map(move |l| (r, l)));
        let (room, door) = links.find(|(_, l)| l.needs.starts_with("lock:")).unwrap();
        let asked = |needs: &str| {
            let at = LinkAt {
                leaf: &room.leaf,
                from: door.from,
                to: door.to,
                to_part: door.to_part,
                via: door.via,
            };
            let change = LinkChange {
                needs: Some(needs.to_owned()),
                ..Default::default()
            };
            edited(&files, &book, &LinkEdit::Change(at, change), || {
                bail!("the game is opened")
            })
        };
        assert!(asked(&door.needs).is_ok(), "the rule it had");
        let opened = asked("always").unwrap_err().to_string();
        assert_eq!(opened, "the game is opened");
    }
}
