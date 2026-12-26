//! Every person with a soul, by where they're placed, and what's there
//! while the soul is missing.

use oot_api::Placement;

use super::{Spot, Stand, Standing, Term};
use crate::known::ours::name;
use crate::known::{ActorName, ItemName, actor, flag};
use Term::{Off, On};

const fn at(placement: Placement, soul: &'static ItemName, stand: Stand) -> Standing {
    Standing {
        placement,
        soul,
        stand,
    }
}

/// A statue wherever the person would stand.
const STONE: Stand = Stand::Stone(&[Spot::first(&[])]);

/// The same for one whose schedule keeps them at their second spot.
const SECOND: Stand = Stand::Stone(&[Spot::second(&[])]);

/// The same for one who sleeps.
const ASLEEP: Stand = Stand::Stone(&[Spot::asleep(&[])]);

/// The people who aren't there without it.
///
/// A statue keeps the person's own gate, but knows nothing of what their
/// map's logic makes them on: each says that here.
pub(super) const STANDING: [Standing; 32] = [
    at(
        Placement::KFSariaChild,
        name::SOUL_SARIA,
        Stand::Stone(&[Spot::first(&[
            &[Off(flag::GOTO_HYRULE_CASTLE_IS_COMPLETED_EXP)],
            &[
                Off(flag::GET_STONE_OF_FOREST_IS_COMPLETED_EXP),
                On(flag::HAVE_PLAYED_EVENT_DM_KOKIRI_0150),
            ],
        ])]),
    ),
    // The next three stand only for a scene.
    at(Placement::KFSariaWithOcarina, name::SOUL_SARIA, Stand::Away),
    at(Placement::KFSariaAfterGohma, name::SOUL_SARIA, Stand::Away),
    at(Placement::LWSariaOnBridge, name::SOUL_SARIA, Stand::Away),
    at(
        Placement::SFMSaria,
        name::SOUL_SARIA,
        Stand::Stone(&[Spot::first(&[&[On(
            flag::DOOR_OF_TIME_IS_AFTER_STEP01_EXP,
        )]])]),
    ),
    // In the way, then beside it once Link is let by.
    at(
        Placement::KFMidoChild,
        name::SOUL_MIDO,
        Stand::Stone(&[
            Spot::first(&[&[On(flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_CHILD_BLOCKER)]]),
            Spot::second(&[&[Off(flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_CHILD_BLOCKER)]]),
        ]),
    ),
    at(
        Placement::LWMidoAdult,
        name::SOUL_MIDO,
        Stand::Stone(&[
            Spot::first(&[&[On(flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_ADULT_BLOCKER)]]),
            Spot::second(&[&[Off(flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_ADULT_BLOCKER)]]),
        ]),
    ),
    // In the way to the fountain, then aside once he has moved.
    at(
        Placement::ZDChildKingZora,
        name::SOUL_KING_ZORA,
        Stand::Stone(&[
            Spot::first(&[&[Off(flag::HAVE_PLAYED_EVENT_DM_ZORA_0010)]]),
            Spot::second(&[&[On(flag::HAVE_PLAYED_EVENT_DM_ZORA_0010)]]),
        ]),
    ),
    at(Placement::ZDFrozenKingZora, name::SOUL_KING_ZORA, SECOND),
    at(Placement::ZDThawedKingZora, name::SOUL_KING_ZORA, SECOND),
    at(
        Placement::HCTalonAsleep,
        name::SOUL_TALON,
        Stand::Stone(&[Spot::asleep(&[&[Off(
            flag::HAVE_PLAYED_EVENT_DM_HRL_CASTLE_0020,
        )]])]),
    ),
    at(Placement::LLRTalonChild, name::SOUL_TALON, ASLEEP),
    at(Placement::LLRTalonAdult, name::SOUL_TALON, STONE),
    at(Placement::KakTalonAdult, name::SOUL_TALON, KAK_TALON),
    at(Placement::KakTalonBurned, name::SOUL_TALON, KAK_TALON),
    at(Placement::HCMalon, name::SOUL_MALON, STONE),
    at(Placement::HCMalonLater, name::SOUL_MALON, STONE),
    at(Placement::MarketMalon, name::SOUL_MALON, STONE),
    at(Placement::LLRMalonChild, name::SOUL_MALON, STONE),
    at(Placement::GCDarunia, name::SOUL_DARUNIA, STONE),
    at(Placement::FireTempleDarunia, name::SOUL_DARUNIA, STONE),
    // Link carries her: a statue would be in the way.
    at(Placement::JabuRuto, name::SOUL_RUTO, Stand::Away),
    at(Placement::ZDRuto, name::SOUL_RUTO, STONE),
    at(
        Placement::WaterTempleRuto,
        name::SOUL_RUTO,
        Stand::Stone(&[Spot::first(&[&[Off(flag::NPC_ZORA_RUTO_ADULT_FAST_TOUCH)]])]),
    ),
    at(Placement::SpiritTempleNabooru, name::SOUL_NABOORU, STONE),
    at(
        Placement::KakWindmillChildMan,
        name::SOUL_WINDMILL_MAN,
        STONE,
    ),
    at(
        Placement::KakWindmillAdultMan,
        name::SOUL_WINDMILL_MAN,
        STONE,
    ),
    at(
        Placement::KakWindmillBurnedMan,
        name::SOUL_WINDMILL_MAN,
        STONE,
    ),
    at(
        Placement::HCImpa,
        name::SOUL_IMPA,
        Stand::Stone(&[Spot::first(&[&[On(flag::DOOR_OF_TIME_IS_AFTER_READY_EXP)]])]),
    ),
    // She walks up for a scene.
    at(Placement::HCImpaLater, name::SOUL_IMPA, Stand::Away),
    at(Placement::HCZelda, name::SOUL_ZELDA, STONE),
    at(
        Placement::MarketSheikAtTemple,
        name::SOUL_SHEIK,
        Stand::Stone(&[Spot::first(&[&[Off(flag::MARKET_ADULT_GET_LIGHT_PRELUDE)]])]),
    ),
];

/// Asleep in Kakariko until he's woken.
const KAK_TALON: Stand = Stand::Stone(&[Spot::asleep(&[&[Off(
    flag::KAKARIKO_VILLAGE_LEAVE_KAKARIKO_NPC_HYLIA_TALON_ADULT,
)]])]);

/// The people who are there without it, and only say so.
pub(super) const MUTED: [(&ActorName, &ItemName); 2] = [
    // Malon leads him home.
    (actor::NPC_HYLIA_TALON_CHILD_SECOND_TIME, name::SOUL_TALON),
    // Ingo's races move her about.
    (actor::NPC_HYLIA_MALON_ADULT, name::SOUL_MALON),
];
