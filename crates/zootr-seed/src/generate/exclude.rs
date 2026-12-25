//! The exclusion list: the checks a player picks to hold filler only, by
//! their stable names (`check_names`), resolved when a seed is built.

use std::collections::BTreeSet;

use anyhow::{Result, bail};

use crate::holders::links::Links;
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

/// `names` resolved through the check names, a copy's to its main check.
pub fn resolve(names: &[String], links: &Links) -> Excluded {
    let mut out = Excluded::default();
    for name in names {
        match crate::check_names::named(name) {
            Some(hash) => {
                out.hashes.insert(links.main(hash));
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
pub fn refuse_pins(excluded: &Excluded, place: &Fixed, links: &Links) -> Result<()> {
    for (&hash, item) in place {
        let main = links.main(hash);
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
    use super::*;

    #[test]
    fn a_name_resolves_to_its_check_and_an_unknown_one_is_dropped() {
        let (&hash, name) = crate::check_names::all().first_key_value().unwrap();
        let fake = "KF Fake Chest".to_string();
        let excluded = resolve(&[name.clone(), fake.clone(), name.clone()], Links::apart());
        assert_eq!(excluded.hashes, BTreeSet::from([hash]));
        assert_eq!(excluded.unknown, [fake]);
        assert_eq!(
            resolve(&[], Links::apart()),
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

    #[test]
    fn a_plando_pin_on_an_excluded_check_fails_naming_it() {
        let (&hash, name) = crate::check_names::all().first_key_value().unwrap();
        let excluded = resolve(std::slice::from_ref(name), Links::apart());
        let item = crate::known::item::HOOKSHOT.to_string();
        let err = refuse_pins(
            &excluded,
            &Fixed::from([(hash, item.clone())]),
            Links::apart(),
        )
        .unwrap_err();
        assert!(
            err.to_string().starts_with(&format!("{name} is on")),
            "{err}"
        );
        let elsewhere = Fixed::from([(hash.wrapping_add(1), item)]);
        assert!(refuse_pins(&excluded, &elsewhere, Links::apart()).is_ok());
        assert!(refuse_pins(&Excluded::default(), &Fixed::new(), Links::apart()).is_ok());
    }

    /// Either copy's name excludes the one check both ages' spot is, and
    /// refuses a pin by either.
    #[test]
    fn a_merged_spot_is_excluded_by_either_copy_s_name() {
        use oot_api::Check;

        use crate::settings::{NewGame, Setting, Words};
        let links = Links::of(&NewGame {
            on: Words::of([Setting::MergeAges]),
            ..Default::default()
        });
        let main = Check::KFRockCircleChildBush1.hash();
        let copy = Check::KFRockCircleAdultBush1.hash();
        let name = crate::check_names::of(copy).unwrap().to_owned();
        let excluded = resolve(std::slice::from_ref(&name), links);
        assert_eq!(excluded.hashes, BTreeSet::from([main]));
        for pin in [main, copy] {
            let place = Fixed::from([(pin, crate::known::item::HOOKSHOT.to_string())]);
            assert!(refuse_pins(&excluded, &place, links).is_err());
        }
        assert_eq!(
            resolve(&[name], Links::apart()).hashes,
            BTreeSet::from([copy])
        );
    }
}
