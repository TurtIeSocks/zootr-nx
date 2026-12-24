//! Each check of a place with its smallest item sets, by the search
//! `logic benchmark` and the map's "Summed up" use. `logic sets` prints
//! them, for `logic-looser` to hold a draft against main.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use crate::audits::benchmark::whole::{Items, Side};
use zootr_game::world::Era;
use zootr_logic::rules::Book;

/// The place `folder`'s scope id.
fn scope(book: &Book, folder: &str) -> Result<String> {
    (zootr_seed::bare::folders(book).into_iter())
        .find(|(_, f)| f == folder)
        .map(|(id, _)| id)
        .with_context(|| format!("{folder} has no scope"))
}

/// Each check of the place `folder` by hash, with its smallest item sets
/// at each era, in one order.
pub fn sets(
    romfs: &Romfs,
    book: &Book,
    folder: &str,
) -> Result<BTreeMap<u64, BTreeMap<Era, Vec<Items>>>> {
    let place = (book.places.iter())
        .find(|p| p.folder == folder)
        .with_context(|| format!("no place {folder}"))?;
    let side = Side::new(romfs, book)?;
    let searched = side.sets(&scope(book, folder)?)?;
    let checks: BTreeSet<u64> = (book.rooms.iter())
        .filter(|r| place.holds(&r.node))
        .flat_map(|r| r.file.check.iter().map(|c| c.hash))
        .collect();
    Ok((checks.into_iter())
        .map(|c| (c, sorted(side.of(&searched, c))))
        .collect())
}

/// `sets` in one order, each set's items and the sets themselves.
fn sorted(sets: BTreeMap<Era, Vec<Items>>) -> BTreeMap<Era, Vec<Items>> {
    (sets.into_iter())
        .map(|(era, mut sets)| {
            sets.iter_mut().for_each(|s| s.sort());
            sets.sort();
            (era, sets)
        })
        .filter(|(_, sets)| !sets.is_empty())
        .collect()
}
