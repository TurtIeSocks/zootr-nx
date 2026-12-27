//! The enemies whose souls a seed can shuffle (enemy souls spec): each
//! soul ([`crate::living`]) and the kinds of enemy it wakes. Logic asks it of
//! whatever beating one of them opens.

use oot_api::Ability;

use crate::known::{ActorName, actor, ours::name};
use crate::living::{self, Soul};
use crate::settings::Setting;
use crate::vocab::Item;

/// The toggle for each group of enemies' souls, in [`FOES`]' order.
pub const SETTINGS: [Setting; 3] = [
    Setting::EnemySoulsSmall,
    Setting::EnemySoulsTough,
    Setting::EnemySoulsMiniBosses,
];

/// The souls no rule asks for under any Archipelago option, in [`FOES`]'
/// order: Link starts with the first of them when a world's pool is short.
/// The export checks it against its rules.
pub const IDLE: [Item; 14] = [
    Item::GuaySoul,
    Item::TektiteSoul,
    Item::DekuBabaSoul,
    Item::LeeverSoul,
    Item::OctorokSoul,
    Item::StalchildSoul,
    Item::ShellBladeSoul,
    Item::BiriSoul,
    Item::BariSoul,
    Item::TailpasaranSoul,
    Item::DodongoSoul,
    Item::PeahatSoul,
    Item::MoblinSoul,
    Item::WallmasterSoul,
];

/// The enemies that share a soul.
#[derive(Clone, Copy)]
pub struct Foe {
    pub soul: Soul,
    /// Every actor it wakes, wherever the seed puts one.
    pub kinds: &'static [&'static ActorName],
}

/// Every enemy with a soul, in the order the tracker lists them.
pub const FOES: [Foe; 46] = [
    Foe {
        soul: Soul {
            item: Item::KeeseSoul,
            actor: name::SOUL_KEESE,
            shown: actor::ENEMY_KEESE,
            english: "Keese's Soul",
            wakes: "the Keese",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulKeese,
        },
        kinds: &[
            actor::ENEMY_KEESE,
            actor::ENEMY_KEESE_FIRE,
            actor::ENEMY_KEESE_ICE,
            actor::ENEMY_KEESE_TRUTH,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::GuaySoul,
            actor: name::SOUL_GUAY,
            shown: actor::ENEMY_GUAY,
            english: "Guay's Soul",
            wakes: "the Guays",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulGuay,
        },
        kinds: &[actor::ENEMY_GUAY_FIXED],
    },
    Foe {
        soul: Soul {
            item: Item::SkulltulaSoul,
            actor: name::SOUL_SKULLTULA,
            shown: actor::ENEMY_SKULLTULA,
            english: "Skulltula's Soul",
            wakes: "the Skulltulas",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulSkulltula,
        },
        kinds: &[actor::ENEMY_SKULLTULA, actor::ENEMY_SKULLTULA_TRUTH],
    },
    Foe {
        soul: Soul {
            item: Item::SkullwalltulaSoul,
            actor: name::SOUL_SKULLWALLTULA,
            shown: actor::ENEMY_SKULLWALLTULA,
            english: "Skullwalltula's Soul",
            wakes: "the Skullwalltulas",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulSkullwalltula,
        },
        kinds: &[actor::ENEMY_SKULLWALLTULA],
    },
    Foe {
        soul: Soul {
            item: Item::GoldSkulltulaSoul,
            actor: name::SOUL_GOLD_SKULLTULA,
            shown: actor::ENEMY_SKULLTULA_GOLD,
            english: "Gold Skulltula's Soul",
            wakes: "the Gold Skulltulas",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulGoldSkulltula,
        },
        kinds: &[actor::ENEMY_SKULLTULA_GOLD],
    },
    Foe {
        soul: Soul {
            item: Item::TektiteSoul,
            actor: name::SOUL_TEKTITE,
            shown: actor::ENEMY_TEKTITE_RED,
            english: "Tektite's Soul",
            wakes: "the Tektites",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulTektite,
        },
        kinds: &[actor::ENEMY_TEKTITE_RED, actor::ENEMY_TEKTITE_BLUE],
    },
    Foe {
        soul: Soul {
            item: Item::DekuBabaSoul,
            actor: name::SOUL_DEKU_BABA,
            shown: actor::ENEMY_DEKUBABA,
            english: "Deku Baba's Soul",
            wakes: "the Deku Babas",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulDekuBaba,
        },
        kinds: &[actor::ENEMY_DEKUBABA, actor::ENEMY_DEKUBABA_WITHERED],
    },
    Foe {
        soul: Soul {
            item: Item::DekuScrubSoul,
            actor: name::SOUL_DEKU_SCRUB,
            shown: actor::ENEMY_SCRUB_DEKU,
            english: "Deku Scrub's Soul",
            wakes: "the Deku Scrubs that fight",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulDekuScrub,
        },
        kinds: &[
            actor::ENEMY_SCRUB_DEKU,
            actor::ENEMY_SCRUB_DEKU_BROTHERS,
            actor::ENEMY_SCRUB_MAD,
            actor::ENEMY_SCRUB_DEKU_LEAF,
            actor::ENEMY_SCRUB_MAD_LEAF,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::LeeverSoul,
            actor: name::SOUL_LEEVER,
            shown: actor::ENEMY_LEEVER,
            english: "Leever's Soul",
            wakes: "the Leevers",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulLeever,
        },
        kinds: &[actor::ENEMY_LEEVER_FIXED],
    },
    Foe {
        soul: Soul {
            item: Item::OctorokSoul,
            actor: name::SOUL_OCTOROK,
            shown: actor::ENEMY_OCTOROK,
            english: "Octorok's Soul",
            wakes: "the Octoroks",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulOctorok,
        },
        kinds: &[actor::ENEMY_OCTOROK],
    },
    Foe {
        soul: Soul {
            item: Item::ShabomSoul,
            actor: name::SOUL_SHABOM,
            shown: actor::ENEMY_SHABOM,
            english: "Shabom's Soul",
            wakes: "the Shaboms",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulShabom,
        },
        kinds: &[actor::ENEMY_SHABOM, actor::ENEMY_SHABOM_ALWAYS_RESPAWN],
    },
    Foe {
        soul: Soul {
            item: Item::BubbleSoul,
            actor: name::SOUL_BUBBLE,
            shown: actor::ENEMY_BUBBLE_BLUE,
            english: "Bubble's Soul",
            wakes: "the Bubbles",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulBubble,
        },
        kinds: &[
            actor::ENEMY_BUBBLE_BLUE,
            actor::ENEMY_BUBBLE_RED,
            actor::ENEMY_BUBBLE_GREEN,
            actor::ENEMY_BUBBLE_GREEN_BIG,
            actor::ENEMY_BUBBLE_WHITE,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::StalchildSoul,
            actor: name::SOUL_STALCHILD,
            shown: actor::ENEMY_STALCHILD,
            english: "Stalchild's Soul",
            wakes: "the Stalchildren",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulStalchild,
        },
        // The game makes them as Link walks, and no map places one.
        kinds: &[],
    },
    Foe {
        soul: Soul {
            item: Item::PoeSoul,
            actor: name::SOUL_POE,
            shown: actor::ENEMY_POE,
            english: "Poe's Soul",
            wakes: "the Poes and Big Poes",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulPoe,
        },
        kinds: &[
            actor::ENEMY_POE,
            actor::ENEMY_POE_HYRULE,
            actor::ENEMY_POE_BIG,
        ],
    },
    Foe {
        soul: Soul {
            item: Item::SpikeSoul,
            actor: name::SOUL_SPIKE,
            shown: actor::ENEMY_SPIKE,
            english: "Spike's Soul",
            wakes: "the Spikes",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulSpike,
        },
        kinds: &[actor::ENEMY_SPIKE],
    },
    Foe {
        soul: Soul {
            item: Item::ShellBladeSoul,
            actor: name::SOUL_SHELL_BLADE,
            shown: actor::ENEMY_SHELL_BLADE,
            english: "Shell Blade's Soul",
            wakes: "the Shell Blades",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulShellBlade,
        },
        kinds: &[actor::ENEMY_SHELL_BLADE],
    },
    Foe {
        soul: Soul {
            item: Item::StingerSoul,
            actor: name::SOUL_STINGER,
            shown: actor::ENEMY_STINGER,
            english: "Stinger's Soul",
            wakes: "the Stingers",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulStinger,
        },
        kinds: &[actor::ENEMY_STINGER, actor::ENEMY_STINGER_UNDER_WATER],
    },
    Foe {
        soul: Soul {
            item: Item::BiriSoul,
            actor: name::SOUL_BIRI,
            shown: actor::ENEMY_BIRI,
            english: "Biri's Soul",
            wakes: "the Biri",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulBiri,
        },
        kinds: &[actor::ENEMY_BIRI],
    },
    Foe {
        soul: Soul {
            item: Item::BariSoul,
            actor: name::SOUL_BARI,
            shown: actor::ENEMY_BARI,
            english: "Bari's Soul",
            wakes: "the Bari",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulBari,
        },
        kinds: &[actor::ENEMY_BARI],
    },
    Foe {
        soul: Soul {
            item: Item::TailpasaranSoul,
            actor: name::SOUL_TAILPASARAN,
            shown: actor::ENEMY_TAILPASARAN,
            english: "Tailpasaran's Soul",
            wakes: "the Tailpasarans",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulTailpasaran,
        },
        kinds: &[actor::ENEMY_TAILPASARAN],
    },
    Foe {
        soul: Soul {
            item: Item::BabyDodongoSoul,
            actor: name::SOUL_BABY_DODONGO,
            shown: actor::ENEMY_BABY_DODONGO,
            english: "Baby Dodongo's Soul",
            wakes: "the Baby Dodongos",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulBabyDodongo,
        },
        kinds: &[actor::ENEMY_BABY_DODONGO],
    },
    Foe {
        soul: Soul {
            item: Item::ParasiticTentacleSoul,
            actor: name::SOUL_PARASITIC_TENTACLE,
            shown: actor::ENEMY_TENTACLE_RED,
            english: "Parasitic Tentacle's Soul",
            wakes: "the Parasitic Tentacles",
            setting: Setting::EnemySoulsSmall,
            word: Ability::SoulParasiticTentacle,
        },
        kinds: &[
            actor::ENEMY_TENTACLE_RED,
            actor::ENEMY_TENTACLE_GREEN,
            actor::ENEMY_TENTACLE_BLUE,
        ],
    },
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
