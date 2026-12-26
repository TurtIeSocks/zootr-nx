//! Each check of a place with its smallest item sets, by the search
//! `logic benchmark` and the map's "Summed up" use. `logic sets` prints
//! them, for `logic-looser` to hold a draft against main.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use crate::audits::benchmark::whole::{Items, Side};
use crate::audits::own_checks;
use zootr_game::world::Era;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::Place;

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
    Ok((checks(book, place).into_iter())
        .map(|c| (c, sorted(side.of(&searched, c))))
        .collect())
}

/// The checks of `place`, its rooms' and its own, by hash.
fn checks(book: &Book, place: &Place) -> BTreeSet<u64> {
    (book.rooms.iter())
        .filter(|r| place.holds(&r.node))
        .flat_map(|r| r.file.check.iter().map(|c| c.hash))
        .chain(own_checks(book, place).map(|(hash, _)| hash))
        .collect()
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

#[cfg(test)]
mod tests {
    use oot_api::{Area, Check};

    use super::*;

    /// A place's checks are its rooms' and the ones only its own file has,
    /// and no other place's.
    #[test]
    fn a_places_checks_hold_the_ones_no_room_draws() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let of = |area: Area| {
            let place = (book.places.iter())
                .find(|p| p.folder == area.word())
                .unwrap();
            checks(book, place)
        };
        let cavern = of(Area::IceCavern);
        assert!(cavern.contains(&Check::IceCavernCompassChest.hash()));
        assert!(cavern.contains(&Check::IceCavernSheikInIceCavern.hash()));
        assert!(!cavern.contains(&Check::HCMalonEgg.hash()));
        assert!(of(Area::HyruleCastle).contains(&Check::HCMalonEgg.hash()));
    }
}
