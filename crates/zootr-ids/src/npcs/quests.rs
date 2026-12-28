//! The people with a quest or a trade of their own.

use oot_api::{Ability, Check};

use super::{Npc, check, event, item};
use crate::known::actor;
use crate::known::ours::name;
use crate::living::Soul;
use crate::settings::Setting;
use crate::vocab::{Event, Item};

pub(super) const PEOPLE: [Npc; 20] = [
    // The masks he lends: `mask-shop` asks it.
    Npc {
        soul: Soul {
            item: Item::MaskSalesmanSoul,
            actor: name::SOUL_MASK_SALESMAN,
            shown: actor::NPC_HYLIA_023_SHOP_CHILD,
            english: "Mask Salesman's Soul",
            wakes: "the Happy Mask Salesman",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulMaskSalesman,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::PoeCollectorSoul,
            actor: name::SOUL_POE_COLLECTOR,
            shown: actor::NPC_HYLIA_048_BOTTLE_SHOP,
            english: "Poe Collector's Soul",
            wakes: "the Poe collector",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulPoeCollector,
        },
        rests: &[
            check(Check::Market5BigPoes),
            check(Check::MarketBigPoes1000Points),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::GrogSoul,
            actor: name::SOUL_GROG,
            shown: actor::NPC_HYLIA_017_CHILD,
            english: "Grog's Soul",
            wakes: "Grog",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulGrog,
        },
        rests: &[check(Check::LWTradeCojiro), item(Item::ClaimCheck)],
    },
    Npc {
        soul: Soul {
            item: Item::FadoSoul,
            actor: name::SOUL_FADO,
            shown: actor::NPC_KOKIRI_FADO_CHILD,
            english: "Fado's Soul",
            wakes: "Fado",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulFado,
        },
        rests: &[check(Check::LWTradeOddPotion), item(Item::ClaimCheck)],
    },
    Npc {
        soul: Soul {
            item: Item::CarpenterBossSoul,
            actor: name::SOUL_CARPENTER_BOSS,
            shown: actor::NPC_HYLIA_012_CHILD,
            english: "Carpenter Boss's Soul",
            wakes: "the carpenters' boss",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulCarpenterBoss,
        },
        rests: &[check(Check::GVTradeSaw), item(Item::ClaimCheck)],
    },
    Npc {
        soul: Soul {
            item: Item::BiggoronSoul,
            actor: name::SOUL_BIGGORON,
            shown: actor::NPC_GORON_BIGGORON_ADULT,
            english: "Biggoron's Soul",
            wakes: "Biggoron",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulBiggoron,
        },
        rests: &[
            check(Check::DMTBiggoron),
            check(Check::DMTTradeBrokenSword),
            check(Check::DMTTradeEyedrops),
            item(Item::ClaimCheck),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::LakeScientistSoul,
            actor: name::SOUL_LAKE_SCIENTIST,
            shown: actor::NPC_HYLIA_045_CHILD,
            english: "Lake Scientist's Soul",
            wakes: "the scientist at Lake Hylia",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulLakeScientist,
        },
        rests: &[
            check(Check::LHLabDive),
            check(Check::LHLabTradeEyeballFrog),
            item(Item::ClaimCheck),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::RollingGoronSoul,
            actor: name::SOUL_ROLLING_GORON,
            shown: actor::NPC_GORON_006_CHILD,
            english: "Rolling Goron's Soul",
            wakes: "the Goron rolling through Goron City",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulRollingGoron,
        },
        rests: &[check(Check::GCRollingGoronAsChild)],
    },
    // He buys a mask too: `mask-of-truth` asks him.
    Npc {
        soul: Soul {
            item: Item::StumpSkullKidSoul,
            actor: name::SOUL_STUMP_SKULL_KID,
            shown: actor::NPC_SKULL_KID_CHILD,
            english: "Stump Skull Kid's Soul",
            wakes: "the Skull Kid on the stump",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulStumpSkullKid,
        },
        rests: &[check(Check::LWSkullKid)],
    },
    Npc {
        soul: Soul {
            item: Item::OcarinaSkullKidsSoul,
            actor: name::SOUL_OCARINA_SKULL_KIDS,
            shown: actor::NPC_SKULL_KID_CHILD_02,
            english: "Ocarina Skull Kids' Soul",
            wakes: "the Skull Kids of the memory game",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulOcarinaSkullKids,
        },
        rests: &[check(Check::LWOcarinaMemoryGame)],
    },
    Npc {
        soul: Soul {
            item: Item::FrogsSoul,
            actor: name::SOUL_FROGS,
            shown: actor::ANIMAL_FROG_BLUE,
            english: "Frogs' Soul",
            wakes: "the Fabulous Five Froggish Tenors",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulFrogs,
        },
        rests: &[
            check(Check::ZRFrogsZeldasLullaby),
            check(Check::ZRFrogsEponasSong),
            check(Check::ZRFrogsSariasSong),
            check(Check::ZRFrogsSunsSong),
            check(Check::ZRFrogsSongOfTime),
            check(Check::ZRFrogsInTheRain),
            check(Check::ZRFrogsOcarinaGame),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::AnjuSoul,
            actor: name::SOUL_ANJU,
            shown: actor::NPC_HYLIA_049_CHILD,
            english: "Anju's Soul",
            wakes: "Anju",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulAnju,
        },
        rests: &[
            check(Check::KakAnjuAsChild),
            item(Item::Bottle),
            check(Check::KakAnjuAsAdult),
            item(Item::PocketEgg),
            item(Item::ClaimCheck),
        ],
    },
    // Epona is won from him: `epona` asks it.
    Npc {
        soul: Soul {
            item: Item::IngoSoul,
            actor: name::SOUL_INGO,
            shown: actor::NPC_HYLIA_INGO_001_CHILD,
            english: "Ingo's Soul",
            wakes: "Ingo",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulIngo,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::ManOnTheRoofSoul,
            actor: name::SOUL_MAN_ON_THE_ROOF,
            shown: actor::NPC_HYLIA_001_CHILD,
            english: "Man on the Roof's Soul",
            wakes: "the man on the roof in Kakariko Village",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulManOnTheRoof,
        },
        rests: &[check(Check::KakManOnRoof)],
    },
    Npc {
        soul: Soul {
            item: Item::DogLadySoul,
            actor: name::SOUL_DOG_LADY,
            shown: actor::NPC_HYLIA_052_CHILD,
            english: "Dog Lady's Soul",
            wakes: "the lady who lost her dog",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulDogLady,
        },
        rests: &[check(Check::MarketLostDog)],
    },
    Npc {
        soul: Soul {
            item: Item::SkulltulaFamilySoul,
            actor: name::SOUL_SKULLTULA_FAMILY,
            shown: actor::NPC_HYLIA_024,
            english: "Skulltula Family's Soul",
            wakes: "the family in the House of Skulltula",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulSkulltulaFamily,
        },
        rests: &[
            check(Check::Kak10GoldSkulltulaReward),
            check(Check::Kak20GoldSkulltulaReward),
            check(Check::Kak30GoldSkulltulaReward),
            check(Check::Kak40GoldSkulltulaReward),
            check(Check::Kak50GoldSkulltulaReward),
            check(Check::Kak100GoldSkulltulaReward),
        ],
    },
    // He buys a mask too: `mask-of-truth` asks it.
    Npc {
        soul: Soul {
            item: Item::RunningManSoul,
            actor: name::SOUL_RUNNING_MAN,
            shown: actor::NPC_HYLIA_RUNNING_MAN_CHILD,
            english: "Running Man's Soul",
            wakes: "the running man",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulRunningMan,
        },
        rests: &[check(Check::GVRunningManRace)],
    },
    // Darunia's room opens once he's stopped: its link asks it too.
    Npc {
        soul: Soul {
            item: Item::LinkTheGoronSoul,
            actor: name::SOUL_LINK_THE_GORON,
            shown: actor::NPC_GORON_DARUNIA_JR_ADULT,
            english: "Link the Goron's Soul",
            wakes: "Link the Goron",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulLinkTheGoron,
        },
        rests: &[
            check(Check::GCRollingGoronAsAdult),
            item(Item::GoronTunicPickup),
        ],
    },
    // Hooked onto wherever his song calls him: `scarecrows-song` asks it.
    Npc {
        soul: Soul {
            item: Item::PierreSoul,
            actor: name::SOUL_PIERRE,
            shown: actor::NPC_PIERRE,
            english: "Pierre's Soul",
            wakes: "Pierre the scarecrow",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulPierre,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::BonooruSoul,
            actor: name::SOUL_BONOORU,
            shown: actor::NPC_BONOORU,
            english: "Bonooru's Soul",
            wakes: "Bonooru the scarecrow",
            setting: Setting::NpcSoulsQuests,
            word: Ability::SoulBonooru,
        },
        rests: &[
            check(Check::LHSongFromBonooru),
            event(Event::RecordedScarecrowsSong),
        ],
    },
];
