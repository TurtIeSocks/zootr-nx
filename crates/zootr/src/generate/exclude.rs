//! The exclusion list: the checks a player picks to hold filler only, by
//! their stable names (`check_names`), resolved when a seed is built.

use std::collections::BTreeSet;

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

#[cfg(test)]
mod tests {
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
}
