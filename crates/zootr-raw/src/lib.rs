//! The game's files, read as they are. Nothing here decides what Link can
//! do, names a place, a check or an item, fits a number, or leaves out
//! something it read. Code that has to work the game out for itself builds
//! on this crate, so no crate of ours may sit below it but the readers.

pub mod arrivals;
pub mod attacks;
pub mod banc;
pub mod damage;
pub mod events;
pub mod exits;
#[cfg(test)]
mod fake;
pub mod filter;
pub mod flows;
pub mod form;
pub mod gamedata;
pub mod heat;
pub mod key;
pub mod maps;
pub mod mesh;
pub mod params;
pub mod physics;
pub mod placement;
pub mod pose;
pub mod presence;
pub mod rails;
pub mod shape;
pub mod wiring;

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    /// The crates of this repo it may reach, itself included.
    const ALLOWED: [&str; 7] = [
        "nup-format",
        "ounce-formats",
        "ounce-romfs",
        "scratch",
        "workspace-hack",
        "zbic",
        "zootr-raw",
    ];

    #[test]
    fn only_the_file_readers_sit_below_it() {
        let lock = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock");
        let lock: toml::Table = std::fs::read_to_string(lock).unwrap().parse().unwrap();
        // A crate of this repo has no source: it wasn't downloaded.
        let ours: BTreeMap<&str, &toml::Value> = lock["package"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p.get("source").is_none())
            .map(|p| (p["name"].as_str().unwrap(), p))
            .collect();
        let mut reached = BTreeSet::new();
        let mut next = vec!["zootr-raw"];
        while let Some(name) = next.pop() {
            if !ours.contains_key(name) || !reached.insert(name) {
                continue;
            }
            let below = ours[name].get("dependencies").and_then(|d| d.as_array());
            // A dependency is its name, then its version where two are locked.
            let names = below.into_iter().flatten().filter_map(|d| d.as_str());
            next.extend(names.filter_map(|d| d.split(' ').next()));
        }
        let extra: Vec<_> = reached.iter().filter(|n| !ALLOWED.contains(n)).collect();
        assert!(reached.contains("ounce-romfs"), "read no dependencies");
        assert!(extra.is_empty(), "zootr-raw reaches {extra:?}");
    }
}
