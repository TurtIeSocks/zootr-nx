//! Enemies whose first defeat is a check. Each group is one of the enemy
//! souls' ([`crate::foes`]), less what's left out: a Gerudo Thief already
//! drops her key, and Dead Hand's hands go when he does.

use super::{DROP, Kind};
use crate::checks::ItemCheck;
use crate::known::{ActorName, ItemName, actor, item};

/// The mini-bosses: Dead Hand (two), the Flare Dancers (two), the four Poe
/// Sisters, Big Octo and Dark Link.
pub const MINI_BOSSES: Kind = Kind {
    actors: &[
        actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
        actor::ENEMY_MIDDLE_BOSS_BIG_OCTO,
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER,
        actor::ENEMY_DEAD_HAND,
        actor::ENEMY_POE_JOELLE,
        actor::ENEMY_POE_BETH,
        actor::ENEMY_POE_AMY,
        actor::ENEMY_MIDDLE_BOSS_POE_MEG,
    ],
    item: None,
    filler: None,
    field: DROP,
    // What beats it is its placement's (`logic::added::kind_need`).
    needs: None,
    named: None,
};

/// Every kind of enemy that's a check.
pub const FOES: [&Kind; 1] = [&MINI_BOSSES];

/// What each enemy leaves most often in the vanilla game, which is what it
/// brings to the pool. Dark Link leaves nothing, so he brings a Green Rupee.
const DROPS: [(&ActorName, &ItemName); 8] = [
    (actor::ENEMY_MIDDLE_BOSS_DARK_LINK, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_MIDDLE_BOSS_BIG_OCTO, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_DEAD_HAND, item::OBJ_MAGIC_JAR_SMALL),
    (actor::ENEMY_POE_JOELLE, item::OBJ_ARROW_BUNDLE_SMALL),
    (actor::ENEMY_POE_BETH, item::OBJ_ARROW_BUNDLE_SMALL),
    (actor::ENEMY_POE_AMY, item::OBJ_ARROW_BUNDLE_SMALL),
    (
        actor::ENEMY_MIDDLE_BOSS_POE_MEG,
        item::OBJ_ARROW_BUNDLE_SMALL,
    ),
];

/// What the enemy `actor` brings to the pool, if it's a check.
pub(super) fn drop_of(actor: &str) -> Option<&'static ItemName> {
    let (_, item) = DROPS.iter().find(|(a, _)| **a == *actor)?;
    Some(item)
}

/// Whether the enemy `actor` is of a kind that can be a check.
pub fn is_foe(actor: &str) -> bool {
    FOES.iter().any(|k| k.places(actor))
}

/// Whether `check` is an enemy's.
pub fn holds(check: &ItemCheck) -> bool {
    FOES.iter().any(|k| k.holds(check))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::foes;
    use crate::settings::Setting;

    #[test]
    fn a_group_is_its_souls_enemies_less_the_ones_left_out() {
        const OUT: [&ActorName; 5] = [
            actor::ENEMY_DEAD_HAND_HAND,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_02,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_03,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_04,
        ];
        let names = |of: &[&ActorName]| of.iter().map(|a| a.get()).collect::<BTreeSet<_>>();
        for (kind, souls) in [(&MINI_BOSSES, Setting::EnemySoulsMiniBosses)] {
            let mut group = names(kind.actors);
            assert!(group.iter().all(|a| drop_of(a).is_some()));
            group.extend(names(&OUT));
            let souled: Vec<&ActorName> = (foes::FOES.iter())
                .filter(|f| f.soul.setting == souls)
                .flat_map(|f| f.kinds.iter().copied())
                .collect();
            assert_eq!(group, names(&souled));
        }
    }
}
