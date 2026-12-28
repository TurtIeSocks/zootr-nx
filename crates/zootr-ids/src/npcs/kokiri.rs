//! The Kokiri, each by what they do in the forest: the game names none of
//! them.

use oot_api::{Ability, Check};

use super::{Npc, check};
use crate::known::actor;
use crate::known::ours::name;
use crate::living::Soul;
use crate::settings::Setting;
use crate::vocab::Item;

pub(crate) const PEOPLE: [Npc; 9] = [
    Npc {
        soul: Soul {
            item: Item::WeedingKokiriSoul,
            actor: name::SOUL_WEEDING_KOKIRI,
            shown: actor::NPC_KOKIRI_005_CHILD,
            english: "Weeding Kokiri's Soul",
            wakes: "the weeding Kokiri",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulWeedingKokiri,
        },
        rests: &[check(Check::KFWeedingYardReward)],
    },
    Npc {
        soul: Soul {
            item: Item::SwordTeacherSoul,
            actor: name::SOUL_SWORD_TEACHER,
            shown: actor::NPC_KOKIRI_006_CHILD,
            english: "Sword Teacher's Soul",
            wakes: "the sword teacher",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulSwordTeacher,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::ExitGuardSoul,
            actor: name::SOUL_EXIT_GUARD,
            shown: actor::NPC_KOKIRI_007_CHILD,
            english: "Exit Guard's Soul",
            wakes: "the exit guard",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulExitGuard,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::RockCircleKokiriSoul,
            actor: name::SOUL_ROCK_CIRCLE_KOKIRI,
            shown: actor::NPC_KOKIRI_008_CHILD,
            english: "Rock Circle Kokiri's Soul",
            wakes: "the rock circle Kokiri",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulRockCircleKokiri,
        },
        rests: &[check(Check::KFRockCircleReward)],
    },
    Npc {
        soul: Soul {
            item: Item::RupeeSingerSoul,
            actor: name::SOUL_RUPEE_SINGER,
            shown: actor::NPC_KOKIRI_009_CHILD,
            english: "Rupee Singer's Soul",
            wakes: "the rupee singer",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulRupeeSinger,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::ShieldFanSoul,
            actor: name::SOUL_SHIELD_FAN,
            shown: actor::NPC_KOKIRI_010_CHILD,
            english: "Shield Fan's Soul",
            wakes: "the shield fan",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulShieldFan,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::ShopRoofKokiriSoul,
            actor: name::SOUL_SHOP_ROOF_KOKIRI,
            shown: actor::NPC_KOKIRI_011_CHILD,
            english: "Shop Roof Kokiri's Soul",
            wakes: "the shop roof Kokiri",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulShopRoofKokiri,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::FairyFanSoul,
            actor: name::SOUL_FAIRY_FAN,
            shown: actor::NPC_KOKIRI_012_CHILD,
            english: "Fairy Fan's Soul",
            wakes: "the fairy fan",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulFairyFan,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::TrainingGroundKokiriSoul,
            actor: name::SOUL_TRAINING_GROUND_KOKIRI,
            shown: actor::NPC_KOKIRI_013_CHILD,
            english: "Training Ground Kokiri's Soul",
            wakes: "the training ground Kokiri",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulTrainingGroundKokiri,
        },
        rests: &[],
    },
];
