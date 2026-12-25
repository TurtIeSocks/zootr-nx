//! What only the whole data tree can say: a file no loader reads, a link
//! to a room there is no file for, a keys file's part no room has. A few
//! files alone (a test's) load without it.

use std::collections::BTreeSet;

use anyhow::{Result, ensure};

use super::Book;
use super::files::HAND;
use super::rooms::{self, Entry, Room, read_room_part};
use crate::vocab::Place;

/// Whether some loader reads the file at `path`.
fn read(path: &str) -> bool {
    HAND.contains(&path)
        || rooms::claims(path)
        // Derive reads `nav`'s limits and ranges.
        || path == "player/limits.toml"
        || path == "player/arsenal.toml"
        // The damage model reads Link's attacks.
        || path == crate::damage::attacks::FILE
        || path == crate::damage::breaks::FILE
}

/// Every file of `tree` is one some loader reads.
pub(super) fn files(tree: &[(&str, &str)]) -> Result<()> {
    for (path, _) in tree {
        ensure!(read(path), "{path}: no loader reads a file of this name");
    }
    Ok(())
}

/// Each link of `rooms` leads to a room of its map there is a file for.
pub(super) fn links(rooms: &[Room]) -> Result<()> {
    let there: BTreeSet<(&str, u32)> = (rooms.iter())
        .map(|r| (r.node.as_str(), r.file.room))
        .collect();
    for room in rooms {
        for l in &room.file.link {
            ensure!(
                there.contains(&(room.node.as_str(), l.to)),
                "{}: {} leads to room {}, which has no file",
                l.origin,
                l.key(),
                l.to
            );
        }
    }
    Ok(())
}

/// Each part a keys file of `book` names is one of a room there is, as
/// `logic::worst::label` writes it.
pub(super) fn key_parts(book: &Book) -> Result<()> {
    let has = |node: &str, at: &str| {
        read_room_part(at).is_some_and(|(room, part)| {
            (book.rooms.iter())
                .find(|r| r.node == node && r.file.room == room)
                .is_some_and(|r| r.file.parts().contains(&part))
        })
    };
    for place in &book.places {
        for keys in &place.keys {
            let there = match keys.part.split_once('#') {
                Some((map, at)) => Place::from_word(map).is_some_and(|m| has(m.name().get(), at)),
                None => {
                    (place.rooms.as_deref()).is_some_and(|node| has(node, &keys.part))
                        || Place::from_word(&keys.part).is_some()
                }
            };
            ensure!(
                there,
                "the keys of {}: no room has the part `{}`",
                place.folder,
                keys.part
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::rooms::load::tests::{BASE, PARTS, base, deku_place, hand, loaded, placed};

    #[test]
    fn a_file_no_loader_reads_is_named() {
        let tree = [("player/abilities.toml", ""), ("player/abilites.toml", "")];
        assert!(files(&tree[..1]).is_ok());
        let err = files(&tree).unwrap_err().to_string();
        assert!(err.contains("player/abilites.toml"), "{err}");
    }

    #[test]
    fn a_link_to_a_room_with_no_file_is_an_error() {
        let rooms = loaded(&[base(BASE)]).unwrap();
        let err = links(&rooms).unwrap_err().to_string();
        assert!(err.contains("link to 0") && err.contains("room 0"), "{err}");
        let own = loaded(&[base(&BASE.replace("to = 0", "to = 4"))]).unwrap();
        assert!(links(&own).is_ok());
    }

    /// A keys file naming a part its dungeon lost would ask no key there.
    #[test]
    fn a_keys_file_names_parts_there_are() {
        needs_names!();
        let keys = "[[part]]\npart = \"4\"\nneeds = \"always\"\nwhy = \"fake\"\n";
        let mut files = [vec![deku_place()], base(PARTS)].concat();
        files.push(("areas/deku-tree/keys.derived.toml".into(), keys.into()));
        let mut book = Book::from_parts(&hand(), &placed(&files)).unwrap();
        let deku = (book.places.iter())
            .position(|p| p.folder == "deku-tree")
            .unwrap();
        let mut named = |part: &str| {
            book.places[deku].keys[0].part = part.into();
            key_parts(&book)
        };
        for there in ["4", "4b", "gohma-room", "kokiri-forest-child#02"] {
            named(there).unwrap();
        }
        for gone in ["4c", "5", "no-such-place", "kokiri-forest-child#02zz"] {
            let err = named(gone).unwrap_err();
            assert!(format!("{err:#}").contains(gone), "{err:#}");
        }
    }
}
