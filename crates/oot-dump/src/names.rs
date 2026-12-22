//! The names our own data gives what the game places, for the enums that
//! hold them. They need no dump: a name and its hash sit side by side.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

use crate::files;

/// The logic data's areas, from the workspace's root.
const AREAS: &str = "crates/zootr-logic/data/areas";

/// A check with a name for players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// As its `checks.toml` has it.
    pub name: String,
    pub hash: u64,
}

/// Every named check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checks {
    /// By what our code calls each ([`variant`]).
    pub named: BTreeMap<String, Check>,
    /// The files they come from, from the workspace's root.
    pub files: Vec<String>,
}

/// What a `checks.toml` says of names.
#[derive(Deserialize)]
struct File {
    #[serde(default)]
    check: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    hash: u64,
    name: Option<String>,
}

/// The checks named in every `checks.toml` of the workspace at `root`.
pub fn checks(root: &Path) -> Result<Checks> {
    let mut found = Checks::default();
    for (rel, path) in files(root, AREAS, |_| true)? {
        if !rel.ends_with("/checks.toml") {
            continue;
        }
        let text = std::fs::read_to_string(path).with_context(|| rel.clone())?;
        let file: File = toml::from_str(&text).with_context(|| rel.clone())?;
        for Entry { hash, name } in file.check {
            let Some(name) = name else { continue };
            let ours = variant(&name);
            ensure!(
                ours.starts_with(|c: char| c.is_ascii_alphabetic()) && ours.is_ascii(),
                "{name:?} can't be a name in our code: it takes a letter, then letters and digits"
            );
            let check = Check { name, hash };
            if let Some(other) = found.named.insert(ours.clone(), check.clone()) {
                bail!("{:?} and {:?} would both be {ours}", other.name, check.name);
            }
        }
        found.files.push(rel);
    }
    Ok(found)
}

/// What our code calls the check `name`: its words run together, each one's
/// first letter raised, apostrophes dropped.
fn variant(name: &str) -> String {
    let name = name.replace('\'', "");
    (name.split(|c: char| !c.is_alphanumeric()))
        .flat_map(|word| {
            let mut rest = word.chars();
            let first = rest.next().map(|c| c.to_ascii_uppercase());
            first.into_iter().chain(rest)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A workspace with these files under the logic data's areas.
    fn workspace(name: &str, files: &[(&str, &str)]) -> scratch::Scratch {
        let root = scratch::dir(name);
        for (file, text) in files {
            let file = root.join(AREAS).join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        root
    }

    fn error(name: &str, text: &str) -> String {
        let ws = workspace(name, &[("fake-hill/checks.toml", text)]);
        format!("{:#}", checks(&ws).unwrap_err())
    }

    #[test]
    fn a_variant_is_the_name_run_together() {
        assert_eq!(
            variant("FH Fake Man's 2nd Big-Chest"),
            "FHFakeMans2ndBigChest"
        );
        assert_eq!(variant("Fake 1F west room pot 3"), "Fake1FWestRoomPot3");
    }

    #[test]
    fn every_named_check_in_every_checks_file_is_read() {
        let hill = "[[check]]\nhash = 335\nname = \"FH Fake Chest\"\n\n\
                    [[check]]\nhash = 336\nneeds = \"fake\"\n";
        let room = "[[check]]\nhash = 12345678901234567890\nname = \"FH Fake's Pot\"\n";
        let ws = workspace(
            "names-read",
            &[
                ("fake-hill/checks.toml", hill),
                ("fake-hill/room-1/checks.toml", room),
                (
                    "fake-hill/room-1/links.toml",
                    "[[check]]\nhash = 7\nname = \"Not one\"\n",
                ),
            ],
        );
        let read = checks(&ws).unwrap();
        let named: Vec<_> = (read.named.iter())
            .map(|(variant, c)| (&**variant, &*c.name, c.hash))
            .collect();
        assert_eq!(
            named,
            [
                ("FHFakeChest", "FH Fake Chest", 335),
                ("FHFakesPot", "FH Fake's Pot", 12345678901234567890),
            ]
        );
        let at = |file: &str| format!("{AREAS}/fake-hill/{file}");
        assert_eq!(read.files, [at("checks.toml"), at("room-1/checks.toml")]);
    }

    #[test]
    fn two_names_our_spelling_makes_one_are_refused() {
        let text = "[[check]]\nhash = 335\nname = \"FH Fake Pot 1\"\n\
                    [[check]]\nhash = 336\nname = \"FH Fake Pot1\"\n";
        assert_eq!(
            error("names-two", text),
            "\"FH Fake Pot 1\" and \"FH Fake Pot1\" would both be FHFakePot1"
        );
    }

    #[test]
    fn a_name_code_cannot_spell_is_refused() {
        for (name, scratch) in [
            ("1st Fake Pot", "names-digit"),
            ("FH Fak\u{e9} Pot", "names-accent"),
        ] {
            let text = format!("[[check]]\nhash = 335\nname = \"{name}\"\n");
            assert_eq!(
                error(scratch, &text),
                format!(
                    "{name:?} can't be a name in our code: it takes a letter, then letters and digits"
                )
            );
        }
    }

    #[test]
    fn a_file_that_does_not_parse_is_named() {
        let found = error("names-bad", "[[check]\n");
        assert!(
            found.starts_with(&format!("{AREAS}/fake-hill/checks.toml: ")),
            "{found}"
        );
    }
}
