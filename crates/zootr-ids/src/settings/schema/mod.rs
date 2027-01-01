//! Every setting's definition, as the app and the CLI list them.

use std::sync::LazyLock;

use super::*;

mod access;
mod all_picks;
mod enemies;
mod enhancements;
// mod groups;
mod hints;
mod inventory;
mod logic;
// mod place;
mod pool;
mod pro;
mod shops;
mod shuffles;

pub use enemies::ENEMY_KINDS;
pub use logic::BOTH_AGES_PLACE;
pub use pool::{ENEMY_SOULS_PLACE, NPC_SOULS_PLACE};

pub(super) use access::{ACCESS_GROUP, AREA_PLACE, ENTRANCES_PLACE, EXTRAS_PLACE};
pub(super) use enemies::{DIFFICULTY_PLACE, ENEMIES_GROUP, ENEMIES_PLACE, ENEMY_KINDS_PLACE};
pub(super) use enhancements::{
    COMFORT_PLACE, ENHANCEMENTS_GROUP, GAMEPLAY_PLACE, RESOURCE_DROPS_PLACE, TIME_SAVERS_PLACE,
};
pub(super) use hints::{GOSSIP_STONES_PLACE, HINTS_GROUP, ITEM_HINTS_PLACE, REWARD_HINTS_PLACE};
pub(super) use inventory::{INVENTORY_GROUP, START_PLACE};
pub(super) use logic::{LOGIC_GROUP, LOGIC_PLACE, WIN_CONDITION_PLACE};
pub(super) use pool::{
    ABILITIES_PLACE, BOSS_SOULS_PLACE, DOG_SOULS_PLACE, POOL_GROUP, POOL_PLACE, RESOURCE_POOL_PLACE,
};
pub(super) use pro::{
    GORON_TUNIC_PLACE, LENS_OF_TRUTH_PLACE, PRO_GROUP, TRICKS_PLACE, ZORA_TUNIC_PLACE,
};
pub(super) use shops::{
    GREAT_FAIRIES_PLACE, MERCHANTS_PLACE, SCRUBS_PLACE, SHOPS_GROUP, SHOPS_PLACE,
};
pub(super) use shuffles::{
    BREAKABLES_PLACE, DOGS_PLACE, DREAM_WORLD_PLACE, DUNGEONS_PLACE, ENEMY_DROPS_PLACE,
    PEOPLE_PLACE, SHUFFLES_GROUP, WORLD_PLACE,
};

use all_picks::all_pick;

/// Every setting, each panel's sections in the order they show. Built once.
pub fn schema() -> &'static [SettingDef] {
    static ALL: LazyLock<Vec<SettingDef>> = LazyLock::new(defs);
    &ALL
}

/// Builds [`schema`]'s list.
fn defs() -> Vec<SettingDef> {
    let mut all = access::access_defs();
    all.extend(logic::logic_defs());
    all.extend(shuffles::shuffle_defs());
    all.extend(pool::pool_defs());
    all.extend(shops::shop_defs());
    all.extend(hints::hint_defs());
    all.extend(enemies::enemy_defs());
    all.extend(enhancements::enhancement_defs());
    all.extend(inventory::inventory_defs());
    all.extend(pro::pro_defs());
    for d in &mut all {
        d.gives = gives(d);
        d.all = all_pick(d);
    }
    // Stable, so each section keeps the order the panels above give it,
    // bar those `ORDER` lists.
    all.sort_by_key(|d| {
        let section = place::ALL
            .iter()
            .position(|p| p.group == d.group && p.section == d.section);
        (section, ORDER.iter().position(|id| *id == d.id))
    });
    all
}

/// Setting `id`'s definition.
pub fn def(id: Setting) -> &'static SettingDef {
    (schema().iter().find(|d| d.id == id)).expect("every setting is in the schema")
}

/// `def`, a choice of `T`, with `pick` as its base game or off: see
/// [`Kind::Choice`].
pub(super) fn base<T: Worded>(mut def: SettingDef, pick: T) -> SettingDef {
    if let Kind::Choice { off, .. } = &mut def.kind {
        *off = Some(pick.word().to_owned());
    }
    def
}

/// `def` with each pick `waits` says does waiting until one of `needs`
/// is so.
pub(super) fn picks_need<T: Worded>(
    mut def: SettingDef,
    needs: &[Requires],
    waits: impl Fn(T) -> bool,
) -> SettingDef {
    if let Kind::Choice { options, .. } = &mut def.kind {
        for o in options {
            if T::from_word(&o.id).is_some_and(&waits) {
                o.requires = needs.to_vec();
            }
        }
    }
    def
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app draws a choice of two with a base pick as a switch, and a
    /// choice of three side by side only without one: so a base pick is
    /// one of the options, and the peers have none.
    #[test]
    fn a_base_pick_is_the_default_option_and_peers_have_none() {
        for d in schema() {
            let Kind::Choice {
                default,
                options,
                off,
                ..
            } = &d.kind
            else {
                continue;
            };
            match off {
                Some(pick) => {
                    assert!(options.iter().any(|o| o.id == *pick), "{} has it", d.id);
                    assert_eq!(pick, default, "{}: the base game is the default", d.id);
                }
                None => assert!(
                    options.len() > 3
                        || [
                            Setting::Logic,
                            Setting::StartingAge,
                            Setting::ChildStoryNeeds,
                            Setting::AdultStoryNeeds,
                            Setting::EnemyOdds,
                            Setting::HintDistribution,
                            Setting::HintClarity,
                            Setting::UnusableAmmo
                        ]
                        .contains(&d.id),
                    "{} has {} options and no base pick",
                    d.id,
                    options.len()
                ),
            }
        }
        let switches = [Setting::Beans, Setting::Enemies];
        for id in switches {
            let Kind::Choice { options, off, .. } = &def(id).kind else {
                panic!("{id} is a choice");
            };
            assert!(options.len() == 2 && off.is_some(), "{id} is a switch");
        }
    }
}
