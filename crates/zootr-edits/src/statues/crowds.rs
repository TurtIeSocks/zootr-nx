//! The crowds: people who share a soul, each group by what stands there
//! while it's missing.

use oot_api::Placement;

use super::Term::{Off, On, Played};
use super::people::{SECOND, STONE, THAWED_ZORA};
use super::{Spot, Stand, Standing};
use crate::known::ours::name;
use crate::known::{ActorName, ItemName, actor, flag, scene};

/// A statue at the first spot while each of these holds.
macro_rules! while_all {
    [$($term:expr),+] => { Stand::Stone(&[Spot::first(&[$(&[$term]),+])]) };
}

/// In the forest's way out, then beside it once Link is let by.
const EXIT_KOKIRI: Stand = Stand::Stone(&[
    Spot::first(&[&[On(flag::KOKIRI_FOREST_NPC_KOKIRI_007_CHILD_BLOCKER_00)]]),
    Spot::second(&[&[Off(flag::KOKIRI_FOREST_NPC_KOKIRI_007_CHILD_BLOCKER_00)]]),
]);

/// Indoors until the Forest Temple is done.
const FOREST_FREED: Stand = Stand::Stone(&[
    Spot::first(&[&[On(flag::SAGE_OF_FOREST_IS_AFTER_STEP08_EXP)]]),
    Spot::second(&[&[Off(flag::SAGE_OF_FOREST_IS_AFTER_STEP08_EXP)]]),
]);

/// At the second spot from Gohma's end until Link has met Zelda.
const AFTER_GOHMA_SECOND: Stand = Stand::Stone(&[
    Spot::first(&[&[
        Off(flag::GET_STONE_OF_FOREST_IS_AFTER_DEFEAT_BOSS_EXP),
        On(flag::GOTO_HYRULE_CASTLE_IS_COMPLETED_EXP),
    ]]),
    Spot::second(&[
        &[On(flag::GET_STONE_OF_FOREST_IS_AFTER_DEFEAT_BOSS_EXP)],
        &[Off(flag::GOTO_HYRULE_CASTLE_IS_COMPLETED_EXP)],
    ]),
]);

/// Once he offers the ride: Link has been to the castle, and here or met by
/// him on the way.
const LAKE_OWL: Stand = Stand::Stone(&[Spot::first(&[
    &[On(flag::GOTO_HYRULE_CASTLE_IS_COMPLETED_EXP)],
    &[
        On(flag::IS_VISIT_LOCATION_LAKE_HYLIA),
        On(flag::NPC_KAEPORA_LAKE_HRL_APPEARED_FROM_VALLEY),
        Played(scene::HRL_FIELD_0050),
    ],
])]);

/// A soul, and who shares one way of being gone.
type Crowd = (&'static ItemName, Stand, &'static [Placement]);

const CROWDS: [Crowd; 42] = [
    (
        name::SOUL_HYLIAN_GUARDS,
        STONE,
        &[
            Placement::HCGuardOnceZeldaIsGone,
            Placement::KakGuard,
            Placement::KakGateGuard,
            Placement::MarketGuard5,
            Placement::MarketGuard6,
            Placement::MarketGuard7,
        ],
    ),
    // Dying in an alley once Zelda has fled.
    (
        name::SOUL_HYLIAN_GUARDS,
        while_all![
            On(flag::DOOR_OF_TIME_IS_AFTER_STEP03_EXP),
            Off(flag::DOOR_OF_TIME_IS_COMPLETED_EXP)
        ],
        &[Placement::MarketDyingGuard],
    ),
    // The night's one stands where the day's does.
    (
        name::SOUL_HYLIAN_GUARDS,
        Stand::Away,
        &[Placement::MarketGuard7AtNight],
    ),
    (name::SOUL_KOKIRI, EXIT_KOKIRI, &[Placement::KFKokiriAtExit]),
    (
        name::SOUL_KOKIRI,
        STONE,
        &[
            Placement::KFKokiri5Child,
            Placement::KFKokiri6Child,
            Placement::KFKokiri8Child,
            Placement::KFKokiri9Child,
            Placement::KFKokiri10Child,
            Placement::KFKokiri11Child,
            Placement::KFKokiri12Child,
            Placement::KFKokiri13Child,
            Placement::KFKokiri6AdultEarly,
            Placement::KFKokiri6Adult,
            Placement::KFKokiri8Adult,
            Placement::KFKokiri9Adult,
        ],
    ),
    // She stands where she did.
    (
        name::SOUL_KOKIRI,
        Stand::Away,
        &[Placement::KFKokiri11ChildAfterGohma],
    ),
    (
        name::SOUL_KOKIRI,
        FOREST_FREED,
        &[
            Placement::KFKokiri5Adult,
            Placement::KFKokiri11Adult,
            Placement::KFKokiri12Adult,
            Placement::KFKokiri13Adult,
        ],
    ),
    (
        name::SOUL_KOKIRI,
        SECOND,
        &[Placement::KFKokiri7Adult, Placement::KFKokiri10Adult],
    ),
    (
        name::SOUL_HYLIANS,
        STONE,
        &[
            Placement::MarketHylian4,
            Placement::MarketHylian6,
            Placement::MarketHylian7,
            Placement::MarketHylian11,
            Placement::MarketHylian31,
            Placement::MarketHylian32,
            Placement::MarketHylian33,
            Placement::MarketHylian36,
            Placement::MarketHylian37,
            Placement::MarketHylian38,
            Placement::MarketHylian39,
            Placement::MarketHylian41,
            Placement::MarketHylian43,
            Placement::MarketHylian54,
            Placement::MarketHylian55,
            Placement::MarketHylian56,
            Placement::MarketHylian57,
            Placement::MarketHylian58,
            Placement::MarketHylian59,
            Placement::MarketHylian60,
            Placement::MarketHylian61,
            Placement::MarketHylian62,
            Placement::MarketHylian63,
            Placement::MarketHylian64,
            Placement::GraveyardBoy,
            Placement::KakImpasHouseChildVillager,
            Placement::KakImpasHouseAdultVillager,
            Placement::KakImpasHouseBurnedVillager,
            Placement::KakHylian51Child,
            Placement::KakHylian2Adult,
            Placement::KakHylian2Burned,
            Placement::KakHylian3Adult,
            Placement::KakHylian3Burned,
            Placement::KakHylian5Adult,
            Placement::KakHylian5Burned,
            Placement::KakHylian6Adult,
            Placement::KakHylian6Burned,
            Placement::KakHylian7Adult,
            Placement::KakHylian7Burned,
            Placement::KakHylian51Adult,
            Placement::KakHylian51Burned,
        ],
    ),
    (
        name::SOUL_HYLIANS,
        SECOND,
        &[
            Placement::MarketHylian2,
            Placement::MarketHylian3,
            Placement::MarketHylian34,
            Placement::MarketHylian35,
            Placement::MarketHylian40,
            Placement::MarketHylian65,
        ],
    ),
    // He comes and goes with each mask sold.
    (
        name::SOUL_HYLIANS,
        Stand::Away,
        &[Placement::MarketMaskLover],
    ),
    (
        name::SOUL_GORONS,
        STONE,
        &[
            Placement::GCGoron1Child,
            Placement::GCGoron1ChildLater,
            Placement::GCGoron2Child,
            Placement::GCGoron3Child,
            Placement::GCGoron4Child,
            Placement::GCGoron5Child,
            Placement::GCGoron1Adult,
            Placement::GCGoron2Adult,
            Placement::GCGoron3Adult,
            Placement::GCGoron4Adult,
            Placement::GCGoron5Adult,
            Placement::DMTGoron7,
            Placement::DMTGoron8,
            Placement::DMTGoron9,
            Placement::DMTGoron10,
        ],
    ),
    (
        name::SOUL_GORONS,
        while_all![On(flag::GET_STONE_OF_FIRE_IS_COMPLETED_EXP)],
        &[Placement::MarketGoron],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_001_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron1],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_002_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron2],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_003_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron3],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_004_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron4],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_005_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron5],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_007_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron7],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_008_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron8],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_009_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron9],
    ),
    (
        name::SOUL_GORONS,
        while_all![
            Off(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
            Off(flag::NPC_GORON_010_ADULT_FIRE_TEMPLE_DELETE)
        ],
        &[Placement::FireTempleGoron10],
    ),
    (
        name::SOUL_ZORAS,
        STONE,
        &[
            Placement::ZDZora2Child,
            Placement::ZDZora3Child,
            Placement::ZDZora4Child,
            Placement::ZDZora5Child,
            Placement::ZDZora7Child,
            Placement::ZDZora8Child,
            Placement::LHZora6Child,
            Placement::LHZora9Child,
            Placement::LHZora10Child,
            Placement::ZFZoraAdult,
        ],
    ),
    // The first stands where they do later, the next swims about, and the
    // last talks of the Water Temple where they stand after it.
    (
        name::SOUL_ZORAS,
        Stand::Away,
        &[
            Placement::ZDZora4ChildFirst,
            Placement::ZDZora6Child,
            Placement::LHZora10AdultFirst,
        ],
    ),
    (
        name::SOUL_ZORAS,
        THAWED_ZORA,
        &[
            Placement::ZDZora2Frozen,
            Placement::ZDZora2Thawed,
            Placement::ZDZora3Frozen,
            Placement::ZDZora3Thawed,
            Placement::ZDZora4Frozen,
            Placement::ZDZora4Thawed,
            Placement::ZDZora5Frozen,
            Placement::ZDZora5Thawed,
            Placement::ZDZora6Frozen,
            Placement::ZDZora6Thawed,
            Placement::ZDZora8Frozen,
            Placement::ZDZora8Thawed,
        ],
    ),
    (
        name::SOUL_ZORAS,
        while_all![On(flag::SAGE_OF_WATER_IS_COMPLETED_EXP)],
        &[Placement::LHZora9Adult, Placement::LHZora10Adult],
    ),
    (
        name::SOUL_ICHIRO,
        while_all![Off(flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_013_ADULT)],
        &[Placement::GFCell1Carpenter],
    ),
    (
        name::SOUL_ICHIRO,
        while_all![On(flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_013_ADULT)],
        &[Placement::GVCarpenter1],
    ),
    (
        name::SOUL_JIRO,
        while_all![Off(flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_014_ADULT)],
        &[Placement::GFCell2Carpenter],
    ),
    (
        name::SOUL_JIRO,
        while_all![On(flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_014_ADULT)],
        &[Placement::GVCarpenter2],
    ),
    (
        name::SOUL_SABOORO,
        while_all![Off(flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_015_ADULT)],
        &[Placement::GFCell3Carpenter],
    ),
    (
        name::SOUL_SABOORO,
        while_all![On(flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_015_ADULT)],
        &[Placement::GVCarpenter3],
    ),
    (
        name::SOUL_SHIRO,
        while_all![Off(flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_016_ADULT)],
        &[Placement::GFCell4Carpenter],
    ),
    (
        name::SOUL_SHIRO,
        while_all![On(flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_016_ADULT)],
        &[Placement::GVCarpenter4],
    ),
    (name::SOUL_KAEPORA, STONE, &[Placement::DMTKaepora]),
    (name::SOUL_KAEPORA, LAKE_OWL, &[Placement::LHKaepora]),
    // He lands for a talk and is gone.
    (
        name::SOUL_KAEPORA,
        Stand::Away,
        &[
            Placement::HFKaeporaByLakeHylia,
            Placement::HFKaeporaByGerudoValley,
            Placement::HFKaeporaByCastle,
            Placement::HFKaeporaOfDream,
            Placement::HFKaeporaOfDreamNear,
            Placement::MarketKaepora,
            Placement::ZRKaepora,
            Placement::ZRKaeporaAfterZelda,
        ],
    ),
    (
        name::SOUL_KNOW_IT_ALL_BROTHERS,
        STONE,
        &[Placement::KFBrother1Child, Placement::KFBrother1Adult],
    ),
    (
        name::SOUL_KNOW_IT_ALL_BROTHERS,
        SECOND,
        &[Placement::KFBrother2Child, Placement::KFBrother2Adult],
    ),
    (
        name::SOUL_KNOW_IT_ALL_BROTHERS,
        AFTER_GOHMA_SECOND,
        &[Placement::KFBrother3Child],
    ),
    (
        name::SOUL_KNOW_IT_ALL_BROTHERS,
        FOREST_FREED,
        &[Placement::KFBrother3Adult],
    ),
    (
        name::SOUL_HONEY_AND_DARLING,
        STONE,
        &[
            Placement::MarketHoneyAndDarling,
            Placement::KakHoneyAndDarlingAdult,
            Placement::KakHoneyAndDarlingBurned,
        ],
    ),
];

pub(super) fn standing() -> impl Iterator<Item = Standing> {
    CROWDS.iter().flat_map(|&(soul, stand, placements)| {
        placements.iter().map(move |&placement| Standing {
            placement,
            soul,
            stand,
        })
    })
}

/// Those who are there without it, and only say so.
const MUTED: [(&ItemName, &[&ActorName]); 7] = [
    // They catch Link, and the carpenters' rescue moves some of them.
    (
        name::SOUL_GERUDO,
        &[
            actor::NPC_GERUDO_001,
            actor::NPC_GERUDO_002,
            actor::NPC_GERUDO_002_ADULT,
            actor::NPC_GERUDO_003,
            actor::NPC_GERUDO_003_ADULT,
            actor::NPC_GERUDO_004,
            actor::NPC_GERUDO_005,
            actor::NPC_GERUDO_006,
            actor::NPC_GERUDO_007,
            actor::NPC_GERUDO_009,
            actor::NPC_GERUDO_010,
            actor::NPC_GERUDO_011,
            actor::NPC_GERUDO_012,
            actor::NPC_GERUDO_013,
            actor::NPC_GERUDO_014,
            actor::NPC_GERUDO_015,
            actor::NPC_GERUDO_016,
            actor::NPC_GERUDO_017,
            actor::NPC_GERUDO_018,
        ],
    ),
    // One opens the castle's gate, one runs to the well and one is talked
    // to by the crowd.
    (
        name::SOUL_HYLIAN_GUARDS,
        &[
            actor::NPC_HYLIA_SOLDIER_009_CHILD,
            actor::NPC_HYLIA_SOLDIER_002,
            actor::NPC_HYLIA_SOLDIER_008_CHILD,
        ],
    ),
    // They talk with that guard.
    (
        name::SOUL_HYLIANS,
        &[actor::NPC_HYLIA_005_CHILD, actor::NPC_HYLIA_066_CHILD],
    ),
    // They run about the village by day.
    (name::SOUL_ICHIRO, &[actor::NPC_HYLIA_013_CHILD]),
    (name::SOUL_JIRO, &[actor::NPC_HYLIA_014_CHILD]),
    (name::SOUL_SABOORO, &[actor::NPC_HYLIA_015_CHILD]),
    (name::SOUL_SHIRO, &[actor::NPC_HYLIA_016_CHILD]),
];

pub(super) fn muted() -> impl Iterator<Item = (&'static ActorName, &'static ItemName)> {
    MUTED
        .iter()
        .flat_map(|&(soul, who)| who.iter().map(move |&actor| (actor, soul)))
}
