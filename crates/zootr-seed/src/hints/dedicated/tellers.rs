//! Who tells each dedicated hint: one thing Link walks up to and hears, or
//! two that say the same (Zelda and the soldier, the diary in each age),
//! however many items it names. See
//! `docs/superpowers/specs/2026-12-28-every-hint-on-the-tracker-design.md`.

use oot_api::{Check, Placement};

use self::Stand::{Ours, Placed};
use crate::castle_sheik;
use crate::known::{AreaName, MapName, area, map};

/// One teller. Its name is the key of its read Bool ([`super::super::read_flag`])
/// and of the seed's history, so it never changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Teller {
    pub name: &'static str,
    /// What the player calls it.
    pub title: &'static str,
    /// Where it's told from, with the area each is in: the diary is in both
    /// ages' maps, and Zelda's hint passes to the soldier.
    pub stands: &'static [(&'static AreaName, Stand)],
}

/// Where a teller stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stand {
    /// One the game places, by its hash.
    Placed(u64),
    /// One the seed adds to a map, at x, y (up), z.
    Ours(&'static MapName, [f32; 3]),
}

macro_rules! tellers {
    ($($(#[$doc:meta])* $id:ident = $name:literal, $title:literal,
        [$($area:ident $stand:expr),*];)*) => {
        $($(#[$doc])* pub const $id: Teller = Teller {
            name: $name,
            title: $title,
            stands: &[$((area::$area, $stand)),*],
        };)*
        impl Teller {
            /// Every teller.
            pub const ALL: &[Teller] = &[$($id),*];
        }
    };
}

tellers! {
    /// Both ages' diaries.
    DIARY = "dampes-diary", "Dampé's diary",
        [
            GRAVEYARD Placed(Placement::GraveyardDampeDiaryChild.hash()),
            GRAVEYARD Placed(Placement::GraveyardDampeDiaryAdult.hash())
        ];
    TEN_TOKENS = "tokens-10", "Cursed son (10 tokens)",
        [
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild5Child.hash()),
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild5Adult.hash())
        ];
    TWENTY_TOKENS = "tokens-20", "Cursed son (20 tokens)",
        [
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild4Child.hash()),
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild4Adult.hash())
        ];
    THIRTY_TOKENS = "tokens-30", "Cursed son (30 tokens)",
        [
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild3Child.hash()),
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild3Adult.hash())
        ];
    FORTY_TOKENS = "tokens-40", "Cursed son (40 tokens)",
        [
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild2Child.hash()),
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild2Adult.hash())
        ];
    FIFTY_TOKENS = "tokens-50", "Cursed son (50 tokens)",
        [
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild1Child.hash()),
            KAKARIKO_VILLAGE Placed(Placement::KakSkullChild1Adult.hash())
        ];
    HUNDRED_TOKENS = "tokens-100", "Cursed rich man (100 tokens)",
        [
            KAKARIKO_VILLAGE Placed(Placement::KakSkullDadChild.hash()),
            KAKARIKO_VILLAGE Placed(Placement::KakSkullDadAdult.hash())
        ];
    ALTAR_CHILD = "altar-child", "Temple of Time altar (child)",
        [MARKET Placed(Check::MarketToTChildSign.hash())];
    ALTAR_ADULT = "altar-adult", "Temple of Time altar (adult)",
        [MARKET Placed(Check::MarketToTAdultSign.hash())];
    SHEIK = "castle-sheik", "Sheik in Ganon's Castle",
        [INSIDE_GANON_CASTLE Ours(map::INSIDE_GANON_CASTLE, castle_sheik::AT)];
    /// Zelda, then the wounded soldier once she has fled.
    OCARINA = "ocarina-of-time", "Zelda and the wounded soldier",
        [
            HYRULE_CASTLE Placed(Placement::HCZelda.hash()),
            MARKET Placed(Placement::MarketDyingGuard.hash())
        ];
    MIDO = "mido", "Mido",
        [KOKIRI_FOREST Placed(Placement::KFMidoChild.hash())];
    BIGGORON = "biggoron", "Biggoron",
        [DEATH_MOUNTAIN_TRAIL Placed(Placement::DMTBiggoronHimself.hash())];
    MASK_SHOP = "mask-shop", "Mask Shop board",
        [MARKET Placed(Check::MarketNearCastleSign.hash())];
    STONE_BIRD = "stone-bird", "Hyrule Castle stone bird",
        [HYRULE_CASTLE Placed(Placement::HCStoneBird.hash())];
    FOREST_TRIAL = "trial-forest", "Forest Trial's bars",
        [INSIDE_GANON_CASTLE Placed(Placement::GanonsCastleForestTrialDoor.hash())];
    FIRE_TRIAL = "trial-fire", "Fire Trial's bars",
        [INSIDE_GANON_CASTLE Placed(Placement::GanonsCastleFireTrialDoor.hash())];
    WATER_TRIAL = "trial-water", "Water Trial's bars",
        [INSIDE_GANON_CASTLE Placed(Placement::GanonsCastleWaterTrialDoor.hash())];
    SPIRIT_TRIAL = "trial-spirit", "Spirit Trial's bars",
        [INSIDE_GANON_CASTLE Placed(Placement::GanonsCastleSpiritTrialDoor.hash())];
    SHADOW_TRIAL = "trial-shadow", "Shadow Trial's bars",
        [INSIDE_GANON_CASTLE Placed(Placement::GanonsCastleShadowTrialDoor.hash())];
    LIGHT_TRIAL = "trial-light", "Light Trial's bars",
        [INSIDE_GANON_CASTLE Placed(Placement::GanonsCastleLightTrialDoor.hash())];
    FOREST_DOOR = "boss-door-forest", "Forest Temple's boss door",
        [FOREST_TEMPLE Placed(Placement::ForestTempleBossDoorLock.hash())];
    FIRE_DOOR = "boss-door-fire", "Fire Temple's boss door",
        [FIRE_TEMPLE Placed(Placement::FireTempleBossDoorLock.hash())];
    WATER_DOOR = "boss-door-water", "Water Temple's boss door",
        [WATER_TEMPLE Placed(Placement::WaterTempleBossDoorLock.hash())];
    SHADOW_DOOR = "boss-door-shadow", "Shadow Temple's boss door",
        [SHADOW_TEMPLE Placed(Placement::ShadowTempleBossDoorLock.hash())];
    SPIRIT_DOOR = "boss-door-spirit", "Spirit Temple's boss door",
        [SPIRIT_TEMPLE Placed(Placement::SpiritTempleBossDoorLock.hash())];
    CASTLE_DOOR = "boss-door-castle", "Ganon's Castle's boss door",
        [INSIDE_GANON_CASTLE Placed(Placement::GanonsCastleBossDoorLock.hash())];
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::SPECS;
    use super::*;

    /// Each teller tells some line, and no two share a name or a title.
    #[test]
    fn each_teller_is_its_own_and_tells_a_line() {
        let by = || SPECS.iter().flat_map(|s| s.lines).map(|l| l.by);
        let set =
            |of: fn(&Teller) -> &'static str| Teller::ALL.iter().map(of).collect::<BTreeSet<_>>();
        assert_eq!(set(|t| t.name), by().map(|t| t.name).collect());
        assert_eq!(set(|t| t.name).len(), Teller::ALL.len());
        assert_eq!(set(|t| t.title).len(), Teller::ALL.len());
        assert_eq!(Teller::ALL.len(), 27);
    }
}
