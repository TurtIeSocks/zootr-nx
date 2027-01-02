//! What a seed's settings amount to: the picks its choices force, the age
//! a random roll brings, and whether the whole makes a randomizer.

use serde_json::Value;
use zootr_game::worded::Worded;

use super::{At, Item, Kind, Setting, SettingDef, Settings, StartingAge, schema, short, waits};

/// What the picks in `settings` force, then the items they start Link with.
pub fn forced(schema: &[SettingDef], settings: &Settings) -> (Vec<At>, Vec<Item>) {
    let picks = schema.iter().filter_map(|d| match &d.kind {
        Kind::Choice {
            default, options, ..
        } => {
            let id = settings
                .get(d.id)
                .and_then(Value::as_str)
                .unwrap_or(default);
            options
                .iter()
                .find(|o| o.id == id)
                .or_else(|| options.iter().find(|o| &o.id == default))
        }
        _ => None,
    });
    let (mut forces, mut starts) = (Vec::new(), Vec::new());
    for pick in picks {
        forces.extend(&pick.forces);
        starts.extend(&pick.starts);
    }
    (forces, starts)
}

/// `settings` with what the picks force written in: each forced choice
/// set to its option, each forced toggle on, and each pick that waits
/// ([`Choice::requires`]) put back to its setting's base.
pub(crate) fn with_picks(schema: &[SettingDef], settings: &Settings) -> Settings {
    let mut out = settings.clone();
    (forced(schema, settings).0.into_iter()).for_each(|at| out.choose(at));
    for def in schema {
        let Kind::Choice {
            default,
            options,
            off,
            ..
        } = &def.kind
        else {
            continue;
        };
        let pick = out.get(def.id).and_then(Value::as_str);
        let pick = options.iter().find(|o| Some(o.id.as_str()) == pick);
        if pick.is_some_and(|o| short(schema, &out, &o.requires)) {
            let base = off.as_ref().unwrap_or(default).clone();
            out.set(def.id, base);
        }
    }
    out
}

/// `settings` with a random starting age rolled from `seed`, and whether
/// it was. The rolled age forces what it would picked by hand: an adult
/// roll opens the door and the forest, a child roll nothing.
pub fn roll_age(settings: &Settings, seed: u64) -> (Settings, bool) {
    let age = chosen::<StartingAge>(settings, Setting::StartingAge);
    if age != StartingAge::Random {
        return (settings.clone(), false);
    }
    let mut rolled = with_picks(schema(), settings);
    rolled.set(Setting::StartingAge, age.resolve(seed));
    (rolled, true)
}

/// A choice's value, or its default when unset or unknown.
pub(super) fn chosen<T: Worded + Default>(settings: &Settings, id: Setting) -> T {
    chosen_or(settings, id, T::default())
}

/// [`chosen`], for a setting whose default isn't its type's ([`starting_at`]).
pub(super) fn chosen_or<T: Worded>(settings: &Settings, id: Setting, default: T) -> T {
    (settings.get(id).and_then(Value::as_str))
        .and_then(T::from_word)
        .unwrap_or(default)
}

/// Whether `settings` make a randomizer, not a Vanilla+ game: any setting
/// that says so ([`SettingDef::randomizes`]) off its default, but for one the
/// app greys out ([`waits`]). What every
/// randomizer wants hangs on it instead of a setting of its own: the world
/// clock (`presets::clock`).
pub fn randomized(settings: &Settings) -> bool {
    randomized_in(schema(), settings)
}

/// [`randomized`], by a schema already read. The app locks what's always on
/// in a randomizer by the same rule (`randomized`, `app/src/lib/settings.ts`).
pub(super) fn randomized_in(schema: &[SettingDef], settings: &Settings) -> bool {
    let settings = &with_picks(schema, settings);
    (schema.iter())
        .filter(|d| d.randomizes)
        .filter(|d| (settings.get(d.id)).is_some_and(|v| *v != d.kind.default_value()))
        .any(|d| !waits(schema, settings, d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::TOKEN_REWARDS;
    /// Off its default, a token reward waits on NPC Gifts, so alone it
    /// makes no randomizer.
    #[test]
    fn a_token_reward_makes_no_randomizer_without_npc_gifts() {
        for (tokens, id) in TOKEN_REWARDS {
            let mut settings = Settings::new().with(id, tokens == 100);
            assert!(!randomized(&settings), "{id}");
            settings.set(Setting::NpcGifts, true);
            assert!(randomized(&settings), "{id}");
        }
    }
}
