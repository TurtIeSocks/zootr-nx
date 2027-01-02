//! Every setting's definition, as the app and the CLI list them.

use std::sync::LazyLock;

use super::*;

mod access;
mod enemies;
mod enhancements;
mod hints;
mod inventory;
mod logic;
pub mod place;
mod pool;
mod pro;
mod shops;
mod shuffles;

pub use enemies::ENEMY_KINDS;
pub use logic::BOTH_AGES_PLACE;
pub use pool::{ENEMY_SOULS_PLACE, NPC_SOULS_PLACE};

// Each panel's sections are `place`'s to list; these are the few another
// module names on its own.
#[cfg(test)]
pub(super) use enhancements::TIME_SAVERS_PLACE;
pub(super) use pro::{GORON_TUNIC_PLACE, LENS_OF_TRUTH_PLACE, ZORA_TUNIC_PLACE};

/// Every setting, each panel's sections in the order they show. Built once.
pub fn schema() -> &'static [SettingDef] {
    static ALL: LazyLock<Vec<SettingDef>> = LazyLock::new(build);
    &ALL
}

/// Builds [`schema`]'s list.
fn build() -> Vec<SettingDef> {
    let mut all = access::defs();
    all.extend(logic::defs());
    all.extend(shuffles::defs());
    all.extend(pool::defs());
    all.extend(shops::defs());
    all.extend(hints::defs());
    all.extend(enemies::defs());
    all.extend(enhancements::defs());
    all.extend(inventory::defs());
    all.extend(pro::defs());
    for d in &mut all {
        d.gives = gives(d);
    }
    // Stable, so each section keeps the order its own `defs` gives its rows.
    let shown = place::all();
    all.sort_by_key(|d| {
        shown
            .iter()
            .position(|p| p.group == d.group && p.section == d.section)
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

/// `def`, on in every randomizer: see [`SettingDef::always`].
fn always(def: SettingDef) -> SettingDef {
    SettingDef {
        always: true,
        ..def
    }
}

/// `def`, shown only with developer tools on: see
/// [`SettingDef::experimental`].
fn experimental(def: SettingDef) -> SettingDef {
    SettingDef {
        experimental: true,
        ..def
    }
}

/// A goal's text (`goals::Goal`), `default` until set.
fn goal(
    id: Setting,
    place: Place,
    label: &'static str,
    description: &'static str,
    default: &str,
) -> SettingDef {
    SettingDef {
        kind: Kind::Goal {
            default: default.into(),
        },
        ..toggle(id, place, label, description)
    }
}

fn toggle(id: Setting, place: Place, label: &'static str, description: &'static str) -> SettingDef {
    SettingDef {
        id,
        group: place.group,
        label,
        description,
        kind: Kind::Toggle { default: false },
        parent: None,
        requires: Vec::new(),
        also: Vec::new(),
        section: place.section,
        section_about: place.about,
        list: place.list,
        gives: Vec::new(),
        randomizes: place.role.randomizes(),
        rolled: place.role.rolled(),
        shuffles: place.role == Role::Shuffles,
        always: false,
        archipelago: Archipelago::Offered,
        experimental: false,
        all: None,
    }
}

/// `def`, a choice of `T`, with what each pick `forces` on.
fn forcing<T: Worded>(mut def: SettingDef, forces: fn(T) -> choices::Forces) -> SettingDef {
    if let Kind::Choice { options, .. } = &mut def.kind {
        for o in options {
            let (forced, starts) = forces(T::from_word(&o.id).expect("its own id"));
            o.forces = forced.to_vec();
            o.starts = starts.to_vec();
        }
    }
    def
}

/// A number setting from `min` to `max` in steps of `step`.
fn number(
    id: Setting,
    place: Place,
    label: &'static str,
    description: &'static str,
    (min, max, step): (i32, i32, i32),
    default: i32,
) -> SettingDef {
    debug_assert!(snap(default.into(), min, max, step) == Some(default));
    SettingDef {
        kind: Kind::Number {
            default,
            min,
            max,
            step,
        },
        ..toggle(id, place, label, description)
    }
}

/// `def`, a choice of `T`, starting at `pick`.
fn starting_at<T: Worded>(mut def: SettingDef, pick: T) -> SettingDef {
    if let Kind::Choice { default, .. } = &mut def.kind {
        *default = pick.word().to_owned();
    }
    def
}

fn choice<T: Worded + Default>(
    id: Setting,
    place: Place,
    label: &'static str,
    description: &'static str,
    labels: fn(T) -> &'static str,
) -> SettingDef {
    let (hidden, offered): (Vec<T>, Vec<T>) = T::ALL.iter().partition(|v| v.hidden());
    let rows = |picks: Vec<T>| {
        (picks.into_iter())
            .map(|v| Choice {
                id: v.word().to_owned(),
                label: labels(v),
                forces: Vec::new(),
                starts: Vec::new(),
                requires: Vec::new(),
                archipelago: Archipelago::Offered,
            })
            .collect()
    };
    SettingDef {
        kind: Kind::Choice {
            default: T::default().word().to_owned(),
            options: rows(offered),
            off: None,
            hidden: rows(hidden),
        },
        ..toggle(id, place, label, description)
    }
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

    #[test]
    fn untested_only_ever_leads_a_description() {
        // The app turns a leading "Untested. " into a badge, and only that.
        for d in schema() {
            let rest = d
                .description
                .strip_prefix("Untested. ")
                .unwrap_or(d.description);
            assert!(
                !rest.to_lowercase().contains("untested"),
                "{}: {}",
                d.id,
                d.description
            );
        }
    }
    #[test]
    fn every_setting_is_in_the_schema() {
        let listed: BTreeSet<_> = schema().iter().map(|d| d.id).collect();
        let missing: Vec<_> = Setting::all().filter(|id| !listed.contains(id)).collect();
        assert_eq!(missing, []);
    }
    #[test]
    fn every_id_is_unique() {
        let schema = schema();
        let mut ids: Vec<_> = schema.iter().map(|d| &d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), schema.len());
        for d in schema {
            if let Some(p) = d.parent {
                assert!(
                    schema.iter().any(|s| s.id == p),
                    "{} has no parent {p}",
                    d.id
                );
            }
        }
    }
    /// What a section's All sets, each a value its setting takes and not its
    /// default. Key Rings stays at its default, so All swaps rings for keys
    /// one at a time.
    #[test]
    fn each_pick_is_one_its_setting_has_and_isn_t_its_default() {
        for d in schema().iter().filter(|d| d.all.is_some()) {
            let all = d.all.clone().unwrap();
            let takes = match &d.kind {
                Kind::Choice { options, .. } => options.iter().any(|o| all == *o.id),
                Kind::Number { min, max, step, .. } => {
                    snap(all.as_i64().unwrap(), *min, *max, *step).map(Value::from)
                        == Some(all.clone())
                }
                _ => false,
            };
            assert!(takes, "{} takes {all}", d.id);
            let default = all == d.kind.default_value();
            assert_eq!(default, d.id == Setting::KeyRings, "{}", d.id);
        }
    }

    /// A number with no All pick is left at its default, so the default is
    /// what the original game has.
    #[test]
    fn a_number_the_game_has_starts_at_its_vanilla_value() {
        let vanilla = [
            (Setting::AnjuCuccoCount, 7),
            (Setting::BigPoeCount, 10),
            (Setting::BunnyHoodSpeed, 100),
            (Setting::DamageMultiplier, 100),
            (Setting::EnemyHealth, 100),
            (Setting::EnemySpeed, 100),
        ];
        for (id, n) in vanilla {
            assert_eq!(def(id).kind.default_value(), n, "{id}");
        }
    }
}
