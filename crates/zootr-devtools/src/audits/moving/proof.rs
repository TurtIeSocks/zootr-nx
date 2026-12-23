//! A move's proof (hand-owned places spec, A5): each check of the place
//! has the same smallest item sets after it as before, by the search
//! `logic benchmark` and the map's "Summed up" use. `logic sets` prints
//! them, for `logic-looser` to hold a draft against main.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use crate::audits::benchmark::whole::{Items, Side};
use zootr_game::world::Era;
use zootr_logic::rules::Book;

/// The checks of `checks` whose sets in place `id` differ between
/// `before` and `after`.
pub(super) fn changed(
    romfs: &Romfs,
    before: &Side<'_>,
    after: &Book,
    id: &str,
    checks: &BTreeSet<u64>,
) -> Result<Vec<u64>> {
    let after = Side::new(romfs, after)?;
    let (b, a) = (before.sets(id)?, after.sets(id)?);
    Ok((checks.iter().copied())
        .filter(|&c| sorted(before.of(&b, c)) != sorted(after.of(&a, c)))
        .collect())
}

/// The place `folder`'s scope id.
pub(super) fn scope(book: &Book, folder: &str) -> Result<String> {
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
