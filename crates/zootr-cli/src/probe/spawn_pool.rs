//! `probe spawn-pool`: what a shuffled spawn rolls from, by region.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::entrances::{SpawnPool, Table};
use crate::rules::Book;
use crate::world::Era;

/// Prints each age's regions with their starts and the chance a roll
/// lands in each: every region alike, then each start in it.
pub(super) fn run(romfs: &Romfs) -> Result<()> {
    let pool = SpawnPool::read(romfs, &Table::read(romfs)?, &Book::load()?)?;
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
    Ok(())
}
