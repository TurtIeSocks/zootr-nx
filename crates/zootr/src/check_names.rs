//! Each check's name for players, written by hand in `logic/names/`: the
//! app, the spoiler and Archipelago all show it. Archipelago YAMLs name
//! checks by it, so a name a release shipped never changes
//! (`ap::released`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use anyhow::{Context, Result, ensure};

/// Every names file, by name. A test keeps this in step with `logic/names/`.
const FILES: &[(&str, &str)] = &[
    (
        "bottom-of-the-well.toml",
        include_str!("../logic/names/bottom-of-the-well.toml"),
    ),
    (
        "death-mountain-crater.toml",
        include_str!("../logic/names/death-mountain-crater.toml"),
    ),
    (
        "death-mountain-trail.toml",
        include_str!("../logic/names/death-mountain-trail.toml"),
    ),
    (
        "deku-tree.toml",
        include_str!("../logic/names/deku-tree.toml"),
    ),
    (
        "desert-colossus.toml",
        include_str!("../logic/names/desert-colossus.toml"),
    ),
    (
        "dodongos-cavern.toml",
        include_str!("../logic/names/dodongos-cavern.toml"),
    ),
    (
        "dream-world.toml",
        include_str!("../logic/names/dream-world.toml"),
    ),
    (
        "fire-temple.toml",
        include_str!("../logic/names/fire-temple.toml"),
    ),
    (
        "forest-temple.toml",
        include_str!("../logic/names/forest-temple.toml"),
    ),
    (
        "ganons-castle.toml",
        include_str!("../logic/names/ganons-castle.toml"),
    ),
    (
        "gerudo-training-ground.toml",
        include_str!("../logic/names/gerudo-training-ground.toml"),
    ),
    (
        "gerudo-valley.toml",
        include_str!("../logic/names/gerudo-valley.toml"),
    ),
    (
        "gerudos-fortress.toml",
        include_str!("../logic/names/gerudos-fortress.toml"),
    ),
    (
        "goron-city.toml",
        include_str!("../logic/names/goron-city.toml"),
    ),
    (
        "graveyard.toml",
        include_str!("../logic/names/graveyard.toml"),
    ),
    (
        "haunted-wasteland.toml",
        include_str!("../logic/names/haunted-wasteland.toml"),
    ),
    (
        "hyrule-castle.toml",
        include_str!("../logic/names/hyrule-castle.toml"),
    ),
    (
        "hyrule-field.toml",
        include_str!("../logic/names/hyrule-field.toml"),
    ),
    (
        "ice-cavern.toml",
        include_str!("../logic/names/ice-cavern.toml"),
    ),
    (
        "jabu-jabus-belly.toml",
        include_str!("../logic/names/jabu-jabus-belly.toml"),
    ),
    (
        "kakariko-village.toml",
        include_str!("../logic/names/kakariko-village.toml"),
    ),
    (
        "kokiri-forest.toml",
        include_str!("../logic/names/kokiri-forest.toml"),
    ),
    (
        "lost-woods.toml",
        include_str!("../logic/names/lost-woods.toml"),
    ),
    ("market.toml", include_str!("../logic/names/market.toml")),
    (
        "outside-ganons-castle.toml",
        include_str!("../logic/names/outside-ganons-castle.toml"),
    ),
    (
        "sacred-forest-meadow.toml",
        include_str!("../logic/names/sacred-forest-meadow.toml"),
    ),
    (
        "shadow-temple.toml",
        include_str!("../logic/names/shadow-temple.toml"),
    ),
    (
        "spirit-temple.toml",
        include_str!("../logic/names/spirit-temple.toml"),
    ),
    (
        "water-temple.toml",
        include_str!("../logic/names/water-temple.toml"),
    ),
    (
        "zoras-domain.toml",
        include_str!("../logic/names/zoras-domain.toml"),
    ),
    (
        "zoras-fountain.toml",
        include_str!("../logic/names/zoras-fountain.toml"),
    ),
    (
        "zoras-river.toml",
        include_str!("../logic/names/zoras-river.toml"),
    ),
];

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
    static NAMES: OnceLock<BTreeMap<u64, String>> = OnceLock::new();
    // The tests parse every file, so this never fails in a build.
    NAMES.get_or_init(|| parse(FILES).expect("logic/names"))
}

/// The prefixes a name in `area` (its Archipelago name) may start with.
pub fn prefixes(area: &str) -> Option<&'static [&'static str]> {
    PREFIXES.iter().find(|(a, _)| *a == area).map(|(_, p)| *p)
}

/// Each file's `hash = "name"` lines, checked: no check named twice, no
/// name used twice.
fn parse(files: &[(&str, &str)]) -> Result<BTreeMap<u64, String>> {
    let mut out = BTreeMap::new();
    for (file, text) in files {
        let table: BTreeMap<String, String> =
            toml::from_str(text).with_context(|| format!("names/{file}"))?;
        for (key, name) in table {
            let hash: u64 = (key.parse()).with_context(|| format!("names/{file}: {key}"))?;
            ensure!(
                out.insert(hash, name).is_none(),
                "names/{file}: check {hash} is named twice"
            );
        }
    }
    let mut seen = BTreeSet::new();
    for name in out.values() {
        ensure!(seen.insert(name), "two checks are named {name}");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_files_parse() {
        parse(FILES).unwrap();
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

    #[test]
    fn every_names_file_is_built_in() {
        let dir = format!("{}/names", crate::rules::LOGIC_DIR);
        let on_disk: BTreeSet<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|f| !f.starts_with('.'))
            .collect();
        let built: BTreeSet<String> = FILES.iter().map(|f| f.0.to_owned()).collect();
        assert_eq!(on_disk, built);
    }

    /// Every check the export deals has a name, and every name is a dealt
    /// check (or a silver rupee spot) starting with its area's prefix.
    #[test]
    fn names_and_dealt_checks_match_one_to_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let names = parse(FILES).unwrap();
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
