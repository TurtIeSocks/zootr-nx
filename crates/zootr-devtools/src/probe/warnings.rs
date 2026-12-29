//! `zootr probe unmapped MAP`: what of a map no logic covers, as the map's
//! warning signs show it (unmapped signs spec).

use anyhow::{Result, ensure};
use ounce_romfs::Romfs;

use zootr_derive::map::unmapped::unmapped;
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::checks::xyz;
use zootr_game::known::MapName;
use zootr_logic::rules::Book;

/// Prints each of `map`'s signs with its room and place, a puzzle's flags
/// and pieces under it, then how many there are of each sort.
pub(super) fn warnings(romfs: &Romfs, map: &MapName) -> Result<()> {
    let book = Book::load()?;
    ensure!(
        !rooms_on(&book, map).is_empty(),
        "the logic has no map {map}: `zootr probe landmarks` lists its maps"
    );
    let signs = unmapped(romfs, map, &book, None)?;
    for sign in &signs {
        let room = sign.room.as_deref().unwrap_or("no room");
        let Some(puzzle) = &sign.puzzle else {
            println!("{} | {room} | {} | no link leads in", sign.id, xyz(sign.at));
            continue;
        };
        println!("{} | {room} | {} | {}", sign.id, xyz(sign.at), puzzle.name);
        println!("    flags {}", puzzle.flags.join(", "));
        for p in &puzzle.pieces {
            println!("    {} | {} | {}", p.what, xyz(p.at), p.hash);
        }
    }
    let puzzles = signs.iter().filter(|s| s.puzzle.is_some()).count();
    println!("{puzzles} puzzles, {} zones", signs.len() - puzzles);
    Ok(())
}
