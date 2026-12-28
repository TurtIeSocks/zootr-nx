//! The Kokiri and the Hylians, one soul each, by what stands there while
//! it's missing.

use oot_api::Placement;

use super::Term::{Off, On};
use super::crowds::Crowd;
use super::people::{SECOND, STONE};
use super::{Spot, Stand};
use crate::known::ours::name;
use crate::known::{ActorName, ItemName, actor, flag};

/// In the forest's way out, then beside it once Link is let by.
const EXIT_KOKIRI: Stand = Stand::Stone(&[
    Spot::first(&[&[On(flag::KOKIRI_FOREST_NPC_KOKIRI_007_CHILD_BLOCKER_00)]]),
    Spot::second(&[&[Off(flag::KOKIRI_FOREST_NPC_KOKIRI_007_CHILD_BLOCKER_00)]]),
]);

/// Indoors until the Forest Temple is done.
pub(super) const FOREST_FREED: Stand = Stand::Stone(&[
    Spot::first(&[&[On(flag::SAGE_OF_FOREST_IS_AFTER_STEP08_EXP)]]),
    Spot::second(&[&[Off(flag::SAGE_OF_FOREST_IS_AFTER_STEP08_EXP)]]),
]);

pub(super) const TOWNSFOLK: [Crowd; 53] = [
    (
        name::SOUL_WEEDING_KOKIRI,
        STONE,
        &[Placement::KFKokiri5Child],
    ),
    (
        name::SOUL_WEEDING_KOKIRI,
        FOREST_FREED,
        &[Placement::KFKokiri5Adult],
    ),
    (
        name::SOUL_SWORD_TEACHER,
        STONE,
        &[
            Placement::KFKokiri6Child,
            Placement::KFKokiri6AdultEarly,
            Placement::KFKokiri6Adult,
        ],
    ),
    (
        name::SOUL_EXIT_GUARD,
        EXIT_KOKIRI,
        &[Placement::KFKokiriAtExit],
    ),
    (name::SOUL_EXIT_GUARD, SECOND, &[Placement::KFKokiri7Adult]),
    (
        name::SOUL_ROCK_CIRCLE_KOKIRI,
        STONE,
        &[Placement::KFKokiri8Child, Placement::KFKokiri8Adult],
    ),
    (
        name::SOUL_RUPEE_SINGER,
        STONE,
        &[Placement::KFKokiri9Child, Placement::KFKokiri9Adult],
    ),
    (name::SOUL_SHIELD_FAN, STONE, &[Placement::KFKokiri10Child]),
    (name::SOUL_SHIELD_FAN, SECOND, &[Placement::KFKokiri10Adult]),
    (
        name::SOUL_SHOP_ROOF_KOKIRI,
        STONE,
        &[Placement::KFKokiri11Child],
    ),
    // She stands where she did.
    (
        name::SOUL_SHOP_ROOF_KOKIRI,
        Stand::Away,
        &[Placement::KFKokiri11ChildAfterGohma],
    ),
    (
        name::SOUL_SHOP_ROOF_KOKIRI,
        FOREST_FREED,
        &[Placement::KFKokiri11Adult],
    ),
    (name::SOUL_FAIRY_FAN, STONE, &[Placement::KFKokiri12Child]),
    (
        name::SOUL_FAIRY_FAN,
        FOREST_FREED,
        &[Placement::KFKokiri12Adult],
    ),
    (
        name::SOUL_TRAINING_GROUND_KOKIRI,
        STONE,
        &[Placement::KFKokiri13Child],
    ),
    (
        name::SOUL_TRAINING_GROUND_KOKIRI,
        FOREST_FREED,
        &[Placement::KFKokiri13Adult],
    ),
    (
        name::SOUL_DRAINPIPE_MANS_FRIEND,
        STONE,
        &[Placement::KakHylian2Adult, Placement::KakHylian2Burned],
    ),
    (
        name::SOUL_DRAINPIPE_MANS_FRIEND,
        SECOND,
        &[Placement::MarketHylian2],
    ),
    (
        name::SOUL_DRAINPIPE_MAN,
        STONE,
        &[Placement::KakHylian3Adult, Placement::KakHylian3Burned],
    ),
    (
        name::SOUL_DRAINPIPE_MAN,
        SECOND,
        &[Placement::MarketHylian3],
    ),
    (name::SOUL_CASTLE_GAZER, STONE, &[Placement::MarketHylian4]),
    (
        name::SOUL_OLD_STORYTELLER,
        STONE,
        &[Placement::KakHylian5Adult, Placement::KakHylian5Burned],
    ),
    (
        name::SOUL_SHOUTING_MAN,
        STONE,
        &[
            Placement::MarketHylian6,
            Placement::KakHylian6Adult,
            Placement::KakHylian6Burned,
        ],
    ),
    (
        name::SOUL_BEARDED_GUY,
        STONE,
        &[
            Placement::MarketHylian7,
            Placement::KakHylian7Adult,
            Placement::KakHylian7Burned,
        ],
    ),
    (name::SOUL_TOWN_GUIDE, STONE, &[Placement::MarketHylian11]),
    (
        name::SOUL_WINDOW_SHOPPER,
        STONE,
        &[Placement::MarketHylian31],
    ),
    (name::SOUL_BIG_SPENDER, STONE, &[Placement::MarketHylian32]),
    (
        name::SOUL_CAREFUL_SHOPPER,
        STONE,
        &[Placement::MarketHylian33],
    ),
    (name::SOUL_SALE_SEEKER, SECOND, &[Placement::MarketHylian34]),
    (
        name::SOUL_FINE_GOODS_SELLER,
        SECOND,
        &[Placement::MarketHylian35],
    ),
    (
        name::SOUL_CHEAP_GOODS_SELLER,
        STONE,
        &[Placement::MarketHylian36],
    ),
    (name::SOUL_DELIVERY_MAN, STONE, &[Placement::MarketHylian37]),
    (
        name::SOUL_RESTOCKING_RUNNER,
        STONE,
        &[Placement::MarketHylian38],
    ),
    (name::SOUL_OVERFED_MAN, STONE, &[Placement::MarketHylian39]),
    (
        name::SOUL_DAMSEL_SEEKER,
        SECOND,
        &[Placement::MarketHylian40],
    ),
    (
        name::SOUL_RETIRED_SOLDIER,
        STONE,
        &[Placement::MarketHylian41],
    ),
    // He comes and goes with each mask sold.
    (
        name::SOUL_MASK_LOVER,
        Stand::Away,
        &[Placement::MarketMaskLover],
    ),
    (name::SOUL_DOG_LOVER, STONE, &[Placement::MarketHylian43]),
    (name::SOUL_TOWN_GOSSIP, STONE, &[Placement::MarketHylian54]),
    (
        name::SOUL_HURRIED_HYLIAN,
        STONE,
        &[Placement::MarketHylian55],
    ),
    (name::SOUL_SALE_GRABBER, STONE, &[Placement::MarketHylian56]),
    (
        name::SOUL_STANDOFFISH_HYLIAN,
        STONE,
        &[Placement::MarketHylian57],
    ),
    (name::SOUL_HAGGLER, STONE, &[Placement::MarketHylian58]),
    (
        name::SOUL_UNDECIDED_SHOPPER,
        STONE,
        &[Placement::MarketHylian59],
    ),
    (
        name::SOUL_PICKY_SHOPPER,
        STONE,
        &[Placement::MarketHylian60],
    ),
    (
        name::SOUL_OVERWHELMED_SHOPPER,
        STONE,
        &[Placement::MarketHylian61],
    ),
    (name::SOUL_TEMPLE_GUIDE, STONE, &[Placement::MarketHylian62]),
    (name::SOUL_ITCHY_DANCER, STONE, &[Placement::MarketHylian63]),
    (
        name::SOUL_BUG_AND_FISH_SELLER,
        STONE,
        &[Placement::MarketHylian64],
    ),
    (name::SOUL_CUCCO_GIRL, SECOND, &[Placement::MarketHylian65]),
    (
        name::SOUL_IMPAS_HOUSEMATE,
        STONE,
        &[
            Placement::KakImpasHouseChildVillager,
            Placement::KakImpasHouseAdultVillager,
            Placement::KakImpasHouseBurnedVillager,
        ],
    ),
    (
        name::SOUL_KAKARIKO_GREETER,
        STONE,
        &[
            Placement::KakHylian51Child,
            Placement::KakHylian51Adult,
            Placement::KakHylian51Burned,
        ],
    ),
    (name::SOUL_GRAVEYARD_BOY, STONE, &[Placement::GraveyardBoy]),
];

/// They talk with the guard who runs to the well, and stay to.
pub(super) const MUTED: [(&ItemName, &[&ActorName]); 2] = [
    (name::SOUL_OLD_STORYTELLER, &[actor::NPC_HYLIA_005_CHILD]),
    (name::SOUL_MILK_LOVER, &[actor::NPC_HYLIA_066_CHILD]),
];
