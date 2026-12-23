//! `zootr probe landmarks`: what on a map asks a skill of Link, as the
//! map's Landmarks layer draws it (landmark derive spec).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_derive::map::landmarks::{Landmark, landmarks};
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::checks::xyz;
use zootr_logic::rules::Book;

/// A landmark's kind for a count: its sort and its need.
fn kind(m: &Landmark) -> String {
    format!("{:?} ({})", m.sort, m.needs).to_lowercase()
}

/// Prints `map`'s landmarks, each with its need, place and the links that
/// name it, then a count by kind. With no map, one line for every map in
/// the logic instead: its landmarks by kind, its parts and its links.
pub(super) fn landmarks_of(romfs: &Romfs, game: &Path, map: Option<&str>) -> Result<()> {
    let book = Book::load()?;
    if let Some(map) = map {
        let marks = landmarks(romfs, game, map, &book)?;
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        for m in &marks {
            println!("{} | {} | {} | {}", m.name, m.needs, xyz(m.at), m.id);
            for l in &m.links {
                println!("    {} > {} by {}: {}", l.from, l.to, l.via, l.needs);
            }
            *by.entry(kind(m)).or_default() += 1;
        }
        for (k, n) in by {
            println!("{n:4} {k}");
        }
        return Ok(());
    }
    let maps: BTreeSet<&str> = book.rooms.iter().map(|r| r.node.as_str()).collect();
    println!("map\tlandmarks\tparts\tlinks\tby kind");
    for map in maps {
        let Ok(marks) = landmarks(romfs, game, map, &book) else {
            println!("{map}\t-\t-\t-\tno level");
            continue;
        };
        let rooms = rooms_on(&book, map);
        let parts: BTreeSet<(u32, String)> = (rooms.iter())
            .flat_map(|r| r.file.link.iter().map(move |l| (r.file.room, l)))
            .flat_map(|(room, l)| [(room, l.from.to_string()), (l.to, l.to_part.to_string())])
            .collect();
        let links: usize = rooms.iter().map(|r| r.file.link.len()).sum();
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        for m in &marks {
            *by.entry(kind(m)).or_default() += 1;
        }
        let kinds: Vec<String> = by.iter().map(|(k, n)| format!("{n} {k}")).collect();
        println!(
            "{map}\t{}\t{}\t{links}\t{}",
            marks.len(),
            parts.len(),
            kinds.join(", ")
        );
    }
    Ok(())
}
