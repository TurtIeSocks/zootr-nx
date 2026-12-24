//! What counts small keys: the dungeons with keys, and the Gerudo Fortress.

use crate::dungeon::Dungeon;
use crate::known::{AreaName, Name, area};
use crate::settings::KEYED;

/// Each dungeon with keys, in the order that numbers their copies
/// ([`KeyPlace::number`]) and that Mixed rolls their modes in.
pub const DUNGEONS: [Dungeon; KEYED] = [
    Dungeon::BottomOfTheWell,
    Dungeon::ForestTemple,
    Dungeon::FireTemple,
    Dungeon::WaterTemple,
    Dungeon::ShadowTemple,
    Dungeon::SpiritTemple,
    Dungeon::TrainingGround,
    Dungeon::GanonsCastle,
];

/// A dungeon, or the Gerudo Fortress, which counts its thieves' keys the way
/// a dungeon does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPlace {
    Dungeon(Dungeon),
    Fortress,
}

impl KeyPlace {
    /// Every one, by its number.
    pub fn all() -> impl Iterator<Item = Self> {
        DUNGEONS
            .map(Self::Dungeon)
            .into_iter()
            .chain([Self::Fortress])
    }

    /// Its number in its copies' and models' names, from 1: a dungeon's in
    /// [`DUNGEONS`], the Fortress's after them. A dungeon without keys has
    /// none, and panics.
    pub fn number(self) -> usize {
        1 + match self {
            Self::Dungeon(d) => (DUNGEONS.iter().position(|k| *k == d))
                .unwrap_or_else(|| panic!("{} has no keys", d.label())),
            Self::Fortress => DUNGEONS.len(),
        }
    }

    /// Its `DungeonInfo` member.
    pub fn name(self) -> &'static Name {
        match self {
            Self::Dungeon(d) => d.name(),
            Self::Fortress => area::GERUDO_FORTRESS,
        }
    }

    /// Its area.
    pub const fn area(self) -> AreaName {
        match self {
            Self::Dungeon(d) => d.area(),
            Self::Fortress => *area::GERUDO_FORTRESS,
        }
    }

    /// How many small keys it has: the Fortress, one for each thief.
    pub const fn keys(self) -> u32 {
        match self {
            Self::Dungeon(d) => d.keys(),
            Self::Fortress => 4,
        }
    }
}

impl From<Dungeon> for KeyPlace {
    fn from(d: Dungeon) -> Self {
        Self::Dungeon(d)
    }
}

/// The dungeon with keys whose maps `rel`, a Banc file, is under.
pub fn dungeon_of(rel: &str) -> Option<Dungeon> {
    dungeon_in(rel.strip_prefix("Banc/")?.split('/').next()?)
}

/// The dungeon with keys `area` is. A map's name does too: a dungeon's is its
/// area's.
pub fn dungeon_in(area: &str) -> Option<Dungeon> {
    Dungeon::from_name(area).filter(|d| d.keys() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made copy is named by its number, and a saved seed holds the names.
    #[test]
    fn every_dungeon_with_keys_has_the_number_its_copies_are_named_by() {
        let numbers = KeyPlace::all().map(|p| p.number());
        assert!(numbers.eq(1..=9));
        let keyed = |d: &&Dungeon| d.keys() > 0;
        assert_eq!(Dungeon::ALL.iter().filter(keyed).count(), DUNGEONS.len());
        assert!(DUNGEONS.iter().all(|d| keyed(&d)));
        assert_eq!(KeyPlace::from(Dungeon::BottomOfTheWell).number(), 1);
        assert_eq!(KeyPlace::from(Dungeon::GanonsCastle).number(), 8);
    }
}
