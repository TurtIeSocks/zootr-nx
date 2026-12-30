//! The maps and compasses' copies, by name: which item each stands for, and
//! which dungeon it belongs to. `map_copies` builds them.

use std::sync::LazyLock;

use crate::checks::ItemCheck;
use crate::copies::MADE;
use crate::dungeon::Dungeon;
use crate::known::{AreaName, ItemName, item};

/// The dungeons with a map and compass, in the order that numbers their
/// copies.
pub fn dungeons() -> impl Iterator<Item = Dungeon> {
    Dungeon::ALL.iter().copied().filter(|d| d.has_map())
}

/// What a copy stands for.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Map,
    Compass,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::Map, Self::Compass];

    /// The game's item it copies.
    pub fn template(self) -> &'static ItemName {
        match self {
            Self::Map => item::DUNGEON_MAP,
            Self::Compass => item::DUNGEON_COMPASS,
        }
    }

    /// Its part of a copy's name.
    fn part(self) -> &'static str {
        match self {
            Self::Map => "Map",
            Self::Compass => "Compass",
        }
    }
}

/// The copy of `kind` for dungeon `n` of [`dungeons`], counting from 1.
fn name(kind: Kind, n: usize) -> ItemName {
    ItemName::of(&format!("{MADE}{}{n:02}", kind.part()))
}

/// Every copy, with its kind and its dungeon.
pub static COPIES: LazyLock<Vec<(ItemName, Kind, Dungeon)>> = LazyLock::new(|| {
    (dungeons().zip(1..))
        .flat_map(|(d, n)| Kind::ALL.map(|k| (name(k, n), k, d)))
        .collect()
});

/// Every copy, by actor.
pub fn copies() -> impl Iterator<Item = ItemName> {
    COPIES.iter().map(|(c, ..)| *c)
}

/// `dungeon`'s copy of `kind`, for a dungeon that has them.
pub fn copy_for(kind: Kind, dungeon: Dungeon) -> Option<ItemName> {
    (COPIES.iter())
        .find(|(_, k, d)| *k == kind && *d == dungeon)
        .map(|(c, ..)| *c)
}

/// Whether `item` is a map or compass copy.
pub fn is_copy(item: &ItemName) -> bool {
    COPIES.iter().any(|(c, ..)| c == item)
}

/// The copy `check`, a map or compass chest, brings to the pool: its own
/// dungeon's. `None` for any other check.
pub fn pooled(check: &ItemCheck) -> Option<&'static ItemName> {
    COPIES
        .iter()
        .find(|(_, k, d)| d.area() == check.area && *k.template() == check.item)
        .map(|(c, ..)| c)
}

/// The game's item `item` copies, if it's a copy.
pub fn template(item: &ItemName) -> Option<&'static ItemName> {
    COPIES
        .iter()
        .find(|(c, ..)| c == item)
        .map(|(_, k, _)| k.template())
}

/// The dungeon copy `item` belongs to. `None` for any other item.
pub fn dungeon(item: &ItemName) -> Option<Dungeon> {
    COPIES.iter().find(|(c, ..)| c == item).map(|(_, _, d)| *d)
}

/// A copy's name after its dungeon's, which `area` gives.
pub fn copy_name(item: &ItemName, area: impl Fn(&AreaName) -> String) -> Option<String> {
    let (_, k, d) = COPIES.iter().find(|(c, ..)| c == item)?;
    Some(format!("{} {}", area(&d.area()), k.part()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_dungeon_has_its_own_map_and_compass() {
        assert_eq!(COPIES.len(), 20);
        let [map, compass] = Kind::ALL;
        assert!(is_copy(&name(map, 1)) && is_copy(&name(compass, 10)));
        assert!(!is_copy(&name(map, 11)));
    }
}
