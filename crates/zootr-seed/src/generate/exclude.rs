//! The exclusion list: the checks a player picks to hold filler only, by
//! their stable names (`check_names`), resolved when a seed is built.

use std::collections::BTreeSet;

use anyhow::{Result, bail};

use crate::shuffle::Fixed;

/// An exclusion list resolved for a seed.
#[derive(Debug, Default, PartialEq)]
pub struct Excluded {
    /// The checks the list names, by hash. A check this seed doesn't deal
    /// (its kind off, impossible) is ignored by the fill, never dropped.
    pub hashes: BTreeSet<u64>,
    /// The names no check has: dropped, and said in the seed's report.
    pub unknown: Vec<String>,
}

/// `names` resolved through the check names.
pub fn resolve(names: &[String]) -> Excluded {
    let mut out = Excluded::default();
    for name in names {
        match crate::check_names::named(name) {
            Some(hash) => {
                out.hashes.insert(hash);
            }
            None => out.unknown.push(name.clone()),
        }
    }
    out
}

/// The listed checks a seed dealt (by hash), by name and sorted, as its
/// spoiler lists them.
pub fn names(checks: &BTreeSet<u64>) -> Vec<String> {
    let mut names: Vec<String> = (checks.iter())
        .filter_map(|&h| crate::check_names::of(h))
        .map(str::to_owned)
        .collect();
    names.sort();
    names
}

/// Fails when the plando pins an item on a check the list excludes: two
/// of the player's picks disagree, and neither wins quietly.
pub fn refuse_pins(excluded: &Excluded, place: &Fixed) -> Result<()> {
    for (&hash, item) in place {
        let main = crate::pickups::variants::canonical(hash);
        if excluded.hashes.contains(&main) {
            let name = crate::check_names::of(main).unwrap_or("a check");
            bail!(
                "{name} is on the exclusion list, and the plando pins {item} there: take it off one of them"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::generate::{Extras, generate};
    use crate::logic::World;
    use crate::progress::Run;
    use crate::rules::{Book, Ctx};
    use crate::settings::{Logic, NewGame, Setting, Settings, favorites};

    use super::*;

    #[test]
    fn a_name_resolves_to_its_check_and_an_unknown_one_is_dropped() {
        let (&hash, name) = crate::check_names::all().first_key_value().unwrap();
        let fake = "KF Fake Chest".to_string();
        let excluded = resolve(&[name.clone(), fake.clone(), name.clone()]);
        assert_eq!(excluded.hashes, BTreeSet::from([hash]));
        assert_eq!(excluded.unknown, [fake]);
        assert_eq!(
            resolve(&[]),
            Excluded::default(),
            "an empty list is nothing"
        );
    }

    #[test]
    fn the_listed_checks_a_seed_dealt_go_by_name_sorted() {
        let named: Vec<(&u64, &String)> = crate::check_names::all().iter().take(2).collect();
        let dealt = BTreeSet::from([*named[0].0, *named[1].0, u64::MAX]);
        let mut want = vec![named[0].1.clone(), named[1].1.clone()];
        want.sort();
        assert_eq!(names(&dealt), want, "a check with no name has no line");
    }

    /// No fill keeps them there: the random deal trades what logic reads
    /// away from them.
    #[test]
    fn a_seed_with_no_logic_leaves_filler_at_the_listed_checks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings =
            favorites::randomizer_and(Settings::from([(Setting::Logic, Logic::NoLogic.into())]));
        let extras = Extras {
            exclude: crate::check_names::all()
                .values()
                .step_by(4)
                .cloned()
                .collect(),
            ..Extras::default()
        };
        let dir = scratch::dir("no-logic-excluded");
        let report = generate(&romfs, &dir, 1, &settings, &extras, &Run::silent()).unwrap();
        let new_game = NewGame::from_settings(&settings).unwrap();
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let (book, ctx) = (Book::load().unwrap(), Ctx::unrolled(&new_game));
        let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
        let needed = world.items();
        let listed: Vec<_> = report.spots.iter().filter(|s| s.excluded).collect();
        assert_eq!(listed.len(), report.excluded.len());
        assert!(listed.len() > 20, "{} listed checks dealt", listed.len());
        let wrong: Vec<_> = (listed.iter())
            .filter(|s| needed.contains(s.item.as_str()))
            .map(|s| (s.name(), &s.item))
            .collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn a_plando_pin_on_an_excluded_check_fails_naming_it() {
        let (&hash, name) = crate::check_names::all().first_key_value().unwrap();
        let excluded = resolve(std::slice::from_ref(name));
        let item = crate::known::item::HOOKSHOT.to_string();
        let err = refuse_pins(&excluded, &Fixed::from([(hash, item.clone())])).unwrap_err();
        assert!(
            err.to_string().starts_with(&format!("{name} is on")),
            "{err}"
        );
        let elsewhere = Fixed::from([(hash.wrapping_add(1), item)]);
        assert!(refuse_pins(&excluded, &elsewhere).is_ok());
        assert!(refuse_pins(&Excluded::default(), &Fixed::new()).is_ok());
    }
}
