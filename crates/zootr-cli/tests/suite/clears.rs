//! The room editor's clear on every map there is. What it does to one is
//! tested beside it.

use std::collections::BTreeSet;
use std::path::Path;

use zootr_game::game::no_names;
use zootr_logic::rules::rooms::draw::{Clears, Files, clear, clears, load};
use zootr_logic::rules::rooms::tree::is_derived_keys;
use zootr_logic::rules::rooms::{LOCK, part_of};
use zootr_logic::rules::{Book, data};

/// Every map clears to its rooms, in one go. Every check, switch and exit
/// is still in its room, every two rooms a link joined still are, and a
/// small-key door between two of them stays locked.
#[test]
fn every_map_clears_to_its_rooms() {
    if no_names() {
        return;
    }
    let (mut files, book) = load(Path::new(data::LOGIC_DIR)).unwrap();
    let nodes: BTreeSet<&str> = (book.rooms.iter().filter(|r| r.drawn))
        .map(|r| r.node.as_str())
        .collect();
    for node in &nodes {
        files = clear(files, &book, node).unwrap();
    }
    // The small-key counts name the parts there were.
    let files: Files = files
        .into_iter()
        .filter(|(p, _)| !is_derived_keys(p))
        .collect();
    let after = Book::from_tree(&data::pairs(&files)).unwrap();

    type Things = BTreeSet<(u32, &'static str, String)>;
    let things = |book: &Book, node: &str| -> Things {
        let rooms = book.rooms.iter().filter(|r| r.node == node);
        rooms
            .flat_map(|r| {
                let (n, f) = (r.file.room, &r.file);
                let checks = f.check.iter().map(|c| ("check", c.hash.to_string()));
                let flags = f.flag.iter().map(|c| ("flag", c.word()));
                let exits = f.exit.iter().map(|c| ("exit", c.hash.to_string()));
                let lands = f.arrival.iter().map(|c| ("arrival", c.hash.to_string()));
                let ways = f.link.iter().filter(|l| l.to != n);
                let ways = ways.map(|l| ("link", l.to.to_string()));
                let all = checks.chain(flags).chain(exits).chain(lands).chain(ways);
                all.map(|(what, id)| (n, what, id)).collect::<Vec<_>>()
            })
            .collect()
    };
    let locks = |book: &Book, node: &str| -> BTreeSet<String> {
        let rooms = book.rooms.iter().filter(|r| r.node == node);
        let links = rooms.flat_map(|r| &r.file.link);
        let words = links.flat_map(|l| l.expr.words().map(str::to_owned));
        words.filter(|w| w.starts_with(LOCK)).collect()
    };
    let (mut doors, mut opened) = (0, 0);
    for node in nodes {
        assert_eq!(things(&after, node), things(&book, node), "{node}");
        let had = clears(&book, node).unwrap();
        let kept = Clears {
            kept: had.kept,
            ..Clears::default()
        };
        assert_eq!(clears(&after, node).unwrap(), kept, "{node}");
        for r in after.rooms.iter().filter(|r| r.node == node) {
            let mut held = BTreeSet::new();
            let twice = (r.file.check.iter()).find(|c| !held.insert((c.hash, part_of(c.part))));
            assert!(twice.is_none(), "{node}: {twice:?}");
        }
        let stay = locks(&after, node).len();
        assert_eq!(locks(&book, node).len(), stay + had.locks, "{node}");
        (doors, opened) = (doors + stay, opened + had.locks);
    }
    assert_eq!((doors, opened), (30, 7));
}
