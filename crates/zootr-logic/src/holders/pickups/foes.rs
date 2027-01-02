//! Enemies whose first defeat is a check. Each group is one of the enemy
//! souls' ([`crate::foes`]), less what's left out: a Gerudo Thief already
//! drops her key, and Dead Hand's hands go when he does.

use super::{DROP, Kind};
use crate::checks::ItemCheck;
use crate::known::{ActorName, ItemName, actor, item};
use crate::settings::{NewGame, Setting};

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

/// The small ones, less the Gold Skulltulas (checks of their own), the Deku
/// Tree's scrubs, whose puzzle pays for them, the piles of leaves some
/// scrubs hide in, the Big Poes, whose drop is the soul the Poe collector
/// buys, and the Gohma eggs, whose larva is what Link beats.
pub const SMALL: Kind = Kind {
    actors: &[
        actor::ENEMY_BABY_DODONGO,
        actor::ENEMY_BARI,
        actor::ENEMY_BIRI,
        actor::ENEMY_BUBBLE_BLUE,
        actor::ENEMY_BUBBLE_GREEN,
        actor::ENEMY_BUBBLE_GREEN_BIG,
        actor::ENEMY_BUBBLE_RED,
        actor::ENEMY_BUBBLE_WHITE,
        actor::ENEMY_DEKUBABA,
        actor::ENEMY_DEKUBABA_WITHERED,
        actor::ENEMY_GUAY_FIXED,
        actor::ENEMY_KEESE,
        actor::ENEMY_KEESE_FIRE,
        actor::ENEMY_KEESE_ICE,
        actor::ENEMY_KEESE_TRUTH,
        actor::ENEMY_LEEVER_FIXED,
        actor::ENEMY_OCTOROK,
        actor::ENEMY_POE,
        actor::ENEMY_POE_HYRULE,
        actor::ENEMY_SCRUB_MAD,
        actor::ENEMY_SHABOM,
        actor::ENEMY_SHABOM_ALWAYS_RESPAWN,
        actor::ENEMY_SHELL_BLADE,
        actor::ENEMY_SKULLTULA,
        actor::ENEMY_SKULLTULA_TRUTH,
        actor::ENEMY_SKULLWALLTULA,
        actor::ENEMY_SPIKE,
        actor::ENEMY_STINGER,
        actor::ENEMY_STINGER_UNDER_WATER,
        actor::ENEMY_TAILPASARAN,
        actor::ENEMY_TEKTITE_BLUE,
        actor::ENEMY_TEKTITE_RED,
        actor::ENEMY_TENTACLE_BLUE,
        actor::ENEMY_TENTACLE_GREEN,
        actor::ENEMY_TENTACLE_RED,
    ],
    ..MINI_BOSSES
};

/// The tough ones, less those a scene brings on: the ReDeads and Stalfos
/// Link runs from as Ganon's Castle falls.
pub const TOUGH: Kind = Kind {
    actors: &[
        actor::ENEMY_AMOS,
        actor::ENEMY_AMOS_ALWAYS_RESPAWN,
        actor::ENEMY_ANUBIS,
        actor::ENEMY_BEAMOS,
        actor::ENEMY_BEAMOS_FOR_HIGH_PLACE,
        actor::ENEMY_DINOLFOS,
        actor::ENEMY_DODONGO,
        actor::ENEMY_FLOORMASTER,
        actor::ENEMY_FLOORMASTER_TRUTH,
        actor::ENEMY_FREEZARD,
        actor::ENEMY_FREEZARD_FIXED,
        actor::ENEMY_GIBDO,
        actor::ENEMY_IRON_KNUCKLE_BLACK,
        actor::ENEMY_IRON_KNUCKLE_SILVER,
        actor::ENEMY_IRON_KNUCKLE_WHITE,
        actor::ENEMY_LIKE_LIKE,
        actor::ENEMY_LIZALFOS,
        actor::ENEMY_MIDDLE_BOSS_LIZALFOS,
        actor::ENEMY_MOBLIN,
        actor::ENEMY_MOBLIN_CLUB,
        actor::ENEMY_PEAHAT,
        actor::ENEMY_PEAHAT_AIRCRAFT_CARRIER,
        actor::ENEMY_PEAHAT_LARVA_INDEPENDENT,
        actor::ENEMY_RE_DEAD,
        actor::ENEMY_RE_DEAD_ALWAYS_RESPAWN,
        actor::ENEMY_STALFOS,
        actor::ENEMY_STALFOS_FOR_CHILD,
        actor::ENEMY_STALFOS_WEAK,
        actor::ENEMY_TORCH_SLUG,
        actor::ENEMY_WALLMASTER,
        actor::ENEMY_WOLFOS,
        actor::ENEMY_WOLFOS_WHITE,
    ],
    ..MINI_BOSSES
};

/// Every kind of enemy that's a check, and the setting that makes it one.
const GROUPS: [(Setting, &Kind); 3] = [
    (Setting::EnemyDropsSmall, &SMALL),
    (Setting::EnemyDropsTough, &TOUGH),
    (Setting::EnemyDropsMiniBosses, &MINI_BOSSES),
];

/// Every kind of enemy that's a check.
pub fn all() -> impl Iterator<Item = &'static Kind> {
    GROUPS.into_iter().map(|(_, kind)| kind)
}

/// The kinds of enemy that are checks in `new_game`.
pub fn on(new_game: &NewGame) -> impl Iterator<Item = &'static Kind> {
    let on = |(id, kind): (Setting, _)| new_game.on.has(id).then_some(kind);
    GROUPS.into_iter().filter_map(on)
}

/// What each enemy leaves most often in the vanilla game, which is what it
/// brings to the pool. One that leaves nothing brings a Green Rupee: Dark
/// Link, Dodongo's Cavern's Lizalfos, the Anubises, the Spirit Temple's
/// returning Armos, the Baris and the tentacles. So does a Poe, whose spirit
/// only fits a bottle.
const DROPS: [(&ActorName, &ItemName); 75] = [
    (actor::ENEMY_BABY_DODONGO, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_BARI, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_BIRI, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_BUBBLE_BLUE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_BUBBLE_GREEN, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_BUBBLE_GREEN_BIG, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_BUBBLE_RED, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_BUBBLE_WHITE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_DEKUBABA, item::OBJ_DEKU_NUT),
    (actor::ENEMY_DEKUBABA_WITHERED, item::OBJ_DEKU_NUT),
    (actor::ENEMY_GUAY_FIXED, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_KEESE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_KEESE_FIRE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_KEESE_ICE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_KEESE_TRUTH, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_LEEVER_FIXED, item::OBJ_MAGIC_JAR_SMALL),
    (actor::ENEMY_OCTOROK, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_POE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_POE_HYRULE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_SCRUB_MAD, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_SHABOM, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_SHABOM_ALWAYS_RESPAWN, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_SHELL_BLADE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_SKULLTULA, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_SKULLTULA_TRUTH, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_SKULLWALLTULA, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_SPIKE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_STINGER, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_STINGER_UNDER_WATER, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_TAILPASARAN, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_TEKTITE_BLUE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_TEKTITE_RED, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_TENTACLE_BLUE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_TENTACLE_GREEN, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_TENTACLE_RED, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_AMOS, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_AMOS_ALWAYS_RESPAWN, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_ANUBIS, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_BEAMOS, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_BEAMOS_FOR_HIGH_PLACE, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_DINOLFOS, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_DODONGO, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_FLOORMASTER, item::OBJ_MAGIC_JAR_SMALL),
    (actor::ENEMY_FLOORMASTER_TRUTH, item::OBJ_MAGIC_JAR_SMALL),
    (actor::ENEMY_FREEZARD, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_FREEZARD_FIXED, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_GIBDO, item::OBJ_MAGIC_JAR_SMALL),
    (actor::ENEMY_IRON_KNUCKLE_BLACK, item::OBJ_RUPEE_RED),
    (actor::ENEMY_IRON_KNUCKLE_SILVER, item::OBJ_RUPEE_RED),
    (actor::ENEMY_IRON_KNUCKLE_WHITE, item::OBJ_RUPEE_RED),
    (actor::ENEMY_LIKE_LIKE, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_LIZALFOS, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_MIDDLE_BOSS_LIZALFOS, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_MOBLIN, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_MOBLIN_CLUB, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_PEAHAT, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_PEAHAT_AIRCRAFT_CARRIER, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_PEAHAT_LARVA_INDEPENDENT, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_RE_DEAD, item::OBJ_MAGIC_JAR_SMALL),
    (
        actor::ENEMY_RE_DEAD_ALWAYS_RESPAWN,
        item::OBJ_MAGIC_JAR_SMALL,
    ),
    (actor::ENEMY_STALFOS, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_STALFOS_FOR_CHILD, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_STALFOS_WEAK, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_TORCH_SLUG, item::OBJ_MAGIC_JAR_SMALL),
    (actor::ENEMY_WALLMASTER, item::OBJ_RUPEE_BLUE),
    (actor::ENEMY_WOLFOS, item::OBJ_RUPEE_GREEN),
    (actor::ENEMY_WOLFOS_WHITE, item::OBJ_RUPEE_GREEN),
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
    all().any(|k| k.places(actor))
}

/// Whether `check` is an enemy's.
pub fn holds(check: &ItemCheck) -> bool {
    all().any(|k| k.holds(check))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::foes;

    #[test]
    fn a_group_is_its_souls_enemies_less_the_ones_left_out() {
        const OUT: [&ActorName; 14] = [
            actor::ENEMY_DEAD_HAND_HAND,
            actor::ENEMY_GOHMA_EGG,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_02,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_03,
            actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_04,
            actor::ENEMY_POE_BIG,
            actor::ENEMY_RE_DEAD_CLIMAX_ONLY,
            actor::ENEMY_SCRUB_DEKU,
            actor::ENEMY_SCRUB_DEKU_BROTHERS,
            actor::ENEMY_SCRUB_DEKU_LEAF,
            actor::ENEMY_SCRUB_MAD_LEAF,
            actor::ENEMY_SKULLTULA_GOLD,
            actor::ENEMY_STALFOS_ALWAYS_RESPAWN,
        ];
        let names = |of: &[&ActorName]| of.iter().map(|a| a.get()).collect::<BTreeSet<_>>();
        let out = names(&OUT);
        for (kind, souls) in [
            (&SMALL, Setting::EnemySoulsSmall),
            (&TOUGH, Setting::EnemySoulsTough),
            (&MINI_BOSSES, Setting::EnemySoulsMiniBosses),
        ] {
            let group = names(kind.actors);
            assert!(group.iter().all(|a| drop_of(a).is_some()));
            let souled: Vec<&ActorName> = (foes::FOES.iter())
                .filter(|f| f.soul.setting == souls)
                .flat_map(|f| f.kinds.iter().copied())
                .collect();
            assert_eq!(group, &names(&souled) - &out);
        }
    }
}
