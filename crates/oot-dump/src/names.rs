//! The names our own data gives what the game places, for the enums that
//! hold them. They need no dump: a name and its hash sit side by side.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

use crate::files;

/// The logic data's areas, from the workspace's root.
const AREAS: &str = "crates/zootr-logic/data/areas";
/// The hand-written names of what's placed and is no check, from the
/// workspace's root.
pub const PLACEMENTS: &str = "crates/oot-api/placements.toml";

/// The ability words written by hand and the ones derive writes, from the
/// workspace's root.
pub const ABILITIES: [&str; 2] = [
    "crates/zootr-logic/data/player/abilities.toml",
    "crates/zootr-logic/data/player/abilities.derived.toml",
];

/// Our own words, by what our code calls each ([`variant`]).
pub type Words = BTreeMap<String, String>;

/// A check with a name for players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// As its `checks.toml` has it.
    pub name: String,
    pub hash: u64,
    /// The folder of the logic data its `checks.toml` is in.
    pub area: String,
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
        let area = area(&rel).with_context(|| format!("{rel} is in no area"))?;
        for Entry { hash, name } in file.check {
            let Some(name) = name else { continue };
            let ours = variant(&name);
            spelled(&name, &ours)?;
            let area = area.to_owned();
            let check = Check { name, hash, area };
            if let Some(other) = found.named.insert(ours.clone(), check.clone()) {
                bail!("{:?} and {:?} would both be {ours}", other.name, check.name);
            }
        }
        found.files.push(rel);
    }
    Ok(found)
}

/// Every ability word of the workspace at `root`.
pub fn abilities(root: &Path) -> Result<Words> {
    let mut found = Words::new();
    for file in ABILITIES {
        let mut read = || {
            let text = std::fs::read_to_string(root.join(file))?;
            let table: toml::Table = toml::from_str(&text)?;
            table.keys().try_for_each(|word| name(&mut found, word))
        };
        read().context(file)?;
    }
    Ok(found)
}

/// Every area of the workspace at `root`: a folder of the logic data.
pub fn areas(root: &Path) -> Result<Words> {
    let files = files(root, AREAS, |_| true)?;
    let folders: BTreeSet<&str> = files.iter().filter_map(|(rel, _)| area(rel)).collect();
    let mut found = Words::new();
    folders.iter().try_for_each(|area| name(&mut found, area))?;
    Ok(found)
}

/// The area the file `rel` is in, by its path from the workspace's root.
fn area(rel: &str) -> Option<&str> {
    let under = rel.strip_prefix(AREAS)?.strip_prefix('/')?;
    under.split_once('/').map(|(area, _)| area)
}

/// Adds `word` to `words` by its name in our code.
fn name(words: &mut Words, word: &str) -> Result<()> {
    let ours = variant(word);
    spelled(word, &ours)?;
    if let Some(other) = words.insert(ours.clone(), word.to_owned()) {
        bail!("{other:?} and {word:?} would both be {ours}");
    }
    Ok(())
}

/// Each placement the workspace at `root` lists by hand, by its name. None is
/// one of `checks`, which have theirs.
pub fn placements(root: &Path, checks: &Checks) -> Result<BTreeMap<String, u64>> {
    let read = || {
        let listed: BTreeMap<String, u64> =
            toml::from_str(&std::fs::read_to_string(root.join(PLACEMENTS))?)?;
        let mut names: BTreeMap<u64, &str> = BTreeMap::new();
        for (name, &hash) in &listed {
            spelled(name, name)?;
            if let Some((ours, check)) = checks.named.iter().find(|(_, c)| c.hash == hash) {
                bail!("{name} is the check {:?}: use `Check::{ours}`", check.name);
            }
            if let Some(other) = names.insert(hash, name) {
                bail!("{other} and {name} are both {hash}");
            }
        }
        Ok(listed)
    };
    read().context(PLACEMENTS)
}

/// That `ours`, our code's spelling of `name`, can name a variant.
fn spelled(name: &str, ours: &str) -> Result<()> {
    ensure!(
        ours.starts_with(|c: char| c.is_ascii_uppercase())
            && ours.chars().all(|c| c.is_ascii_alphanumeric()),
        "{name:?} can't be a name in our code: it takes a letter, then letters and digits"
    );
    Ok(())
}

/// What our code calls `name`: its words run together, each one's
/// first letter raised, apostrophes dropped.
pub(crate) fn variant(name: &str) -> String {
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
    use crate::write_all;

    /// A workspace with these files under the logic data's areas.
    fn workspace(name: &str, files: &[(&str, &str)]) -> scratch::Scratch {
        let root = scratch::dir(name);
        write_all(&root.join(AREAS), files);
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
            .map(|(variant, c)| (&**variant, &*c.name, c.hash, &*c.area))
            .collect();
        assert_eq!(
            named,
            [
                ("FHFakeChest", "FH Fake Chest", 335, "fake-hill"),
                (
                    "FHFakesPot",
                    "FH Fake's Pot",
                    12345678901234567890,
                    "fake-hill"
                ),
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

    /// A workspace whose one check is hash 335 and whose list is `text`.
    fn listed(name: &str, text: &str) -> Result<BTreeMap<String, u64>> {
        let chest = "[[check]]\nhash = 335\nname = \"FH Fake Chest\"\n";
        let ws = workspace(name, &[("fake-hill/checks.toml", chest)]);
        std::fs::create_dir_all(ws.join(PLACEMENTS).parent().unwrap()).unwrap();
        std::fs::write(ws.join(PLACEMENTS), text).unwrap();
        placements(&ws, &checks(&ws)?)
    }

    #[test]
    fn every_listed_placement_is_read_by_its_name() {
        let text = "# Fake Hill\nFHFakeDoor = 12345678901234567890\nFakeBoss = 336\n";
        assert_eq!(
            listed("names-listed", text).unwrap(),
            [
                ("FHFakeDoor".to_owned(), 12345678901234567890),
                ("FakeBoss".to_owned(), 336)
            ]
            .into()
        );
    }

    #[test]
    fn a_listed_placement_with_another_name_is_refused() {
        for (text, scratch, want) in [
            (
                "FakeBox = 335\n",
                "names-check",
                "FakeBox is the check \"FH Fake Chest\": use `Check::FHFakeChest`",
            ),
            (
                "FakeBox = 336\nFakeDoor = 336\n",
                "names-both",
                "FakeBox and FakeDoor are both 336",
            ),
        ] {
            let err = listed(scratch, text).unwrap_err();
            assert_eq!(format!("{err:#}"), format!("{PLACEMENTS}: {want}"));
        }
    }

    #[test]
    fn a_listed_name_reads_like_a_checks() {
        for (name, scratch) in [("fakeBox", "names-lower"), ("Fake-Box", "names-dash")] {
            let err = listed(scratch, &format!("{name} = 336\n")).unwrap_err();
            let want = format!("{PLACEMENTS}: {name:?} can't be a name in our code");
            assert!(format!("{err:#}").starts_with(&want), "{err:#}");
        }
    }

    /// A workspace with these ability files.
    fn player(name: &str, hand: &str, derived: &str) -> scratch::Scratch {
        let root = scratch::dir(name);
        let [by_hand, by_rule] = ABILITIES;
        write_all(&root, &[(by_hand, hand), (by_rule, derived)]);
        root
    }

    #[test]
    fn every_ability_word_is_read_hand_and_derived() {
        let hand = "fake-hop = \"always\"\nfake-fire = { needs = \"fake-hop\", root = true }\n";
        let ws = player("abilities-read", hand, "kill-fake = \"fake-fire\"\n");
        let read = abilities(&ws).unwrap();
        let read: Vec<_> = read.iter().map(|(v, w)| (&**v, &**w)).collect();
        assert_eq!(
            read,
            [
                ("FakeFire", "fake-fire"),
                ("FakeHop", "fake-hop"),
                ("KillFake", "kill-fake"),
            ]
        );
    }

    #[test]
    fn two_words_that_would_share_a_name_are_refused() {
        let ws = player(
            "abilities-twice",
            "fake-hop = \"always\"\n",
            "fake--hop = \"never\"\n",
        );
        let err = format!("{:#}", abilities(&ws).unwrap_err());
        assert!(
            err.contains("\"fake-hop\" and \"fake--hop\" would both be FakeHop"),
            "{err}"
        );
    }

    #[test]
    fn an_area_is_a_folder_of_the_logic_data() {
        let ws = workspace(
            "areas-read",
            &[
                ("fake-hill/checks.toml", ""),
                ("fake-hill/room-1/links.toml", ""),
                ("fake-lake/place.toml", ""),
                // A file beside the areas is none of them.
                (".FakeStore", ""),
            ],
        );
        let read = areas(&ws).unwrap();
        let read: Vec<_> = read.iter().map(|(v, w)| (&**v, &**w)).collect();
        assert_eq!(read, [("FakeHill", "fake-hill"), ("FakeLake", "fake-lake")]);
    }
}
