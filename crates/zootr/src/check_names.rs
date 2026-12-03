//! Each check's name for players, written by hand in `logic/names/`: the
//! app, the spoiler and Archipelago all show it. Archipelago YAMLs name
//! checks by it, so a name a release shipped never changes
//! (`ap::released`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use anyhow::{Context, Result, bail, ensure};

use crate::rules::data::{Lines, Origin};

/// The names files' folder under the data root.
const DIR: &str = "names/";

/// Whether the data file at `path` is a names file.
pub(crate) fn claims(path: &str) -> bool {
    path.starts_with(DIR)
}

/// Every names file built in, by its path in the data tree.
fn files() -> Vec<(&'static str, &'static str)> {
    (crate::rules::data::BUILT_IN.iter().copied())
        .filter(|(p, _)| claims(p))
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
    NAMES.get_or_init(|| parse(&files()).expect("logic/names"))
}

/// The prefixes a name in `area` (its Archipelago name) may start with.
pub fn prefixes(area: &str) -> Option<&'static [&'static str]> {
    PREFIXES.iter().find(|(a, _)| *a == area).map(|(_, p)| *p)
}

/// Each file's `hash = "name"` lines, checked: no check named twice, no
/// name used twice.
fn parse(files: &[(&str, &str)]) -> Result<Names> {
    let mut out = BTreeMap::new();
    let mut origins: BTreeMap<u64, Origin> = BTreeMap::new();
    for (path, text) in files {
        let lines = Lines::new(path, text);
        let table: BTreeMap<String, toml::Spanned<String>> =
            toml::from_str(text).with_context(|| format!("logic/{path}"))?;
        for (key, name) in table {
            let (name, origin) = lines.take(name);
            let hash: u64 = (key.parse()).with_context(|| format!("{origin}: {key}"))?;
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

    #[test]
    fn the_names_files_parse() {
        let names = parse(&files()).unwrap();
        let (hash, origin) = names.origins.first_key_value().unwrap();
        assert!(origin.path.starts_with(DIR) && origin.line > 0, "{hash}");
    }

    #[test]
    fn a_check_named_twice_is_refused() {
        let files = [
            ("a.toml", "1 = \"KF Fake Chest\""),
            ("b.toml", "1 = \"KF Other Fake Chest\""),
        ];
        assert!(parse(&files).is_err());
    }

    #[test]
    fn a_name_used_twice_is_refused() {
        let files = [("a.toml", "1 = \"KF Fake Chest\"\n2 = \"KF Fake Chest\"")];
        assert!(parse(&files).is_err());
    }

    /// Every check the export deals has a name, and every name is a dealt
    /// check (or a silver rupee spot) starting with its area's prefix.
    #[test]
    fn names_and_dealt_checks_match_one_to_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let names = parse(&files()).unwrap().names;
        let checks = crate::ap::export::checks(&romfs).unwrap();
        let mut areas: BTreeMap<u64, &str> = (checks.iter())
            .map(|c| (c.hash, crate::ap::names::area(&c.area).unwrap()))
            .collect();
        // The silver rupee spots are named, but Archipelago holds the
        // setting that deals them, so its export has none.
        for (map, _, spot) in crate::silver::spots(&romfs).unwrap() {
            areas.insert(spot, crate::ap::names::area(map).unwrap());
        }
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
