//! The overworld's lockable buildings (locked overworld doors spec): each
//! one's key, its doors by placement, and the rule word that asks for it.

use oot_api::{Holds, Placement, placement};

use super::front::ADDED;

/// What a door the game keeps shut asks.
pub const NEVER: &str = "never";

/// One building and its key.
pub struct Building {
    /// Its key, as the rules and a starting inventory call it.
    pub item: &'static str,
    /// Its key's actor.
    pub actor: &'static str,
    /// Its key, as the item list calls it.
    pub english: &'static str,
    /// What its key's get says it unlocks.
    pub unlocks: &'static str,
    /// Its doors that open from outside, in the child's map, the adult's
    /// and the burned village's.
    pub doors: &'static [Placement],
    /// Its doors the game never opens from outside.
    pub shut: &'static [Placement],
}

/// How many buildings a key opens.
pub const COUNT: usize = BUILDINGS.len();

/// Each building a key opens, in the order the tracker lists them.
pub const BUILDINGS: [Building; 23] = [
    Building {
        item: "guard-house-key",
        actor: "Item_Rando_KeyGuardHouse",
        english: "Guard House Key",
        unlocks: "the Guard House in the Market",
        doors: &[
            placement!(15490452738403473217),
            placement!(1882832869998369268),
        ],
        shut: &[],
    },
    Building {
        item: "market-bazaar-key",
        actor: "Item_Rando_KeyMarketBazaar",
        english: "Market Bazaar Key",
        unlocks: "the Market's Bazaar",
        doors: &[placement!(13166399988045242212)],
        shut: &[],
    },
    Building {
        item: "market-potion-shop-key",
        actor: "Item_Rando_KeyMarketPotionShop",
        english: "Market Potion Shop Key",
        unlocks: "the Market's Potion Shop",
        doors: &[placement!(14795834082491597634)],
        shut: &[],
    },
    Building {
        item: "mask-shop-key",
        actor: "Item_Rando_KeyMaskShop",
        english: "Mask Shop Key",
        unlocks: "the Happy Mask Shop in the Market",
        doors: &[placement!(7717548724286622806)],
        shut: &[],
    },
    Building {
        item: "market-shooting-gallery-key",
        actor: "Item_Rando_KeyMarketShooting",
        english: "Market Shooting Gallery Key",
        unlocks: "the Market's Shooting Gallery",
        doors: &[placement!(13783883641012533692)],
        shut: &[],
    },
    Building {
        item: "bombchu-bowling-key",
        actor: "Item_Rando_KeyBowling",
        english: "Bombchu Bowling Key",
        unlocks: "the Bombchu Bowling Alley in the Market",
        doors: &[placement!(12350508777170717537)],
        shut: &[],
    },
    Building {
        item: "treasure-chest-game-key",
        actor: "Item_Rando_KeyTreasureGame",
        english: "Treasure Chest Game Key",
        unlocks: "the Treasure Chest Game in the Market",
        doors: &[placement!(5239279566927705040)],
        shut: &[],
    },
    Building {
        item: "bombchu-shop-key",
        actor: "Item_Rando_KeyBombchuShop",
        english: "Bombchu Shop Key",
        unlocks: "the Bombchu Shop in the Market",
        doors: &[placement!(11413564108633658524)],
        shut: &[],
    },
    Building {
        item: "richards-house-key",
        actor: "Item_Rando_KeyRichardsHouse",
        english: "Richard's House Key",
        unlocks: "Richard's house in the Market",
        doors: &[placement!(5792628194913122535)],
        shut: &[],
    },
    Building {
        item: "alley-house-key",
        actor: "Item_Rando_KeyAlleyHouse",
        english: "Alley House Key",
        unlocks: "the house in the Market's alley",
        doors: &[placement!(12072649224213006102)],
        shut: &[],
    },
    Building {
        item: "kakariko-bazaar-key",
        actor: "Item_Rando_KeyKakarikoBazaar",
        english: "Kakariko Bazaar Key",
        unlocks: "Kakariko Village's Bazaar",
        doors: &[
            placement!(15388618263993701147),
            placement!(10206149801951026065),
        ],
        shut: &[placement!(17873035802777356499)],
    },
    Building {
        item: "kakariko-potion-shop-key",
        actor: "Item_Rando_KeyKakarikoPotionShop",
        english: "Kakariko Potion Shop Key",
        unlocks: "both doors of Kakariko Village's Potion Shop",
        doors: &[
            placement!(9304190870085698195),
            placement!(15067651258950648605),
            placement!(16589676505038764208),
            placement!(16554324003690435174),
            placement!(18348264464574687771),
        ],
        shut: &[placement!(9389460458534039023)],
    },
    Building {
        item: "boss-house-key",
        actor: "Item_Rando_KeyBossHouse",
        english: "Boss House Key",
        unlocks: "the carpenters' boss's house in Kakariko Village",
        doors: &[
            placement!(4876542645989162643),
            placement!(9904901989585502933),
            placement!(15606301344169339184),
        ],
        shut: &[],
    },
    Building {
        item: "grannys-potion-shop-key",
        actor: "Item_Rando_KeyGrannysShop",
        english: "Granny's Potion Shop Key",
        unlocks: "Granny's Potion Shop in Kakariko Village",
        doors: &[
            placement!(7339549410994177427),
            placement!(10745550577785850128),
        ],
        shut: &[placement!(10510631310269180717)],
    },
    Building {
        item: "skulltula-house-key",
        actor: "Item_Rando_KeySkulltulaHouse",
        english: "Skulltula House Key",
        unlocks: "the House of Skulltula in Kakariko Village",
        doors: &[
            placement!(15600124998750444789),
            placement!(12646186957229111596),
            placement!(11365158358108106222),
        ],
        shut: &[],
    },
    Building {
        item: "impas-house-key",
        actor: "Item_Rando_KeyImpasHouse",
        english: "Impa's House Key",
        unlocks: "Impa's house in Kakariko Village",
        doors: &[
            placement!(4694277890769290727),
            placement!(8680106521238926893),
            placement!(3086577218529109228),
            ADDED[0],
            ADDED[1],
            ADDED[2],
            ADDED[3],
            ADDED[4],
            ADDED[5],
        ],
        shut: &[],
    },
    Building {
        item: "windmill-key",
        actor: "Item_Rando_KeyWindmill",
        english: "Windmill Key",
        unlocks: "the windmill in Kakariko Village",
        doors: &[
            placement!(3511672705705312320),
            placement!(4244372614631232654),
            placement!(6163060769433549453),
        ],
        shut: &[],
    },
    Building {
        item: "kakariko-shooting-gallery-key",
        actor: "Item_Rando_KeyKakarikoShooting",
        english: "Kakariko Shooting Gallery Key",
        unlocks: "Kakariko Village's Shooting Gallery",
        doors: &[
            placement!(16968247465955193211),
            placement!(17870037026875012793),
        ],
        shut: &[],
    },
    Building {
        item: "dampes-hut-key",
        actor: "Item_Rando_KeyDampesHut",
        english: "Dampe's Hut Key",
        unlocks: "Dampe's hut in the Graveyard",
        doors: &[
            placement!(11317197928420415449),
            placement!(9857402180820067604),
        ],
        shut: &[],
    },
    Building {
        item: "talons-house-key",
        actor: "Item_Rando_KeyTalonsHouse",
        english: "Talon's House Key",
        unlocks: "Talon's house at Lon Lon Ranch",
        doors: &[
            placement!(10580442381152463545),
            placement!(16529011223855641236),
        ],
        shut: &[],
    },
    Building {
        item: "stables-key",
        actor: "Item_Rando_KeyStables",
        english: "Stables Key",
        unlocks: "the stables at Lon Lon Ranch",
        doors: &[
            placement!(14704251398830332330),
            placement!(6481219552606739363),
        ],
        shut: &[],
    },
    Building {
        item: "hylia-lab-key",
        actor: "Item_Rando_KeyHyliaLab",
        english: "Hylia Lab Key",
        unlocks: "the Lakeside Laboratory at Lake Hylia",
        doors: &[
            placement!(7661594740425128573),
            placement!(15284459180299991776),
        ],
        shut: &[],
    },
    Building {
        item: "fishing-hole-key",
        actor: "Item_Rando_KeyFishingHole",
        english: "Fishing Hole Key",
        unlocks: "the Fishing Hole at Lake Hylia",
        doors: &[
            placement!(10454826140585612685),
            placement!(15341868844277447527),
        ],
        shut: &[],
    },
];

impl Building {
    /// Its key in a sentence: "the Windmill Key", but "Impa's House Key".
    pub fn called(&self) -> String {
        let named = (self.english.split(' ').next()).is_some_and(|w| w.ends_with("'s"));
        let the = if named { "" } else { "the " };
        format!("{the}{}", self.english)
    }

    /// The rule word its doors ask: its key, or nothing with the doors
    /// unlocked.
    pub fn word(&self) -> String {
        format!("door-{}", self.slug())
    }

    /// The region its inside is, in each of its maps: what a hand rule for
    /// something in it names.
    pub fn region(&self) -> String {
        format!("inside-{}", self.slug())
    }

    fn slug(&self) -> &str {
        self.item.trim_end_matches("-key")
    }
}

/// The building the door placed as `hash` opens into, if a key locks it.
pub fn building_of(hash: u64) -> Option<&'static Building> {
    BUILDINGS.iter().find(|b| b.doors.holds(hash))
}

/// What getting in from outside through the door placed as `hash` asks, if
/// it's a building's: its key's word, or [`NEVER`] where the game keeps it
/// shut.
pub fn need(hash: u64) -> Option<String> {
    if BUILDINGS.iter().any(|b| b.shut.holds(hash)) {
        return Some(NEVER.to_owned());
    }
    building_of(hash).map(Building::word)
}

/// The region inside the door placed as `hash`, if it's a building's.
pub fn inside(hash: u64) -> Option<String> {
    (BUILDINGS.iter())
        .find(|b| b.doors.holds(hash) || b.shut.holds(hash))
        .map(Building::region)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn no_door_has_two_keys_and_no_two_keys_share_a_name() {
        let doors = || {
            (BUILDINGS.iter())
                .flat_map(|b| b.doors.iter().chain(b.shut))
                .map(|d| d.hash)
        };
        assert_eq!(doors().collect::<BTreeSet<_>>().len(), doors().count());
        let names: BTreeSet<&str> = (BUILDINGS.iter())
            .flat_map(|b| [b.item, b.actor, b.english])
            .collect();
        assert_eq!(names.len(), 3 * COUNT);
        assert!(BUILDINGS.iter().all(|b| b.item.ends_with("-key")));
    }
}
