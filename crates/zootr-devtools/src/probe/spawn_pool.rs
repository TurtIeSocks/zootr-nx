//! `probe spawn-pool`: what a shuffled spawn rolls from, by region.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_game::world::Era;
use zootr_ids::settings::NewGame;
use zootr_logic::entrances::{Entrances, LEAVE_AREAS, LEAVE_CHECKS, SpawnPool, Table, leaves};
use zootr_logic::logic::Data;
use zootr_logic::rules::Book;

/// Prints each age's regions with their starts and the chance a roll
/// lands in each: every region alike, then each start in it. Then each
/// start's reach on `new_game`.
pub(super) fn run(romfs: &Romfs, new_game: &NewGame) -> Result<()> {
    let book = Book::load()?;
    let pool = SpawnPool::read(romfs, &Table::read(romfs)?, &book)?;
    for era in Era::BOTH {
        let mut areas: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (_, start) in pool.starts().iter().filter(|(e, _)| *e == era) {
            areas
                .entry(pool.region(start))
                .or_default()
                .push(&start.spot);
        }
        let total: usize = areas.values().map(Vec::len).sum();
        let count = areas.len();
        let mut rows: Vec<_> = areas.into_iter().collect();
        rows.sort_by_key(|(area, spots)| (std::cmp::Reverse(spots.len()), *area));
        println!("{era:?}: {total} starts in {count} regions");
        for (area, spots) in rows {
            let odds = 100.0 / count as f64;
            println!(
                "  {odds:5.1}%  {:2}  {area}  {}",
                spots.len(),
                spots.join(" ")
            );
        }
    }
    reaches(romfs, &pool, &book, new_game)
}

/// Each start's reach, fewest checks first, `kept` where a roll keeps it.
fn reaches(romfs: &Romfs, pool: &SpawnPool, book: &Book, new_game: &NewGame) -> Result<()> {
    let checks = zootr_logic::holders::roster::dealt(romfs, new_game)?;
    let mut data = Data::read(romfs, &checks)?;
    let reaches = pool.reaches(&mut data, book, &checks, new_game, &Entrances::default())?;
    let mut rows: Vec<_> = pool.starts().iter().zip(&reaches).collect();
    rows.sort_by_key(|(_, r)| r.as_ref().map(|r| (r.checks, r.areas.len())));
    println!("\nReach (a roll keeps {LEAVE_AREAS}+ areas and {LEAVE_CHECKS}+ checks):");
    for ((era, start), reach) in rows {
        let Some(r) = reach else {
            println!("  {era:?}  lands nowhere  {}", start.spawn());
            continue;
        };
        let kept = if leaves(r) { "kept" } else { "DROPPED" };
        let areas: Vec<&str> = r.areas.iter().map(String::as_str).collect();
        println!(
            "  {era:?}  {kept:7}  {:4} checks  {:2} areas  {}  [{}]",
            r.checks,
            r.areas.len(),
            start.spawn(),
            areas.join(" ")
        );
    }
    Ok(())
}
