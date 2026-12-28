//! The overworld's lockable buildings (locked overworld doors spec): each
//! one's key, its doors by placement, and the rule word that asks for it.

use oot_api::{Holds, Placement};

use crate::checks::copy_hash;
use crate::joined::alone;
use crate::known::ItemName;
use crate::known::ours::name;
use crate::vocab::Item;

/// What a door the game keeps shut asks.
pub const NEVER: &str = "never";

/// One building and its key.
pub struct Building {
    /// Its key, as the rules and a starting inventory call it.
    pub item: Item,
    /// Its key's actor.
    pub actor: &'static ItemName,
    /// Its key, as the item list calls it.
    pub english: &'static str,
    /// What its key's get says it unlocks.
    pub unlocks: &'static str,
    /// Its doors that open from outside, in the child's map, the adult's
    /// and the burned village's.
    pub doors: &'static [Placement],
    /// Its doors the game never opens from outside.
    pub shut: &'static [Placement],
    /// Its doors our own edits hang, by hash: the game has none of them.
    pub added: &'static [u64],
}

/// How many buildings a key opens.
pub const COUNT: usize = BUILDINGS.len();

/// Each building a key opens, in the order the tracker lists them.
pub const BUILDINGS: [Building; 29] = [
    Building {
        item: Item::GuardHouseKey,
        actor: name::KEY_GUARD_HOUSE,
        english: "Guard House Key",
        unlocks: "the Guard House in the Market",
        doors: &[
            Placement::MarketGuardHouseChildDoor,
            Placement::MarketGuardHouseAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::MarketBazaarKey,
        actor: name::KEY_MARKET_BAZAAR,
        english: "Market Bazaar Key",
        unlocks: "the Market's Bazaar",
        doors: &[Placement::MarketBazaarDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::MarketPotionShopKey,
        actor: name::KEY_MARKET_POTION_SHOP,
        english: "Market Potion Shop Key",
        unlocks: "the Market's Potion Shop",
        doors: &[Placement::MarketPotionShopDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::MaskShopKey,
        actor: name::KEY_MASK_SHOP,
        english: "Mask Shop Key",
        unlocks: "the Happy Mask Shop in the Market",
        doors: &[Placement::MarketMaskShopDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::MarketShootingGalleryKey,
        actor: name::KEY_MARKET_SHOOTING,
        english: "Market Shooting Gallery Key",
        unlocks: "the Market's Shooting Gallery",
        doors: &[Placement::MarketShootingGalleryDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::BombchuBowlingKey,
        actor: name::KEY_BOWLING,
        english: "Bombchu Bowling Key",
        unlocks: "the Bombchu Bowling Alley in the Market",
        doors: &[Placement::MarketBombchuBowlingDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::TreasureChestGameKey,
        actor: name::KEY_TREASURE_GAME,
        english: "Treasure Chest Game Key",
        unlocks: "the Treasure Chest Game in the Market",
        doors: &[Placement::MarketTreasureChestGameDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::BombchuShopKey,
        actor: name::KEY_BOMBCHU_SHOP,
        english: "Bombchu Shop Key",
        unlocks: "the Bombchu Shop in the Market",
        doors: &[Placement::MarketBombchuShopDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::RichardsHouseKey,
        actor: name::KEY_RICHARDS_HOUSE,
        english: "Richard's House Key",
        unlocks: "Richard's house in the Market",
        doors: &[Placement::MarketRichardsHouseDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::AlleyHouseKey,
        actor: name::KEY_ALLEY_HOUSE,
        english: "Alley House Key",
        unlocks: "the house in the Market's alley",
        doors: &[Placement::MarketAlleyHouseDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::KakarikoBazaarKey,
        actor: name::KEY_KAKARIKO_BAZAAR,
        english: "Kakariko Bazaar Key",
        unlocks: "Kakariko Village's Bazaar",
        doors: &[
            Placement::KakBazaarAdultDoor,
            Placement::KakBazaarBurnedDoor,
        ],
        shut: &[Placement::KakBazaarChildDoor],
        added: &[],
    },
    Building {
        item: Item::KakarikoPotionShopKey,
        actor: name::KEY_KAKARIKO_POTION_SHOP,
        english: "Kakariko Potion Shop Key",
        unlocks: "both doors of Kakariko Village's Potion Shop",
        doors: &[
            Placement::KakPotionShopFrontAdultDoor,
            Placement::KakPotionShopFrontBurnedDoor,
            Placement::KakPotionShopBackChildDoor,
            Placement::KakPotionShopBackAdultDoor,
            Placement::KakPotionShopBackBurnedDoor,
        ],
        shut: &[Placement::KakPotionShopFrontChildDoor],
        added: &[],
    },
    Building {
        item: Item::BossHouseKey,
        actor: name::KEY_BOSS_HOUSE,
        english: "Boss House Key",
        unlocks: "the carpenters' boss's house in Kakariko Village",
        doors: &[
            Placement::KakBossHouseChildDoor,
            Placement::KakBossHouseAdultDoor,
            Placement::KakBossHouseBurnedDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::GrannysPotionShopKey,
        actor: name::KEY_GRANNYS_SHOP,
        english: "Granny's Potion Shop Key",
        unlocks: "Granny's Potion Shop in Kakariko Village",
        doors: &[
            Placement::KakGrannysPotionShopAdultDoor,
            Placement::KakGrannysPotionShopBurnedDoor,
        ],
        shut: &[Placement::KakGrannysPotionShopChildDoor],
        added: &[],
    },
    Building {
        item: Item::SkulltulaHouseKey,
        actor: name::KEY_SKULLTULA_HOUSE,
        english: "Skulltula House Key",
        unlocks: "the House of Skulltula in Kakariko Village",
        doors: &[
            Placement::KakSkulltulaHouseChildDoor,
            Placement::KakSkulltulaHouseAdultDoor,
            Placement::KakSkulltulaHouseBurnedDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::ImpasHouseKey,
        actor: name::KEY_IMPAS_HOUSE,
        english: "Impa's House Key",
        unlocks: "Impa's house in Kakariko Village",
        doors: &[
            Placement::KakImpasHouseChildDoor,
            Placement::KakImpasHouseAdultDoor,
            Placement::KakImpasHouseBurnedDoor,
        ],
        shut: &[],
        added: &ADDED,
    },
    Building {
        item: Item::WindmillKey,
        actor: name::KEY_WINDMILL,
        english: "Windmill Key",
        unlocks: "the windmill in Kakariko Village",
        doors: &[
            Placement::KakWindmillChildDoor,
            Placement::KakWindmillAdultDoor,
            Placement::KakWindmillBurnedDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::KakarikoShootingGalleryKey,
        actor: name::KEY_KAKARIKO_SHOOTING,
        english: "Kakariko Shooting Gallery Key",
        unlocks: "Kakariko Village's Shooting Gallery",
        doors: &[
            Placement::KakShootingGalleryAdultDoor,
            Placement::KakShootingGalleryBurnedDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::DampesHutKey,
        actor: name::KEY_DAMPES_HUT,
        english: "Dampe's Hut Key",
        unlocks: "Dampe's hut in the Graveyard",
        doors: &[
            Placement::GraveyardDampesHutChildDoor,
            Placement::GraveyardDampesHutAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::TalonsHouseKey,
        actor: name::KEY_TALONS_HOUSE,
        english: "Talon's House Key",
        unlocks: "Talon's house at Lon Lon Ranch",
        doors: &[
            Placement::LLRTalonsHouseChildDoor,
            Placement::LLRTalonsHouseAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::StablesKey,
        actor: name::KEY_STABLES,
        english: "Stables Key",
        unlocks: "the stables at Lon Lon Ranch",
        doors: &[
            Placement::LLRStablesChildDoor,
            Placement::LLRStablesAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::HyliaLabKey,
        actor: name::KEY_HYLIA_LAB,
        english: "Hylia Lab Key",
        unlocks: "the Lakeside Laboratory at Lake Hylia",
        doors: &[Placement::LHLabChildDoor, Placement::LHLabAdultDoor],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::FishingHoleKey,
        actor: name::KEY_FISHING_HOLE,
        english: "Fishing Hole Key",
        unlocks: "the Fishing Hole at Lake Hylia",
        doors: &[
            Placement::LHFishingHoleChildDoor,
            Placement::LHFishingHoleAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::LinksHouseKey,
        actor: name::KEY_LINKS_HOUSE,
        english: "Link's House Key",
        unlocks: "Link's house in Kokiri Forest",
        doors: &[
            Placement::KFLinksHouseChildDoor,
            Placement::KFLinksHouseAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::MidosHouseKey,
        actor: name::KEY_MIDOS_HOUSE,
        english: "Mido's House Key",
        unlocks: "Mido's house in Kokiri Forest",
        doors: &[
            Placement::KFMidosHouseChildDoor,
            Placement::KFMidosHouseAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::KokiriShopKey,
        actor: name::KEY_KOKIRI_SHOP,
        english: "Kokiri Shop Key",
        unlocks: "the shop in Kokiri Forest",
        doors: &[
            Placement::KFKokiriShopChildDoor,
            Placement::KFKokiriShopAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::SariasHouseKey,
        actor: name::KEY_SARIAS_HOUSE,
        english: "Saria's House Key",
        unlocks: "Saria's house in Kokiri Forest",
        doors: &[
            Placement::KFSariasHouseChildDoor,
            Placement::KFSariasHouseAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::KnowItAllBrothersHouseKey,
        actor: name::KEY_KNOW_IT_ALL_HOUSE,
        english: "Know-It-All Brothers' House Key",
        unlocks: "the Know-It-All Brothers' house in Kokiri Forest",
        doors: &[
            Placement::KFKnowItAllBrothersHouseChildDoor,
            Placement::KFKnowItAllBrothersHouseAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
    Building {
        item: Item::TwinsHouseKey,
        actor: name::KEY_TWINS_HOUSE,
        english: "Twins' House Key",
        unlocks: "the Twins' house in Kokiri Forest",
        doors: &[
            Placement::KFTwinsHouseChildDoor,
            Placement::KFTwinsHouseAdultDoor,
        ],
        shut: &[],
        added: &[],
    },
];

/// Each key's actor, in [`BUILDINGS`]' order.
pub const ACTORS: [&ItemName; COUNT] = {
    let mut actors = [BUILDINGS[0].actor; COUNT];
    let mut i = 0;
    while i < COUNT {
        actors[i] = BUILDINGS[i].actor;
        i += 1;
    }
    actors
};

/// [`ACTORS`] as each key's only tier.
pub static TIERS: [[&ItemName; 1]; COUNT] = alone(ACTORS);

/// Impa's house in the child's village, the adult's and the burned one.
pub const HOUSES: [Placement; 3] = [
    Placement::KakImpasHouseChild,
    Placement::KakImpasHouseAdult,
    Placement::KakImpasHouseBurned,
];

/// The two doors our edits hang in the front of each of [`HOUSES`], by hash.
pub const ADDED: [u64; HOUSES.len() * 2] = {
    let mut added = [0; HOUSES.len() * 2];
    let mut i = 0;
    while i < added.len() {
        added[i] = copy_hash(HOUSES[i / 2].hash(), 1 + i % 2);
        i += 1;
    }
    added
};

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

    /// Each door its key opens, by hash.
    pub fn opens(&self) -> impl Iterator<Item = u64> {
        let doors = self.doors.iter().map(|d| d.hash());
        doors.chain(self.added.iter().copied())
    }

    fn slug(&self) -> &str {
        self.item.word().trim_end_matches("-key")
    }
}

/// The building `item` is the key of.
pub fn opened_by(item: &ItemName) -> Option<&'static Building> {
    BUILDINGS.iter().find(|b| b.actor == item)
}

/// What the item list calls the building's key `item`.
pub fn english(item: &ItemName) -> Option<&'static str> {
    opened_by(item).map(|b| b.english)
}

/// Whether `item` is a building's key.
pub fn is_key(item: &ItemName) -> bool {
    opened_by(item).is_some()
}

/// The building the door placed as `hash` opens into, if a key locks it.
pub fn building_of(hash: u64) -> Option<&'static Building> {
    BUILDINGS.iter().find(|b| b.opens().any(|d| d == hash))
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
        .find(|b| b.shut.holds(hash))
        .or_else(|| building_of(hash))
        .map(Building::region)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn no_door_has_two_keys_and_no_two_keys_share_a_name() {
        let doors =
            || (BUILDINGS.iter()).flat_map(|b| b.opens().chain(b.shut.iter().map(|d| d.hash())));
        assert_eq!(doors().collect::<BTreeSet<_>>().len(), doors().count());
        let names: BTreeSet<&str> = (BUILDINGS.iter())
            .flat_map(|b| [b.item.word(), b.actor.get(), b.english])
            .collect();
        assert_eq!(names.len(), 3 * COUNT);
        assert!(BUILDINGS.iter().all(|b| b.item.word().ends_with("-key")));
    }

    #[test]
    fn the_rules_ask_for_the_key_each_building_makes() {
        for b in &BUILDINGS {
            assert_eq!(b.item.held(), Some(b.actor), "{}", b.item);
        }
    }
}
