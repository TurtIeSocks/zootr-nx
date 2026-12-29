//! What a spoiler says a seed starts with: Link's items and the settings.

use super::{Held, Start};
use crate::gamedata::got_flag;
use crate::known::ItemName;
use crate::presets;
use crate::rules::{self, Have};
use crate::seed_names::SeedNames;
use crate::settings::{self, NewGame, Trial, Trials, Words};
use crate::world::Era;

/// What logic starts Link with, named: `have`'s items, each with where
/// it came from (`started`, the checks whose pool slots starting items
/// left), and the settings its rules read that are on.
pub(super) fn start(
    have: &Have,
    new_game: &NewGame,
    names: &SeedNames,
    started: &[(ItemName, u64)],
) -> Start {
    let mut items: Vec<Held> = (have.items.iter())
        .map(|(item, &count)| {
            let item = ItemName::of(item);
            let from: Vec<u64> = (started.iter())
                .filter(|(i, _)| *i == item)
                .map(|&(_, hash)| hash)
                .collect();
            Held {
                item: item.to_string(),
                name: names.dealt(&item),
                count,
                via: (from.len() < count as usize).then(|| via(&item, new_game).to_owned()),
                from,
            }
        })
        .collect();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Start {
        items,
        settings: (age(new_game).into_iter())
            .chain(standing(new_game))
            .chain(listed(&new_game.on))
            .collect(),
    }
}

/// Which of Ganon's trials stay up, when the seed chose them.
fn standing(new_game: &NewGame) -> Option<String> {
    if !matches!(new_game.trials, Trials::Number | Trials::Random) {
        return None;
    }
    let down = new_game.trials_down();
    let up: Vec<_> = (Trial::ALL.into_iter())
        .filter(|t| !down.contains(t))
        .map(Trial::label)
        .collect();
    let up = match up.is_empty() {
        true => "none".to_owned(),
        false => up.join(", "),
    };
    Some(format!("Trials standing: {up}"))
}

/// The settings logic's rules read that `on` changes, as the start lists
/// them. A toggle goes unsaid where its parent, which turns it on, is
/// listed.
fn listed(on: &Words) -> impl Iterator<Item = String> {
    let read = rules::settings_read();
    let said = move |d: &settings::SettingDef| {
        let read = read.contains(d.id.word());
        read.then(|| changed(d, on)).flatten()
    };
    (settings::schema().iter())
        .filter(move |d| d.parent.and_then(|p| said(settings::def(p))).is_none())
        .filter_map(said)
}

/// How the start lists setting `def` with `on` set: a toggle that's on by
/// its label, a choice away from the game's own pick with that pick.
fn changed(def: &settings::SettingDef, on: &Words) -> Option<String> {
    let settings::Kind::Choice { options, off, .. } = &def.kind else {
        return on.has(def.id).then(|| def.label.to_owned());
    };
    let base = off.as_ref()?;
    let picked = |o: &&settings::Choice| on.contains(&settings::value_word(def.id, &o.id));
    let pick = options.iter().find(picked).filter(|o| o.id != *base)?;
    Some(format!("{}: {}", def.label, pick.label))
}

/// Where a starting item that left no pool slot came from: the preset
/// that marks it held, else the starting inventory, else an edit.
fn via(item: &ItemName, new_game: &NewGame) -> &'static str {
    let inventory = new_game.start.owned().contains(item)
        || new_game
            .start
            .defaults()
            .contains(&format!("{}=true", got_flag(item)));
    match presets::holding(&new_game.on, item) {
        Some(preset) => settings::def(preset).label,
        None if inventory => "Starting inventory",
        None => "Game data edit",
    }
}

/// The starting age in the spoiler's words, when it isn't a plain child.
fn age(new_game: &NewGame) -> Option<String> {
    let label = match new_game.age {
        Era::Child => "Child",
        Era::Adult => "Adult",
    };
    let random = if new_game.random_age { " (random)" } else { "" };
    (new_game.age == Era::Adult || new_game.random_age)
        .then(|| format!("Starting age: {label}{random}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::item;
    use crate::settings::{At, OpenForest, Setting, Settings, tricks::ITEMS};
    use crate::vocab::Item;

    /// What the start lists with each of `on` turned on, past what it lists
    /// of the defaults.
    fn lists(on: &[Setting]) -> Vec<String> {
        let words = |on: &[Setting]| {
            let on = on.iter().map(|&s| (s, true.into()));
            settings::words_on(&Settings::from_iter(on))
        };
        let plain: Vec<String> = listed(&words(&[])).collect();
        let on = words(on);
        listed(&on).filter(|s| !plain.contains(s)).collect()
    }

    #[test]
    fn a_start_names_the_trials_only_when_the_seed_chose_them() {
        let said = |trials: Trials, count: i32| {
            standing(&NewGame {
                trials,
                trial_count: count,
                ..NewGame::default()
            })
        };
        assert_eq!(said(Trials::AllSix, 3), None);
        assert_eq!(said(Trials::Done, 3), None);
        let none = Some("Trials standing: none".to_owned());
        assert_eq!(said(Trials::Number, 0), none);
        let all = "Trials standing: Light, Forest, Water, Shadow, Fire, Spirit";
        assert_eq!(said(Trials::Number, 6), Some(all.to_owned()));
    }

    #[test]
    fn a_start_lists_an_items_trick_alone_or_the_places_picked() {
        let label = |s: Setting| settings::def(s).label.to_owned();
        for item in ITEMS {
            let every = item.everywhere;
            assert_eq!(lists(&[every]), [label(every)]);
            for at in item.places() {
                assert_eq!(lists(&[at.setting()]), [label(at.setting())]);
                assert_eq!(lists(&[every, at.setting()]), [label(every)]);
            }
        }
        let off: Vec<String> = listed(&settings::words_on(&Settings::new())).collect();
        for item in ITEMS {
            let own = [item.everywhere].into_iter();
            for s in own.chain(item.places().map(|at| at.setting())) {
                assert!(!off.contains(&label(s)));
            }
        }
    }

    /// No rule reads Ruto in Jabu-Jabu itself, so what it opens is listed.
    #[test]
    fn a_start_lists_what_an_unlisted_parent_turns_on() {
        let opened = [Setting::JabuOpen, Setting::KingZoraMoved];
        let mut labels = opened.map(|s| settings::def(s).label.to_owned());
        let mut now = lists(&[Setting::RutoInJabu]);
        labels.sort();
        now.sort();
        assert_eq!(now, labels);
    }

    /// A starting item names the check whose pool slot it left, and one that
    /// left none what gave it.
    #[test]
    fn a_start_lists_what_link_holds_and_where_it_came_from() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            start: crate::starting::Start::of(&[Item::KokiriSword]),
            on: Words::of([OpenForest::Open.at(), At::On(Setting::NoPickupTexts)]),
            ..NewGame::default()
        };
        let mut have = Have::default();
        let (sword, heart) = (item::SWORD_KOKIRI, item::OBJ_HEART);
        have.add(sword);
        have.add(heart);
        let names = SeedNames::load(&romfs, [sword, heart]).unwrap();
        let start = start(&have, &new_game, &names, &[(*sword, 5)]);
        let held = |item: &ItemName| start.items.iter().find(|h| *item == *h.item).unwrap();
        let (sword, heart) = (held(sword), held(heart));
        assert_eq!((sword.name.as_str(), sword.count), ("Kokiri Sword", 1));
        assert_eq!((&sword.from[..], &sword.via), (&[5][..], &None));
        assert!(heart.from.is_empty());
        assert_eq!(heart.via.as_deref(), Some("No Pickup Texts"));
        assert!(start.settings.contains(&"Open Forest: Open".to_owned()));
    }
}
