//! Every person with a soul, by where they're placed, and what's there
//! while the soul is missing.

use oot_api::{Placement, SubEventGetSwordBigGoron};

use super::{Spot, Stand, Standing, Term, crowds};
use crate::known::ours::name;
use crate::known::{ActorName, ItemName, actor, flag, flow};
use crate::settings::Setting;
use Term::{Fewer, Off, On, Past, Played, Set, Tokens, Unplayed};

const fn at(placement: Placement, soul: &'static ItemName, stand: Stand) -> Standing {
    Standing {
        placement,
        soul,
        stand,
    }
}

/// A statue wherever the person would stand.
pub(super) const STONE: Stand = Stand::Stone(&[Spot::first(&[])]);

/// The same for one whose schedule keeps them at their second spot.
pub(super) const SECOND: Stand = Stand::Stone(&[Spot::second(&[])]);

/// The same for one who sleeps.
const ASLEEP: Stand = Stand::Stone(&[Spot::asleep(&[])]);

/// The people who aren't there without it.
///
/// A statue keeps the person's own gate, but knows nothing of what their
/// map's logic makes them on: each says that here.
const STANDING: [Standing; 108] = [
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
    at(
        Placement::MarketMaskSalesman,
        name::SOUL_MASK_SALESMAN,
        STONE,
    ),
    at(
        Placement::MarketPoeCollector,
        name::SOUL_POE_COLLECTOR,
        STONE,
    ),
    at(Placement::KakGrogChild, name::SOUL_GROG, SECOND),
    // Adult Grog's turn at the stump starts with his step. Fado's own gate
    // says hers, and neither turn ends without them.
    at(
        Placement::LWGrogAdult,
        name::SOUL_GROG,
        Stand::Stone(&[Spot::first(&[&[
            Set(Setting::TradeChain),
            On(flag::SUB_EVENT_GET_SWORD_BIG_GORON_IS_AFTER_STEP02_EXP),
        ]])]),
    ),
    at(Placement::KFFadoChild, name::SOUL_FADO, STONE),
    at(Placement::LWFadoAdult, name::SOUL_FADO, STONE),
    at(
        Placement::KakCarpenterBossChild,
        name::SOUL_CARPENTER_BOSS,
        Stand::Stone(&[Spot::at(actor::ANCHOR_ACTION5, &[])]),
    ),
    // By the broken bridge, then back at his tent.
    at(
        Placement::GVCarpenterBossAdult,
        name::SOUL_CARPENTER_BOSS,
        Stand::Stone(&[
            Spot::first(&[&[Unplayed(flow::MEET_FOUR_CARPENTER_CLEAR_EVENT)]]),
            Spot::second(&[&[Played(flow::MEET_FOUR_CARPENTER_CLEAR_EVENT)]]),
        ]),
    ),
    at(Placement::DMTBiggoronHimself, name::SOUL_BIGGORON, STONE),
    at(
        Placement::LHLabScientistChild,
        name::SOUL_LAKE_SCIENTIST,
        STONE,
    ),
    at(
        Placement::LHLabScientistAdult,
        name::SOUL_LAKE_SCIENTIST,
        STONE,
    ),
    at(
        Placement::GCRollingGoronChild,
        name::SOUL_ROLLING_GORON,
        STONE,
    ),
    // Each leaves for good only once he's given his gift.
    at(
        Placement::LWSkullKidOnStump,
        name::SOUL_STUMP_SKULL_KID,
        STONE,
    ),
    at(
        Placement::LWMemoryGameSkullKid1,
        name::SOUL_OCARINA_SKULL_KIDS,
        STONE,
    ),
    at(
        Placement::LWMemoryGameSkullKid2,
        name::SOUL_OCARINA_SKULL_KIDS,
        STONE,
    ),
    // The adult's are enemies, awake to fight. The first has the stump to
    // himself before Grog's turn there and after Fado's, and never while the
    // seed keeps those two at it.
    at(
        Placement::LWSkullKidOnStumpAdult,
        name::SOUL_STUMP_SKULL_KID,
        Stand::StoneUnless(
            Setting::TradeChain,
            &[Spot::first(&[&[
                Off(flag::SUB_EVENT_GET_SWORD_BIG_GORON_IS_AFTER_STEP02_EXP),
                Past(SubEventGetSwordBigGoron::Step06),
            ]])],
        ),
    ),
    at(
        Placement::LWSkullKidPairAdult1,
        name::SOUL_OCARINA_SKULL_KIDS,
        STONE,
    ),
    at(
        Placement::LWSkullKidPairAdult2,
        name::SOUL_OCARINA_SKULL_KIDS,
        STONE,
    ),
    at(
        Placement::KakManOnRoofChild,
        name::SOUL_MAN_ON_THE_ROOF,
        STONE,
    ),
    at(
        Placement::KakManOnRoofAdult,
        name::SOUL_MAN_ON_THE_ROOF,
        STONE,
    ),
    at(
        Placement::KakManOnRoofBurned,
        name::SOUL_MAN_ON_THE_ROOF,
        STONE,
    ),
    at(Placement::MarketDogLady, name::SOUL_DOG_LADY, STONE),
    at(Placement::KakDogLadyAdult, name::SOUL_DOG_LADY, STONE),
    at(Placement::KakDogLadyBurned, name::SOUL_DOG_LADY, STONE),
    at(Placement::LLRIngoChild, name::SOUL_INGO, STONE),
    at(Placement::LLRIngoLate, name::SOUL_INGO, STONE),
    // He's gone from the pen once Epona is won and Talon is home.
    at(
        Placement::LLRIngoInCharge,
        name::SOUL_INGO,
        Stand::Stone(&[Spot::first(&[&[
            Off(flag::GET_EPONA_IS_COMPLETED_EXP),
            Off(flag::KAKARIKO_VILLAGE_LEAVE_KAKARIKO_NPC_HYLIA_TALON_ADULT),
        ]])]),
    ),
    // At the first stop of his run.
    at(Placement::HFRunningMan, name::SOUL_RUNNING_MAN, STONE),
    at(Placement::GVRunningMan, name::SOUL_RUNNING_MAN, STONE),
    at(
        Placement::KFRunningManChildMap,
        name::SOUL_RUNNING_MAN,
        STONE,
    ),
    at(
        Placement::KFRunningManAdultMap,
        name::SOUL_RUNNING_MAN,
        STONE,
    ),
    at(Placement::GCLinkTheGoron, name::SOUL_LINK_THE_GORON, STONE),
    // The other four come up only to sing with him.
    at(Placement::ZRFrogs, name::SOUL_FROGS, STONE),
    at(Placement::LHPierre, name::SOUL_PIERRE, STONE),
    at(Placement::LHBonooruChild, name::SOUL_BONOORU, STONE),
    at(Placement::LHBonooruAdult, name::SOUL_BONOORU, STONE),
    at(
        Placement::MarketShootingGalleryMan,
        name::SOUL_SHOOTING_GALLERY_MAN,
        STONE,
    ),
    at(
        Placement::KakShootingGalleryManAdult,
        name::SOUL_SHOOTING_GALLERY_MAN,
        STONE,
    ),
    at(
        Placement::KakShootingGalleryManBurned,
        name::SOUL_SHOOTING_GALLERY_MAN,
        STONE,
    ),
    at(Placement::MarketBowlingLady, name::SOUL_BOWLING_LADY, STONE),
    at(
        Placement::MarketChestGameMan,
        name::SOUL_CHEST_GAME_MAN,
        STONE,
    ),
    at(Placement::ZDDivingZoraChild, name::SOUL_DIVING_ZORA, STONE),
    at(
        Placement::ZDDivingZoraFrozen,
        name::SOUL_DIVING_ZORA,
        THAWED_ZORA,
    ),
    at(
        Placement::ZDDivingZoraThawed,
        name::SOUL_DIVING_ZORA,
        THAWED_ZORA,
    ),
    at(Placement::GraveyardDampe, name::SOUL_DAMPE, STONE),
    at(Placement::GraveyardDampeGhost, name::SOUL_DAMPE, STONE),
    // He comes up only to call Link back.
    at(
        Placement::GraveyardDampeGhostCalling,
        name::SOUL_DAMPE,
        Stand::Away,
    ),
    at(Placement::GFArcheryGerudo, name::SOUL_ARCHERY_GERUDO, STONE),
    at(Placement::LHFishingManChild, name::SOUL_FISHING_MAN, STONE),
    at(Placement::LHFishingManAdult, name::SOUL_FISHING_MAN, STONE),
    // The scrub under the Lost Woods target. His leaf stands on its own.
    at(
        Placement::LWTargetPracticeScrub,
        name::SOUL_LOST_WOODS_TARGET,
        STONE,
    ),
    at(
        Placement::KFShopkeeperChild,
        name::SOUL_KOKIRI_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::KFShopkeeperChildEarly,
        name::SOUL_KOKIRI_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::KFShopkeeperAdult,
        name::SOUL_KOKIRI_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::MarketPotionShopkeeper,
        name::SOUL_POTION_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::KakPotionShopkeeperAdult,
        name::SOUL_POTION_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::KakPotionShopkeeperBurned,
        name::SOUL_POTION_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::MarketBazaarShopkeeper,
        name::SOUL_BAZAAR_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::KakBazaarShopkeeperAdult,
        name::SOUL_BAZAAR_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::KakBazaarShopkeeperBurned,
        name::SOUL_BAZAAR_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::GCShopkeeperChild,
        name::SOUL_GORON_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::GCShopkeeperAdult,
        name::SOUL_GORON_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::ZDShopkeeperChild,
        name::SOUL_ZORA_SHOPKEEPER,
        STONE,
    ),
    at(
        Placement::ZDShopkeeperFrozen,
        name::SOUL_ZORA_SHOPKEEPER,
        THAWED_ZORA,
    ),
    at(
        Placement::ZDShopkeeperThawed,
        name::SOUL_ZORA_SHOPKEEPER,
        THAWED_ZORA,
    ),
    at(
        Placement::MarketBombchuShopkeeper,
        name::SOUL_BOMBCHU_SHOPKEEPER,
        STONE,
    ),
    at(Placement::ZRBeanSeller, name::SOUL_BEAN_SELLER, STONE),
    at(
        Placement::WastelandCarpetSellerChild,
        name::SOUL_CARPET_SELLER,
        STONE,
    ),
    at(
        Placement::WastelandCarpetSellerAdult,
        name::SOUL_CARPET_SELLER,
        STONE,
    ),
    at(Placement::GCMedigoronChild, name::SOUL_MEDIGORON, STONE),
    at(Placement::GCMedigoronAdult, name::SOUL_MEDIGORON, STONE),
    at(Placement::KakGrannyAdult, name::SOUL_GRANNY, SECOND),
    at(Placement::KakGrannyBurned, name::SOUL_GRANNY, SECOND),
    at(Placement::MarketBeggarHimself, name::SOUL_BEGGAR, STONE),
    at(Placement::KakBeggarAdult, name::SOUL_BEGGAR, STONE),
    at(Placement::KakBeggarBurned, name::SOUL_BEGGAR, STONE),
];

/// The cursed Skulltula family, each with who they are once cured: the
/// placement on each map of the village, and when they're there.
const FAMILY: [([Placement; 3], Stand); 12] = [
    (
        [
            Placement::KakSkullDadChild,
            Placement::KakSkullDadAdult,
            Placement::KakSkullDadBurned,
        ],
        Stand::Stone(&[Spot::first(&[&[Off(
            flag::GATHERING_TOKEN_GOLD_FATHER_BACKTO_HUMAN,
        )]])]),
    ),
    (
        [
            Placement::KakCuredDadChild,
            Placement::KakCuredDadAdult,
            Placement::KakCuredDadBurned,
        ],
        Stand::Stone(&[Spot::first(&[
            &[Tokens(100)],
            &[On(flag::GATHERING_TOKEN_GOLD_FATHER_BACKTO_HUMAN)],
        ])]),
    ),
    (
        [
            Placement::KakSkullChild1Child,
            Placement::KakSkullChild1Adult,
            Placement::KakSkullChild1Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Fewer(50)]])]),
    ),
    (
        [
            Placement::KakCuredChild1Child,
            Placement::KakCuredChild1Adult,
            Placement::KakCuredChild1Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Tokens(50)]])]),
    ),
    (
        [
            Placement::KakSkullChild2Child,
            Placement::KakSkullChild2Adult,
            Placement::KakSkullChild2Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Fewer(40)]])]),
    ),
    (
        [
            Placement::KakCuredChild2Child,
            Placement::KakCuredChild2Adult,
            Placement::KakCuredChild2Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Tokens(40)]])]),
    ),
    (
        [
            Placement::KakSkullChild3Child,
            Placement::KakSkullChild3Adult,
            Placement::KakSkullChild3Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Fewer(30)]])]),
    ),
    (
        [
            Placement::KakCuredChild3Child,
            Placement::KakCuredChild3Adult,
            Placement::KakCuredChild3Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Tokens(30)]])]),
    ),
    (
        [
            Placement::KakSkullChild4Child,
            Placement::KakSkullChild4Adult,
            Placement::KakSkullChild4Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Fewer(20)]])]),
    ),
    (
        [
            Placement::KakCuredChild4Child,
            Placement::KakCuredChild4Adult,
            Placement::KakCuredChild4Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Tokens(20)]])]),
    ),
    (
        [
            Placement::KakSkullChild5Child,
            Placement::KakSkullChild5Adult,
            Placement::KakSkullChild5Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Fewer(10)]])]),
    ),
    (
        [
            Placement::KakCuredChild5Child,
            Placement::KakCuredChild5Adult,
            Placement::KakCuredChild5Burned,
        ],
        Stand::Stone(&[Spot::first(&[&[Tokens(10)]])]),
    ),
];

const SKULLTULA_FAMILY: [Standing; FAMILY.len() * 3] = {
    let none = at(FAMILY[0].0[0], name::SOUL_SKULLTULA_FAMILY, Stand::Away);
    let mut all = [none; FAMILY.len() * 3];
    let mut n = 0;
    while n < all.len() {
        let (placements, stand) = FAMILY[n / 3];
        all[n] = at(placements[n % 3], name::SOUL_SKULLTULA_FAMILY, stand);
        n += 1;
    }
    all
};

pub(super) fn standing() -> impl Iterator<Item = Standing> {
    let alone = STANDING.iter().chain(&SKULLTULA_FAMILY);
    alone.copied().chain(crowds::standing())
}

/// Asleep in Kakariko until he's woken.
const KAK_TALON: Stand = Stand::Stone(&[Spot::asleep(&[&[Off(
    flag::KAKARIKO_VILLAGE_LEAVE_KAKARIKO_NPC_HYLIA_TALON_ADULT,
)]])]);

/// Under the ice until the adult's domain thaws.
pub(super) const THAWED_ZORA: Stand =
    Stand::Stone(&[Spot::first(&[&[On(flag::ZORA_DOMAIN_EXIST_WATER)]])]);

/// The people who are there without it, and only say so.
const MUTED: [(&ActorName, &ItemName); 4] = [
    // Malon leads him home.
    (actor::NPC_HYLIA_TALON_CHILD_SECOND_TIME, name::SOUL_TALON),
    // Ingo's races move her about.
    (actor::NPC_HYLIA_MALON_ADULT, name::SOUL_MALON),
    // Others in Kakariko talk to her in their own lines.
    (actor::NPC_HYLIA_049_CHILD, name::SOUL_ANJU),
    (actor::NPC_HYLIA_049_ADULT, name::SOUL_ANJU),
];

pub(super) fn muted() -> impl Iterator<Item = (&'static ActorName, &'static ItemName)> {
    MUTED.into_iter().chain(crowds::muted())
}
