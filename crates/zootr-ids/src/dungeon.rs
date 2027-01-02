//! The twelve dungeons.

use crate::known::{AreaName, MapName, Name, field, map};
use crate::typed::words;

words! {
    /// A dungeon, by its id in saved seeds and `--door`, with the map it is
    /// in. The order numbers the tracker's door flags and what the hook reads
    /// of the boss doors. Ganon's Castle is last: only `on-ganon` shuffles its
    /// door.
    Dungeon: MapName {
        DekuTree = "deku-tree": map::INSIDE_THE_DEKU_TREE;
        DodongosCavern = "dodongos-cavern": map::DODONGO_CAVERN;
        JabuJabu = "jabu-jabu": map::INSIDE_JABU_JABU_BELLY;
        ForestTemple = "forest-temple": map::FOREST_TEMPLE;
        FireTemple = "fire-temple": map::FIRE_TEMPLE;
        WaterTemple = "water-temple": map::WATER_TEMPLE;
        ShadowTemple = "shadow-temple": map::SHADOW_TEMPLE;
        SpiritTemple = "spirit-temple": map::SPIRIT_TEMPLE;
        BottomOfTheWell = "bottom-of-the-well": map::BOTTOM_OF_THE_WELL;
        IceCavern = "ice-cavern": map::ICE_CAVERN;
        TrainingGround = "gerudo-training-ground": map::GERUDO_TRAINING_GROUND;
        /// Saved seeds hold this id. As a place, `ganons-castle` is the
        /// grounds outside, and the dungeon is `inside-ganons-castle`.
        GanonsCastle = "ganons-castle": map::INSIDE_GANON_CASTLE;
    }
}

/// What a dungeon is, past its id and its map.
struct Facts {
    label: &'static str,
    short: &'static str,
    door: &'static str,
    inside: &'static Name,
    outside: &'static Name,
    boss: Option<&'static MapName>,
    keys: u32,
}

impl Dungeon {
    const fn facts(self) -> Facts {
        match self {
            Self::DekuTree => Facts {
                label: "Deku Tree",
                short: "DT",
                door: "Kokiri Forest",
                inside: field::ENTRANCE,
                outside: field::FRONT_DEKU_TREE,
                boss: Some(map::GOHMA_STAGE),
                keys: 0,
            },
            Self::DodongosCavern => Facts {
                label: "Dodongo's Cavern",
                short: "DC",
                door: "Death Mountain Trail",
                inside: field::DODONGO_CAVERN_MOUNTAIN_TRAIL_SIDE,
                outside: field::MOUNTAIN_TRAIL_DODONGO_CAVERN_SIDE,
                boss: Some(map::DODONGO_STAGE),
                keys: 0,
            },
            Self::JabuJabu => Facts {
                label: "Jabu-Jabu's Belly",
                short: "JB",
                door: "Zora's Fountain",
                inside: field::INSIDE_JABU_JABU_BELLY_FROM_ZORA_FOUNTAIN,
                outside: field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY,
                boss: Some(map::BARINADE_STAGE),
                keys: 0,
            },
            Self::ForestTemple => Facts {
                label: "Forest Temple",
                short: "FoT",
                door: "Sacred Forest Meadow",
                inside: map::FOREST_TEMPLE.name(),
                outside: field::OUTSIDE_OF_FOREST_TEMPLE,
                boss: Some(map::PHANTOM_GANON_STAGE),
                keys: 5,
            },
            Self::FireTemple => Facts {
                label: "Fire Temple",
                short: "FiT",
                door: "Death Mountain Crater",
                inside: map::FIRE_TEMPLE.name(),
                outside: field::OUTSIDE_OF_FIRE_TEMPLE,
                boss: Some(map::VOLVAGIA_STAGE),
                keys: 8,
            },
            Self::WaterTemple => Facts {
                label: "Water Temple",
                short: "WaT",
                door: "Lake Hylia",
                inside: field::WATER_TEMPLE_FROM_LAKE_HYLIA,
                outside: field::OUTSIDE_OF_WATER_TEMPLE,
                boss: Some(map::MORPHA_STAGE),
                keys: 4,
            },
            Self::ShadowTemple => Facts {
                label: "Shadow Temple",
                short: "ShT",
                door: "Graveyard",
                inside: field::ENTRANCE,
                outside: field::GRAVE_YARD_SHADOW_TEMPLE_SIDE,
                boss: Some(map::BONGO_BONGO_STAGE),
                keys: 5,
            },
            Self::SpiritTemple => Facts {
                label: "Spirit Temple",
                short: "SpT",
                door: "Desert Colossus",
                inside: field::SPIRIT_TEMPLE_ENTRANCE,
                outside: field::DESERT_COLOSSUS_FROM_SPIRIT_TEMPLE_ENTRANCE,
                boss: Some(map::TWINROVA_STAGE),
                keys: 5,
            },
            Self::BottomOfTheWell => Facts {
                label: "Bottom of the Well",
                short: "BotW",
                door: "Kakariko Village",
                inside: field::WELL_KAKARIKO_SIDE,
                outside: field::KAKARIKO_WELL_SIDE,
                boss: None,
                keys: 2,
            },
            Self::IceCavern => Facts {
                label: "Ice Cavern",
                short: "IC",
                door: "Zora's Fountain",
                inside: field::ICE_CAVERN_FROM_ZORA_FOUNTAIN,
                outside: field::ZORA_FOUNTAIN_FROM_ICE_CAVERN,
                boss: None,
                keys: 0,
            },
            Self::TrainingGround => Facts {
                label: "Gerudo Training Ground",
                short: "GTG",
                door: "Gerudo's Fortress",
                inside: field::GERUDO_TRAINING_GROUND_FROM_GERUDO_FORTRESS,
                outside: field::GERUDO_FORTRESS_FROM_GERUDO_TRAINING_GROUND,
                boss: None,
                keys: 9,
            },
            Self::GanonsCastle => Facts {
                label: "Ganon's Castle",
                short: "GC",
                door: "Ganon's Castle grounds",
                inside: field::ENTRANCE,
                outside: field::GANON_CASTLE_ENTRANCE_FROM_INSIDE,
                boss: Some(map::GANONDORF_STAGE),
                keys: 1,
            },
        }
    }

    /// The dungeon `map` is of: its own, or its boss's room's.
    pub fn holding(map: &str) -> Option<Self> {
        let is = |name: &MapName| name.get() == map;
        (Self::ALL.iter().copied()).find(|d| is(d.name()) || d.boss().is_some_and(is))
    }

    /// Its map as an area: a dungeon's one map has its area to itself, by the
    /// same name.
    pub const fn area(self) -> AreaName {
        AreaName(*self.name().name())
    }

    /// Its name, as the player reads it.
    pub const fn label(self) -> &'static str {
        self.facts().label
    }

    /// The short name randomizer players use.
    pub const fn short(self) -> &'static str {
        self.facts().short
    }

    /// Where its front door stands.
    pub const fn door(self) -> &'static str {
        self.facts().door
    }

    /// Where the front door lands inside.
    pub const fn inside(self) -> &'static Name {
        self.facts().inside
    }

    /// Where the front exit lands outside.
    pub const fn outside(self) -> &'static Name {
        self.facts().outside
    }

    /// Its boss's room, which logic lets either era reach once doors move.
    pub const fn boss(self) -> Option<&'static MapName> {
        self.facts().boss
    }

    /// How many small keys it has, which is how many small-key doors.
    pub const fn keys(self) -> u32 {
        self.facts().keys
    }

    /// Whether its boss's door takes a boss key: one with a boss and small
    /// keys. The three child dungeons have no keys at all.
    pub const fn boss_key(self) -> bool {
        self.keys() > 0 && self.boss().is_some()
    }

    /// Whether it has a map and a compass.
    pub const fn has_map(self) -> bool {
        !matches!(self, Self::TrainingGround | Self::GanonsCastle)
    }
}

/// The dungeons with small keys: how many key modes a new game picks, and
/// how many sets of copies the deal makes. [`crate::keys::DUNGEONS`] lists
/// them in the order that numbers their copies.
pub const KEYED: usize = {
    let mut n = 0;
    let mut i = 0;
    while i < Dungeon::ALL.len() {
        if Dungeon::ALL[i].keys() > 0 {
            n += 1;
        }
        i += 1;
    }
    n
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Saved seeds hold the ids, and a save's door flags are numbered by the
    /// order.
    #[test]
    fn the_ids_and_their_order_hold() {
        assert_eq!(
            Dungeon::ALL.iter().map(|d| d.word()).collect::<Vec<_>>(),
            [
                "deku-tree",
                "dodongos-cavern",
                "jabu-jabu",
                "forest-temple",
                "fire-temple",
                "water-temple",
                "shadow-temple",
                "spirit-temple",
                "bottom-of-the-well",
                "ice-cavern",
                "gerudo-training-ground",
                "ganons-castle",
            ]
        );
    }
}
