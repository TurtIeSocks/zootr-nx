//! The enemies whose souls a seed can shuffle (enemy souls spec): each
//! soul ([`crate::living`]) and the kinds of enemy it wakes. Logic asks it of
//! whatever beating one of them opens.

use oot_api::Ability;

use crate::known::{ActorName, actor, ours::name};
use crate::living::{self, Soul};
use crate::settings::Setting;
use crate::vocab::Item;

/// The toggle for each group of enemies' souls, in [`FOES`]' order.
pub const SETTINGS: [Setting; 1] = [Setting::EnemySoulsMiniBosses];

/// The enemies that share a soul.
#[derive(Clone, Copy)]
pub struct Foe {
    pub soul: Soul,
    /// Every actor it wakes, wherever the seed puts one.
    pub kinds: &'static [&'static ActorName],
}

/// Every enemy with a soul, in the order the tracker lists them.
pub const FOES: [Foe; 6] = [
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
