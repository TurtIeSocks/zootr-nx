//! The people with a game to play.

use oot_api::{Ability, Check};

use super::{Npc, check, item};
use crate::known::actor;
use crate::known::ours::name;
use crate::living::Soul;
use crate::settings::Setting;
use crate::vocab::Item;

pub(super) const PEOPLE: [Npc; 8] = [
    Npc {
        soul: Soul {
            item: Item::ShootingGalleryManSoul,
            actor: name::SOUL_SHOOTING_GALLERY_MAN,
            shown: actor::NPC_HYLIA_019_SHOP_CHILD,
            english: "Shooting Gallery Man's Soul",
            wakes: "the man at the shooting galleries",
            setting: Setting::NpcSoulsGames,
            word: Ability::SoulShootingGalleryMan,
        },
        rests: &[
            check(Check::MarketShootingGalleryReward),
            check(Check::KakShootingGalleryReward),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::BowlingLadySoul,
            actor: name::SOUL_BOWLING_LADY,
            shown: actor::NPC_HYLIA_067_SHOP_CHILD,
            english: "Bowling Lady's Soul",
            wakes: "the Bombchu Bowling lady",
            setting: Setting::NpcSoulsGames,
            word: Ability::SoulBowlingLady,
        },
        rests: &[
            check(Check::MarketBombchuBowlingBombchus),
            check(Check::MarketBombchuBowlingFirstPrize),
            check(Check::MarketBombchuBowlingSecondPrize),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::ChestGameManSoul,
            actor: name::SOUL_CHEST_GAME_MAN,
            shown: actor::NPC_HYLIA_022_SHOP_CHILD,
            english: "Chest Game Man's Soul",
            wakes: "the man at the Treasure Chest Shop",
            setting: Setting::NpcSoulsGames,
            word: Ability::SoulChestGameMan,
        },
        rests: &[check(Check::MarketTreasureChestGameReward)],
    },
    Npc {
        soul: Soul {
            item: Item::DivingZoraSoul,
            actor: name::SOUL_DIVING_ZORA,
            shown: actor::NPC_ZORA_001,
            english: "Diving Zora's Soul",
            wakes: "the Zora with the diving game",
            setting: Setting::NpcSoulsGames,
            word: Ability::SoulDivingZora,
        },
        rests: &[check(Check::ZDDivingMinigame), item(Item::SilverScale)],
    },
    // The way through his race's course asks it too.
    Npc {
        soul: Soul {
            item: Item::DampeSoul,
            actor: name::SOUL_DAMPE,
            shown: actor::NPC_HYLIA_DAMPE_001,
            english: "Dampé's Soul",
            wakes: "Dampé, alive and dead",
            setting: Setting::NpcSoulsGames,
            word: Ability::SoulDampe,
        },
        rests: &[
            check(Check::GraveyardDampeGravediggingTour),
            check(Check::GraveyardDampeRaceHookshotChest),
            check(Check::GraveyardDampeRaceHeartPieceChest),
            check(Check::GraveyardDampeRaceRupee1),
            check(Check::GraveyardDampeRaceRupee2),
            check(Check::GraveyardDampeRaceRupee3),
            check(Check::GraveyardDampeRaceRupee4),
            check(Check::GraveyardDampeRaceRupee5),
            check(Check::GraveyardDampeRaceRupee6),
            check(Check::GraveyardDampeRaceRupee7),
            check(Check::GraveyardDampeRaceRupee8),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::ArcheryGerudoSoul,
            actor: name::SOUL_ARCHERY_GERUDO,
            shown: actor::NPC_GERUDO_008,
            english: "Archery Gerudo's Soul",
            wakes: "the Gerudo with the horseback archery",
            setting: Setting::NpcSoulsGames,
            word: Ability::SoulArcheryGerudo,
        },
        rests: &[check(Check::GFHBA750Points), check(Check::GFHBA1400Points)],
    },
    Npc {
        soul: Soul {
            item: Item::FishingManSoul,
            actor: name::SOUL_FISHING_MAN,
            shown: actor::NPC_HYLIA_FISHMAN_001_CHILD,
            english: "Fishing Man's Soul",
            wakes: "the man at the fishing pond",
            setting: Setting::NpcSoulsGames,
            word: Ability::SoulFishingMan,
        },
        rests: &[
            check(Check::LHChildFishing),
            check(Check::LHAdultFishing),
            check(Check::LHFishermansHat),
            check(Check::LHChildPondBass1),
            check(Check::LHChildPondBass2),
            check(Check::LHChildPondBass3),
            check(Check::LHChildPondBass4),
            check(Check::LHChildPondBass5),
            check(Check::LHChildPondBass6),
            check(Check::LHChildPondBass7),
            check(Check::LHChildPondBass8),
            check(Check::LHChildPondBass9),
            check(Check::LHChildPondBass10),
            check(Check::LHChildPondBass11),
            check(Check::LHChildPondBass12),
            check(Check::LHChildPondBass13),
            check(Check::LHChildPondBass14),
            check(Check::LHChildPondBass15),
            check(Check::LHChildPondBass16),
            check(Check::LHChildPondBass17),
            check(Check::LHChildPondBass18),
            check(Check::LHChildPondLoach),
            check(Check::LHAdultPondBass1),
            check(Check::LHAdultPondBass2),
            check(Check::LHAdultPondBass3),
            check(Check::LHAdultPondBass4),
            check(Check::LHAdultPondBass5),
            check(Check::LHAdultPondBass6),
            check(Check::LHAdultPondBass7),
            check(Check::LHAdultPondBass8),
            check(Check::LHAdultPondBass9),
            check(Check::LHAdultPondBass10),
            check(Check::LHAdultPondBass11),
            check(Check::LHAdultPondBass12),
            check(Check::LHAdultPondBass13),
            check(Check::LHAdultPondBass14),
            check(Check::LHAdultPondBass15),
            check(Check::LHAdultPondBass16),
            check(Check::LHAdultPondBass17),
            check(Check::LHAdultPondBass18),
            check(Check::LHAdultPondLoach),
        ],
    },
    // The scrub at the Lost Woods target: his game starts by shooting the
    // target, not by talk.
    Npc {
        soul: Soul {
            item: Item::LostWoodsTargetSoul,
            actor: name::SOUL_LOST_WOODS_TARGET,
            shown: actor::NPC_SCRUB_DEKU_TARGET_PRACTICE,
            english: "Lost Woods Target Scrub's Soul",
            wakes: "the Deku scrub at the Lost Woods target",
            setting: Setting::NpcSoulsGames,
            word: Ability::SoulLostWoodsTarget,
        },
        rests: &[check(Check::LWTargetInWoods)],
    },
];
