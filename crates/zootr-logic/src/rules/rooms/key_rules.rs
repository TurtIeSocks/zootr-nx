//! Each dungeon's small keys by part (small key calculator spec):
//! `keys.derived.toml` beside its `place.toml`, which `zootr logic keys
//! --write` makes from the worst-order calculator, and yours, `keys.toml`,
//! whose entry beats derived for its part and age.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::Deserialize;

use super::Expr;
use crate::rules::files::always;
use crate::rules::set::quote;
use crate::rules::{Book, tricks};
use crate::world::Era;

/// The kind of a keys file.
pub const KEYS: &str = "keys";

impl Book {
    /// Lay the small keys of the dungeon at `node` at the checks `lying`,
    /// in a seed's own copy of the book: `keys`, a keys file's text, are
    /// that layout's rules, read as its derived file is and in its place.
    pub fn lay(&mut self, node: &str, keys: &str, lying: Vec<u64>) -> Result<()> {
        let place = (self.places.iter_mut()).find(|p| p.rooms.as_deref() == Some(node));
        let place = place.with_context(|| format!("{node}: no dungeon"))?;
        let path = format!("{}: a seed's layout", place.folder);
        place.keys = rules(Some((&path, keys)), None)?;
        (place.keys.iter_mut()).for_each(|k| tricks::scope(&mut k.expr, &place.folder));
        place.lying = lying;
        Ok(())
    }
}

/// A keys file.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyFile {
    #[serde(default)]
    pub part: Vec<KeyRule>,
}

/// The small keys one part asks for.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyRule {
    /// Its room and part (`12b`), or a place past the rooms by its word
    /// (`desert-colossus-adult#01d`).
    pub part: String,
    /// The one age it holds at, where the ages' rules differ.
    #[serde(default)]
    pub era: Option<Era>,
    pub needs: String,
    /// The worst order behind its fewest keys.
    pub why: String,
    /// What shows the derived rule wrong: yours must have some.
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
}

fn read((path, text): (&str, &str)) -> Result<Vec<KeyRule>> {
    let file: KeyFile = toml::from_str(text).with_context(|| path.to_owned())?;
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for mut r in file.part {
        let at = format!("{path}: part {}", r.part);
        r.expr = super::rule(&r.needs).with_context(|| at.clone())?;
        ensure!(seen.insert((r.part.clone(), r.era)), "{at}: twice");
        out.push(r);
    }
    Ok(out)
}

/// A dungeon's rules from its files: each of yours, which needs
/// evidence, in place of the derived entry for its part and age.
pub fn rules(derived: Option<(&str, &str)>, yours: Option<(&str, &str)>) -> Result<Vec<KeyRule>> {
    let mut out = derived.map(read).transpose()?.unwrap_or_default();
    if let Some(file) = yours {
        let yours = read(file)?;
        for r in &yours {
            ensure!(
                !r.evidence.is_empty(),
                "{}: part {} has no evidence for beating derived",
                file.0,
                r.part
            );
        }
        // One of yours that names no age beats both ages'.
        let beats =
            |r: &KeyRule, d: &KeyRule| r.part == d.part && (r.era.is_none() || r.era == d.era);
        out.retain(|d| !yours.iter().any(|r| beats(r, d)));
        out.extend(yours);
    }
    Ok(out)
}

/// `rules` as `keys.derived.toml` holds them, under its header.
pub fn text(rules: &[KeyRule]) -> String {
    let mut out = String::from(
        "# Each part's small keys in the worst order Link could spend them,\n\
         # from `zootr logic keys --write`. A part asking none isn't listed.\n",
    );
    for r in rules {
        out += &format!("\n[[part]]\npart = {}\n", quote(&r.part));
        if let Some(era) = r.era {
            out += &format!("era = {}\n", quote(&era.to_string()));
        }
        out += &format!("needs = {}\nwhy = {}\n", quote(&r.needs), quote(&r.why));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(part: &str, era: Option<Era>, needs: &str) -> KeyRule {
        KeyRule {
            part: part.into(),
            era,
            needs: needs.into(),
            why: "the door from 0 to 1 first, then out of reach".into(),
            evidence: vec![],
            expr: always(),
        }
    }

    #[test]
    fn a_derived_file_reads_back_as_written() {
        let written = [
            rule(
                "12b",
                None,
                "keys:fire-temple:3 or (keys:fire-temple:2 and hammer)",
            ),
            rule(
                "desert-colossus-adult#01d",
                Some(Era::Adult),
                "keys:spirit-temple:4",
            ),
        ];
        let text = text(&written);
        let read = rules(Some(("keys.derived.toml", &text)), None).unwrap();
        let shape = |r: &[KeyRule]| {
            (r.iter())
                .map(|r| (r.part.clone(), r.era, r.needs.clone(), r.why.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(shape(&read), shape(&written));
    }

    #[test]
    fn yours_beats_derived_for_its_part_and_age_with_evidence() {
        let derived = text(&[
            rule("3", None, "keys:fire-temple:8"),
            rule("4", None, "keys:fire-temple:3"),
        ]);
        let derived = Some(("keys.derived.toml", derived.as_str()));
        let yours = "[[part]]\npart = \"3\"\nneeds = \"keys:fire-temple:7\"\n\
                     why = \"played\"\nevidence = [\"a playtest\"]\n";
        let got = rules(derived, Some(("keys.toml", yours))).unwrap();
        let needs: Vec<_> = got
            .iter()
            .map(|r| (r.part.as_str(), r.needs.as_str()))
            .collect();
        assert_eq!(
            needs,
            [("4", "keys:fire-temple:3"), ("3", "keys:fire-temple:7")]
        );
        let ages = text(&[
            rule("3", Some(Era::Adult), "keys:fire-temple:8"),
            rule("3", Some(Era::Child), "keys:fire-temple:6"),
        ]);
        let ages = Some(("keys.derived.toml", ages.as_str()));
        assert_eq!(rules(ages, Some(("keys.toml", yours))).unwrap().len(), 1);
        let adult = yours.replace("needs", "era = \"adult\"\nneeds");
        let both = format!("{adult}{yours}");
        assert_eq!(rules(ages, Some(("keys.toml", &both))).unwrap().len(), 2);
        let bare = yours.replace("evidence = [\"a playtest\"]\n", "");
        assert!(rules(derived, Some(("keys.toml", &bare))).is_err());
    }

    #[test]
    fn a_part_twice_at_one_age_is_refused() {
        let twice = text(&[
            rule("3", None, "keys:fire-temple:8"),
            rule("3", None, "keys:fire-temple:7"),
        ]);
        assert!(rules(Some(("keys.derived.toml", &twice)), None).is_err());
        let ages = text(&[
            rule("3", Some(Era::Adult), "keys:fire-temple:8"),
            rule("3", Some(Era::Child), "keys:fire-temple:7"),
        ]);
        assert!(rules(Some(("keys.derived.toml", &ages)), None).is_ok());
    }
}
