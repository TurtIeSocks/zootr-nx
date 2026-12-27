//! The crowds, a people or a trade to a soul, and the last few faces.

use oot_api::{Ability, Check};

use super::{Npc, check};
use crate::known::actor;
use crate::known::ours::name;
use crate::living::Soul;
use crate::settings::Setting;
use crate::vocab::Item;

pub(super) const PEOPLE: [Npc; 13] = [
    Npc {
        soul: Soul {
            item: Item::HylianGuardsSoul,
            actor: name::SOUL_HYLIAN_GUARDS,
            shown: actor::NPC_HYLIA_SOLDIER_003,
            english: "Hylian Guards' Soul",
            wakes: "the Hylian guards",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulHylianGuards,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::KokiriSoul,
            actor: name::SOUL_KOKIRI,
            // A boy's fringe hides his eyes, and a ghost of him has no face.
            shown: actor::NPC_KOKIRI_010_CHILD,
            english: "Kokiri's Soul",
            wakes: "the Kokiri",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulKokiri,
        },
        rests: &[
            check(Check::KFRockCircleReward),
            check(Check::KFWeedingYardReward),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::GerudoSoul,
            actor: name::SOUL_GERUDO,
            shown: actor::NPC_GERUDO_006,
            english: "Gerudo's Soul",
            wakes: "the Gerudo",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulGerudo,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::HyliansSoul,
            actor: name::SOUL_HYLIANS,
            shown: actor::NPC_HYLIA_066_CHILD,
            english: "Hylians' Soul",
            wakes: "the Hylians",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulHylians,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::GoronsSoul,
            actor: name::SOUL_GORONS,
            shown: actor::NPC_GORON_002_CHILD,
            english: "Gorons' Soul",
            wakes: "the Gorons",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulGorons,
        },
        rests: &[
            check(Check::FireTemple1FBigLavaRoomLowerOpenDoorChest),
            check(Check::FireTemple2FBoulderMazeShortcutChest),
            check(Check::FireTemple1FBigLavaRoomBlockedDoorChest),
            check(Check::FireTemple3FBoulderMazeSideRoomChest),
            check(Check::FireTemple1FNearBossChest),
            check(Check::FireTemple3FBoulderMazeLowerChest),
            check(Check::FireTemple3FBoulderMazeUpperChest),
            check(Check::FireTemple3FHighestGoronChest),
            check(Check::FireTemple1FBossKeyChest),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::ZorasSoul,
            actor: name::SOUL_ZORAS,
            shown: actor::NPC_ZORA_002,
            english: "Zoras' Soul",
            wakes: "the Zoras",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulZoras,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::IchiroSoul,
            actor: name::SOUL_ICHIRO,
            shown: actor::NPC_HYLIA_013_CHILD,
            english: "Ichiro's Soul",
            wakes: "Ichiro the carpenter",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulIchiro,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::JiroSoul,
            actor: name::SOUL_JIRO,
            shown: actor::NPC_HYLIA_014_CHILD,
            english: "Jiro's Soul",
            wakes: "Jiro the carpenter",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulJiro,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::SabooroSoul,
            actor: name::SOUL_SABOORO,
            shown: actor::NPC_HYLIA_015_CHILD,
            english: "Sabooro's Soul",
            wakes: "Sabooro the carpenter",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulSabooro,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::ShiroSoul,
            actor: name::SOUL_SHIRO,
            shown: actor::NPC_HYLIA_016_CHILD,
            english: "Shiro's Soul",
            wakes: "Shiro the carpenter",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulShiro,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::KaeporaSoul,
            actor: name::SOUL_KAEPORA,
            shown: actor::NPC_KAEPORA,
            english: "Kaepora Gaebora's Soul",
            wakes: "Kaepora Gaebora",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulKaepora,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::KnowItAllBrothersSoul,
            actor: name::SOUL_KNOW_IT_ALL_BROTHERS,
            shown: actor::NPC_KOKIRI_002_CHILD,
            english: "Know-It-All Brothers' Soul",
            wakes: "the know-it-all brothers",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulKnowItAllBrothers,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::HoneyAndDarlingSoul,
            actor: name::SOUL_HONEY_AND_DARLING,
            shown: actor::NPC_HYLIA_008_CHILD,
            english: "Honey and Darling's Soul",
            wakes: "Honey and Darling",
            setting: Setting::NpcSoulsOthers,
            word: Ability::SoulHoneyAndDarling,
        },
        rests: &[],
    },
];
