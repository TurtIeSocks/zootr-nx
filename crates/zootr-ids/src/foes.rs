//! The enemies whose souls a seed can shuffle (enemy souls spec): each
//! soul ([`crate::living`]) and the kinds of enemy it wakes. Logic asks it of
//! whatever beating one of them opens.

use oot_api::Ability;

use crate::known::{ActorName, actor, ours::name};
use crate::living::{self, Soul};
use crate::settings::Setting;
use crate::vocab::Item;

/// The toggle for each group of enemies' souls, in [`FOES`]' order.
pub const SETTINGS: [Setting; 2] = [Setting::EnemySoulsTough, Setting::EnemySoulsMiniBosses];

/// The enemies that share a soul.
#[derive(Clone, Copy)]
pub struct Foe {
    pub soul: Soul,
    /// Every actor it wakes, wherever the seed puts one.
    pub kinds: &'static [&'static ActorName],
}

/// Every enemy with a soul, in the order the tracker lists them.
pub const FOES: [Foe; 24] = [
    Foe {
        soul: Soul {
            item: Item::StalfosSoul,
            actor: name::SOUL_STALFOS,
            shown: actor::ENEMY_STALFOS,
            english: "Stalfos's Soul",
            wakes: "the Stalfos",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulStalfos,
        },
        kinds: &[
            actor::ENEMY_STALFOS,
            actor::ENEMY_STALFOS_WEAK,
            actor::ENEMY_STALFOS_FOR_CHILD,
            actor::ENEMY_STALFOS_ALWAYS_RESPAWN,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::WolfosSoul,
            actor: name::SOUL_WOLFOS,
            shown: actor::ENEMY_WOLFOS,
            english: "Wolfos's Soul",
            wakes: "the Wolfos and White Wolfos",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulWolfos,
        },
        kinds: &[actor::ENEMY_WOLFOS, actor::ENEMY_WOLFOS_WHITE],
    },
    Foe {
        soul: Soul {
            item: Item::LizalfosSoul,
            actor: name::SOUL_LIZALFOS,
            shown: actor::ENEMY_LIZALFOS,
            english: "Lizalfos's Soul",
            wakes: "the Lizalfos",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulLizalfos,
        },
        kinds: &[actor::ENEMY_LIZALFOS, actor::ENEMY_MIDDLE_BOSS_LIZALFOS],
    },
    Foe {
        soul: Soul {
            item: Item::DinolfosSoul,
            actor: name::SOUL_DINOLFOS,
            shown: actor::ENEMY_DINOLFOS,
            english: "Dinolfos's Soul",
            wakes: "the Dinolfos",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulDinolfos,
        },
        kinds: &[actor::ENEMY_DINOLFOS],
    },
    Foe {
        soul: Soul {
            item: Item::RedeadSoul,
            actor: name::SOUL_REDEAD,
            shown: actor::ENEMY_RE_DEAD,
            english: "ReDead's Soul",
            wakes: "the ReDeads",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulRedead,
        },
        kinds: &[
            actor::ENEMY_RE_DEAD,
            actor::ENEMY_RE_DEAD_ALWAYS_RESPAWN,
            actor::ENEMY_RE_DEAD_CLIMAX_ONLY,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::GibdoSoul,
            actor: name::SOUL_GIBDO,
            shown: actor::ENEMY_GIBDO,
            english: "Gibdo's Soul",
            wakes: "the Gibdos",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulGibdo,
        },
        kinds: &[actor::ENEMY_GIBDO],
    },
    Foe {
        soul: Soul {
            item: Item::LikeLikeSoul,
            actor: name::SOUL_LIKE_LIKE,
            shown: actor::ENEMY_LIKE_LIKE,
            english: "Like Like's Soul",
            wakes: "the Like Likes",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulLikeLike,
        },
        kinds: &[actor::ENEMY_LIKE_LIKE],
    },
    Foe {
        soul: Soul {
            item: Item::IronKnuckleSoul,
            actor: name::SOUL_IRON_KNUCKLE,
            shown: actor::ENEMY_IRON_KNUCKLE_SILVER,
            english: "Iron Knuckle's Soul",
            wakes: "the Iron Knuckles",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulIronKnuckle,
        },
        kinds: &[
            actor::ENEMY_IRON_KNUCKLE_SILVER,
            actor::ENEMY_IRON_KNUCKLE_WHITE,
            actor::ENEMY_IRON_KNUCKLE_BLACK,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::FreezardSoul,
            actor: name::SOUL_FREEZARD,
            shown: actor::ENEMY_FREEZARD,
            english: "Freezard's Soul",
            wakes: "the Freezards",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulFreezard,
        },
        kinds: &[actor::ENEMY_FREEZARD, actor::ENEMY_FREEZARD_FIXED],
    },
    Foe {
        soul: Soul {
            item: Item::TorchSlugSoul,
            actor: name::SOUL_TORCH_SLUG,
            shown: actor::ENEMY_TORCH_SLUG,
            english: "Torch Slug's Soul",
            wakes: "the Torch Slugs",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulTorchSlug,
        },
        kinds: &[actor::ENEMY_TORCH_SLUG],
    },
    Foe {
        soul: Soul {
            item: Item::DodongoSoul,
            actor: name::SOUL_DODONGO,
            shown: actor::ENEMY_DODONGO,
            english: "Dodongo's Soul",
            wakes: "the Dodongos",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulDodongo,
        },
        kinds: &[actor::ENEMY_DODONGO],
    },
    Foe {
        soul: Soul {
            item: Item::PeahatSoul,
            actor: name::SOUL_PEAHAT,
            shown: actor::ENEMY_PEAHAT,
            english: "Peahat's Soul",
            wakes: "the Peahats and their larvae",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulPeahat,
        },
        kinds: &[
            actor::ENEMY_PEAHAT,
            actor::ENEMY_PEAHAT_AIRCRAFT_CARRIER,
            actor::ENEMY_PEAHAT_LARVA_INDEPENDENT,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::MoblinSoul,
            actor: name::SOUL_MOBLIN,
            shown: actor::ENEMY_MOBLIN,
            english: "Moblin's Soul",
            wakes: "the Moblins",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulMoblin,
        },
        kinds: &[actor::ENEMY_MOBLIN, actor::ENEMY_MOBLIN_CLUB],
    },
    Foe {
        soul: Soul {
            item: Item::WallmasterSoul,
            actor: name::SOUL_WALLMASTER,
            shown: actor::ENEMY_WALLMASTER,
            english: "Wallmaster's Soul",
            wakes: "the Wallmasters",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulWallmaster,
        },
        kinds: &[actor::ENEMY_WALLMASTER],
    },
    Foe {
        soul: Soul {
            item: Item::FloormasterSoul,
            actor: name::SOUL_FLOORMASTER,
            shown: actor::ENEMY_FLOORMASTER,
            english: "Floormaster's Soul",
            wakes: "the Floormasters",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulFloormaster,
        },
        kinds: &[actor::ENEMY_FLOORMASTER, actor::ENEMY_FLOORMASTER_TRUTH],
    },
    Foe {
        soul: Soul {
            item: Item::ArmosSoul,
            actor: name::SOUL_ARMOS,
            shown: actor::ENEMY_AMOS,
            english: "Armos's Soul",
            wakes: "the Armos",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulArmos,
        },
        kinds: &[actor::ENEMY_AMOS, actor::ENEMY_AMOS_ALWAYS_RESPAWN],
    },
    Foe {
        soul: Soul {
            item: Item::AnubisSoul,
            actor: name::SOUL_ANUBIS,
            shown: actor::ENEMY_ANUBIS,
            english: "Anubis's Soul",
            wakes: "the Anubis",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulAnubis,
        },
        kinds: &[actor::ENEMY_ANUBIS],
    },
    Foe {
        soul: Soul {
            item: Item::BeamosSoul,
            actor: name::SOUL_BEAMOS,
            shown: actor::ENEMY_BEAMOS,
            english: "Beamos's Soul",
            wakes: "the Beamos",
            setting: Setting::EnemySoulsTough,
            word: Ability::SoulBeamos,
        },
        kinds: &[actor::ENEMY_BEAMOS, actor::ENEMY_BEAMOS_FOR_HIGH_PLACE],
    },
    Foe {
        soul: Soul {
            item: Item::DarkLinkSoul,
            actor: name::SOUL_DARK_LINK,
            shown: actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
            english: "Dark Link's Soul",
            wakes: "Dark Link",
            setting: Setting::EnemySoulsMiniBosses,
            word: Ability::SoulDarkLink,
        },
        kinds: &[actor::ENEMY_MIDDLE_BOSS_DARK_LINK],
    },
    Foe {
        soul: Soul {
            item: Item::BigOctoSoul,
            actor: name::SOUL_BIG_OCTO,
            shown: actor::ENEMY_MIDDLE_BOSS_BIG_OCTO,
            english: "Big Octo's Soul",
            wakes: "Big Octo",
            setting: Setting::EnemySoulsMiniBosses,
            word: Ability::SoulBigOcto,
        },
        kinds: &[actor::ENEMY_MIDDLE_BOSS_BIG_OCTO],
    },
    Foe {
        soul: Soul {
            item: Item::FlareDancerSoul,
            actor: name::SOUL_FLARE_DANCER,
            // Its core has no head: the fire around it does.
            shown: actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER_FIRE_BODY,
            english: "Flare Dancer's Soul",
            wakes: "the Flare Dancers",
            setting: Setting::EnemySoulsMiniBosses,
            word: Ability::SoulFlareDancer,
        },
        kinds: &[actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER],
    },
    Foe {
        soul: Soul {
            item: Item::DeadHandSoul,
            actor: name::SOUL_DEAD_HAND,
            shown: actor::ENEMY_DEAD_HAND,
            english: "Dead Hand's Soul",
            wakes: "Dead Hand",
            setting: Setting::EnemySoulsMiniBosses,
            word: Ability::SoulDeadHand,
        },
        kinds: &[actor::ENEMY_DEAD_HAND, actor::ENEMY_DEAD_HAND_HAND],
    },
    Foe {
        soul: Soul {
            item: Item::PoeSistersSoul,
            actor: name::SOUL_POE_SISTERS,
            shown: actor::ENEMY_MIDDLE_BOSS_POE_MEG,
            english: "Poe Sisters' Soul",
            wakes: "the Poe Sisters",
            setting: Setting::EnemySoulsMiniBosses,
            word: Ability::SoulPoeSisters,
        },
        kinds: &[
            actor::ENEMY_POE_JOELLE,
            actor::ENEMY_POE_BETH,
            actor::ENEMY_POE_AMY,
            actor::ENEMY_MIDDLE_BOSS_POE_MEG,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::GerudoThiefSoul,
            actor: name::SOUL_GERUDO_THIEF,
            shown: actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF,
            english: "Gerudo Thief's Soul",
            wakes: "the thieves at the carpenters' cells",
            setting: Setting::EnemySoulsMiniBosses,
            word: Ability::SoulGerudoThief,
        },
        kinds: &[
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_02,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_03,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_04,
        ],
    },
];

/// The soul that wakes the enemy `kind`. Nabooru's Iron Knuckle is Nabooru
/// herself, so it waits for hers.
pub fn soul_of(kind: &str) -> Option<&'static Soul> {
    if *kind == **actor::ENEMY_MIDDLE_BOSS_IRON_KNUCKLE_NABOORU {
        return living::soul_of(name::SOUL_NABOORU);
    }
    let foe = FOES
        .iter()
        .find(|f| f.kinds.iter().any(|k| ***k == *kind))?;
    living::soul_of(foe.soul.actor)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn each_kind_has_one_soul() {
        let kinds: Vec<&str> = FOES
            .iter()
            .flat_map(|f| f.kinds.iter().map(|k| k.get()))
            .collect();
        assert_eq!(kinds.iter().collect::<BTreeSet<_>>().len(), kinds.len());
        for f in &FOES {
            for kind in f.kinds {
                assert_eq!(soul_of(kind).unwrap().item, f.soul.item, "{kind}");
            }
            assert!(SETTINGS.contains(&f.soul.setting), "{}", f.soul.english);
        }
    }
}
