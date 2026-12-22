//! Each check's name for players, written by hand once, as `name` on its
//! `[[check]]` in a `checks.toml` under `areas/` (logic layout spec,
//! "Names once"): the app, the spoiler and Archipelago all show it.
//! Archipelago YAMLs name checks by it, so a name a release shipped never
//! changes (`ap::released`). Derived files name no check, and a holder
//! that is no check has a label in `non-checks.toml`, never a name here.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use toml::Spanned;

use crate::rules::data::{Lines, Origin};
use crate::rules::rooms::tree::AREAS;

/// The file of yours a name is written in, at any depth of a place.
const CHECKS: &str = "/checks.toml";

/// Whether the data file at `path` is a checks file of yours, which may
/// name checks.
fn holds_names(path: &str) -> bool {
    path.starts_with(AREAS) && path.ends_with(CHECKS)
}

/// Every checks file of yours built in, by its path in the data tree.
fn files() -> Vec<(&'static str, &'static str)> {
    (crate::rules::data::BUILT_IN.iter().copied())
        .filter(|(p, _)| holds_names(p))
        .collect()
}

/// Each area's prefixes, in OoTR's style: dungeons spelled out, overworld
/// areas by OoTR's abbreviations, apostrophes dropped. Keyed by the area's
/// Archipelago name (`ap::names::area`). The remake's Hyrule Field map
/// holds Lake Hylia and Lon Lon Ranch too, so its checks take whichever
/// of the three they stand in. Kokiri Forest's map holds the bridge to the
/// Lost Woods, where OoTR's `LW Gift from Saria` stands. Desert Colossus's
/// map holds the Spirit Temple's two hand chests, which keep OoTR's names.
const PREFIXES: &[(&str, &[&str])] = &[
    ("Bottom of the Well", &["BotW"]),
    ("Death Mountain Crater", &["DMC"]),
    ("Death Mountain Trail", &["DMT"]),
    ("Deku Tree", &["Deku Tree"]),
    ("Desert Colossus", &["Colossus", "Spirit Temple"]),
    ("Dodongo's Cavern", &["Dodongos Cavern"]),
    ("Dream World", &["Dream World"]),
    ("Fire Temple", &["Fire Temple"]),
    ("Forest Temple", &["Forest Temple"]),
    ("Ganon's Castle", &["Ganons Castle"]),
    ("Gerudo Training Ground", &["Gerudo Training Ground"]),
    ("Gerudo Valley", &["GV"]),
    ("Gerudo's Fortress", &["GF"]),
    ("Goron City", &["GC"]),
    ("Graveyard", &["Graveyard"]),
    ("Haunted Wasteland", &["Wasteland"]),
    ("Hyrule Castle", &["HC"]),
    ("Hyrule Field", &["HF", "LH", "LLR"]),
    ("Ice Cavern", &["Ice Cavern"]),
    ("Jabu-Jabu's Belly", &["Jabu"]),
    ("Kakariko Village", &["Kak"]),
    ("Kokiri Forest", &["KF", "LW"]),
    ("Lost Woods", &["LW"]),
    ("Market", &["Market"]),
    ("Outside Ganon's Castle", &["OGC"]),
    ("Sacred Forest Meadow", &["SFM"]),
    ("Shadow Temple", &["Shadow Temple"]),
    ("Spirit Temple", &["Spirit Temple"]),
    ("Water Temple", &["Water Temple"]),
    ("Zora's Domain", &["ZD"]),
    ("Zora's Fountain", &["ZF"]),
    ("Zora's River", &["ZR"]),
];

/// `hash`'s name, if its region has been named.
pub fn of(hash: u64) -> Option<&'static str> {
    all().get(&hash).map(String::as_str)
}

/// The check called `name`, by hash.
pub fn named(name: &str) -> Option<u64> {
    all().iter().find(|(_, n)| *n == name).map(|(h, _)| *h)
}

/// Every check's name, by hash.
pub(crate) fn all() -> &'static BTreeMap<u64, String> {
    &names().names
}

/// Where `hash`'s name is written.
pub fn origin(hash: u64) -> Option<&'static Origin> {
    names().origins.get(&hash)
}

/// Every check's name and where it's written, by hash.
struct Names {
    names: BTreeMap<u64, String>,
    origins: BTreeMap<u64, Origin>,
}

fn names() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    // The tests parse every file, so this never fails in a build.
    NAMES.get_or_init(|| parse(&files()).expect("the check names"))
}

/// The prefixes a name in `area` (its Archipelago name) may start with.
pub fn prefixes(area: &str) -> Option<&'static [&'static str]> {
    PREFIXES.iter().find(|(a, _)| *a == area).map(|(_, p)| *p)
}

/// `name` without the area it starts with ([`PREFIXES`]): `KF Fake Chest`
/// reads `Fake Chest`.
pub fn within(name: &str) -> &str {
    (PREFIXES.iter().flat_map(|(_, p)| *p))
        .filter_map(|p| name.strip_prefix(p)?.strip_prefix(' '))
        .min_by_key(|rest| rest.len())
        .unwrap_or(name)
}

/// What a checks file says of names: each `[[check]]`'s hash and name.
#[derive(Deserialize)]
struct NamesPeek {
    #[serde(default)]
    check: Vec<Spanned<NamePeek>>,
}

#[derive(Deserialize)]
struct NamePeek {
    hash: u64,
    name: Option<String>,
}

/// The names in a data tree's checks files of yours, checked.
fn in_tree(tree: &[(&str, &str)]) -> Result<Names> {
    let files: Vec<(&str, &str)> = (tree.iter().copied())
        .filter(|(p, _)| holds_names(p))
        .collect();
    parse(&files)
}

/// Checks the names in a data tree, as the built-in ones are checked:
/// what `logic set` writes passes this first.
pub(crate) fn check(tree: &[(&str, &str)]) -> Result<()> {
    in_tree(tree).map(|_| ())
}

/// Where `hash`'s name is written in a data tree's checks files of yours.
pub(crate) fn origin_in(tree: &[(&str, &str)], hash: u64) -> Result<Option<Origin>> {
    Ok(in_tree(tree)?.origins.remove(&hash))
}

/// Each file's `[[check]]` names, checked: no check named twice, no name
/// used twice.
fn parse(files: &[(&str, &str)]) -> Result<Names> {
    let mut out = BTreeMap::new();
    let mut origins: BTreeMap<u64, Origin> = BTreeMap::new();
    for (path, text) in files {
        let lines = Lines::new(path, text);
        let file: NamesPeek = toml::from_str(text).with_context(|| path.to_string())?;
        for entry in file.check {
            let (entry, origin) = lines.take(entry);
            let Some(name) = entry.name else { continue };
            let hash = entry.hash;
            if let Some(other) = origins.get(&hash) {
                bail!("check {hash} is named twice, at {other} and {origin}");
            }
            out.insert(hash, name);
            origins.insert(hash, origin);
        }
    }
    let mut seen = BTreeSet::new();
    for name in out.values() {
        ensure!(seen.insert(name), "two checks are named {name}");
    }
    Ok(Names {
        names: out,
        origins,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `[[check]]` naming `hash`.
    fn named(hash: u64, name: &str) -> String {
        format!("[[check]]\nhash = {hash}\nname = \"{name}\"\n")
    }

    #[test]
    fn the_names_parse_from_the_checks_files() {
        let names = parse(&files()).unwrap();
        let (hash, origin) = names.origins.first_key_value().unwrap();
        assert!(holds_names(&origin.path) && origin.line > 0, "{hash}");
        let text = crate::rules::data::built_in(&origin.path);
        let line = text.lines().nth(origin.line as usize - 1);
        assert_eq!(line, Some("[[check]]"), "{origin}");
    }

    #[test]
    fn a_check_named_twice_is_refused_where_both_are() {
        let (a, b) = (named(1, "KF Fake Chest"), named(1, "KF Other Fake Chest"));
        let files = [
            ("areas/a/checks.toml", a.as_str()),
            ("areas/b/checks.toml", b.as_str()),
        ];
        let err = parse(&files).err().unwrap().to_string();
        assert!(
            err.contains("areas/a/checks.toml:1 and areas/b/checks.toml:1"),
            "{err}"
        );
    }

    #[test]
    fn a_name_used_twice_is_refused() {
        let text = format!(
            "{}\n{}",
            named(1, "KF Fake Chest"),
            named(2, "KF Fake Chest")
        );
        assert!(parse(&[("areas/a/checks.toml", &text)]).is_err());
    }

    #[test]
    fn an_entry_with_no_name_names_nothing() {
        let text = "[[check]]\nhash = 1\nneeds = \"always\"\n";
        assert!(
            parse(&[("areas/a/checks.toml", text)])
                .unwrap()
                .names
                .is_empty()
        );
    }

    /// Each name is in one file under `areas/`: a named check's in one
    /// checks file of yours, and in no derived file.
    #[test]
    fn every_name_is_in_exactly_one_file() {
        let names = parse(&files()).unwrap();
        let mut at: BTreeMap<u64, Vec<&str>> = BTreeMap::new();
        for (path, text) in crate::rules::data::BUILT_IN {
            if !path.starts_with(AREAS) || !path.contains("/checks") {
                continue;
            }
            let file: NamesPeek = toml::from_str(text).unwrap();
            for c in file.check {
                let c = c.into_inner();
                if c.name.is_some() && names.names.contains_key(&c.hash) {
                    at.entry(c.hash).or_default().push(path);
                }
            }
        }
        let wrong: Vec<String> = (names.names.keys())
            .filter(|h| at.get(h).is_none_or(|files| files.len() != 1))
            .map(|h| format!("{h}: {:?}", at.get(h)))
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(names.names.len() > 1500, "{}", names.names.len());
    }

    /// Every check the export deals has a name, and every name is a dealt
    /// check (or a silver rupee spot, or a check that stays vanilla) starting
    /// with its area's prefix.
    #[test]
    fn names_and_dealt_checks_match_one_to_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut names = parse(&files()).unwrap().names;
        let checks = crate::ap::export::checks(&romfs).unwrap();
        let mut areas: BTreeMap<u64, &str> = (checks.iter())
            .map(|c| (c.hash, crate::ap::names::area(&c.area).unwrap()))
            .collect();
        // The silver rupee spots are named, but Archipelago holds the
        // setting that deals them, so its export has none.
        for (map, _, spot) in crate::silver::spots(&romfs).unwrap() {
            areas.insert(spot, crate::ap::names::area(map).unwrap());
        }
        // A check that keeps its item on every seed is named, but never
        // dealt: Bonooru's song (EIE row 26).
        for c in crate::checks::all(&romfs).unwrap() {
            if crate::narrowing::stays_vanilla(&c) {
                areas.insert(c.hash, crate::ap::names::area(&c.area).unwrap());
            }
        }
        // Link's Pocket is in no area, so its name has no prefix.
        names.remove(&oot_api::Check::LinksPocket.hash());
        let mut wrong: Vec<String> = (checks.iter())
            .filter(|c| !names.contains_key(&c.hash))
            .map(|c| format!("{} in {} has no name", c.hash, c.area))
            .collect();
        for (hash, name) in &names {
            match areas.get(hash) {
                None => wrong.push(format!("{hash} ({name}) isn't a dealt check")),
                Some(area) => {
                    let prefixes = prefixes(area).unwrap_or_else(|| panic!("no prefix for {area}"));
                    if !prefixes.iter().any(|p| name.starts_with(&format!("{p} "))) {
                        wrong.push(format!(
                            "{name} doesn't start with {}",
                            prefixes.join(" or ")
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
