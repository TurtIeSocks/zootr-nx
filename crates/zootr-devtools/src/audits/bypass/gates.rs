//! The gates derived links cite: each placement a link's `why` names as
//! standing in its way, and what it asks (leak net spec, the bypass audit).

use std::collections::BTreeMap;

use zootr_logic::cited::cites;
use zootr_logic::rules::Book;

/// A placement live links cite, by hash, in one scope.
#[derive(Debug)]
pub struct Gate {
    pub hash: u64,
    pub name: String,
    pub need: String,
    /// Its links, each by its room's index in the book's rooms and its own
    /// in the room's: those whose `why` cites it, and those that ask its
    /// flag.
    pub links: Vec<(usize, usize)>,
    /// Those whose `why` cites it, where it stands.
    pub cited: Vec<(usize, usize)>,
}

/// The gates of the book's rooms at `rooms`, by hash.
pub fn gates(book: &Book, rooms: &[usize]) -> BTreeMap<u64, Gate> {
    let mut out: BTreeMap<u64, Gate> = BTreeMap::new();
    for &r in rooms {
        for (l, link) in book.rooms[r].file.link.iter().enumerate() {
            for c in cites(&link.why) {
                let gate = out.entry(c.hash).or_insert_with(|| Gate {
                    hash: c.hash,
                    name: c.name,
                    need: c.need,
                    links: vec![],
                    cited: vec![],
                });
                if !gate.cited.contains(&(r, l)) {
                    gate.cited.push((r, l));
                    gate.links.push((r, l));
                }
            }
        }
    }
    // A link that asks a door's flag waits on that door, whatever its
    // `why` says: a hover over the shutters a playtest confirmed.
    for gate in out.values_mut().filter(|g| g.need.starts_with("flag:#")) {
        for &r in rooms {
            for (l, link) in book.rooms[r].file.link.iter().enumerate() {
                if link.needs.contains(&gate.need) && !gate.links.contains(&(r, l)) {
                    gate.links.push((r, l));
                }
            }
        }
    }
    out
}
