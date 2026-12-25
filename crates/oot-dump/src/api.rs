//! What `oot-api`'s build script writes: the Rust our code imports.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::names::{
    ABILITIES, Check, Checks, PLACEMENTS, Words, abilities, areas, checks, placements,
};
use crate::{LOCK, OOT_DUMP, Placements, Quest, Quests, Source, dump_at, root};

/// All that `oot-api`'s build script does: writes `api.rs` for the crate to
/// include, and tells cargo what to run it again for.
pub fn build() -> Result<()> {
    let of_cargo = |name| std::env::var_os(name).with_context(|| format!("cargo sets {name}"));
    let root = root(Path::new(&of_cargo("CARGO_MANIFEST_DIR")?))?;
    let dump = dump_at(&root, std::env::var_os(OOT_DUMP).as_deref())?;
    let made = made(&root, dump.as_deref())?;
    std::fs::write(Path::new(&of_cargo("OUT_DIR")?).join("api.rs"), made.rust)?;
    println!("cargo::rerun-if-env-changed={OOT_DUMP}");
    for file in made.from {
        println!("cargo::rerun-if-changed={}", file.display());
    }
    Ok(())
}

/// The Rust, and each file it was made from. Every one of them is there:
/// cargo runs a script again on each build for a file that isn't.
struct Made {
    rust: String,
    from: Vec<PathBuf>,
}

/// The API of the workspace at `root`, by `dump` or else by the lock: a type
/// for each quest with a const for each step, and the `Check`, `Placement`,
/// `Ability` and `Area` enums.
fn made(root: &Path, dump: Option<&Path>) -> Result<Made> {
    let source = Source::open(root, dump)?;
    let checks = checks(root)?;
    let ours = Ours {
        placements: placements(root, &checks)?,
        checks,
        abilities: abilities(root)?,
        areas: areas(root)?,
    };
    if let Some(placed) = source.placements()? {
        in_game(&ours.placements, &placed)?;
    }
    let files = ours.checks.files.iter().map(String::as_str);
    let mut from: Vec<PathBuf> = (files.chain([PLACEMENTS]).chain(ABILITIES))
        .map(|file| root.join(file))
        .collect();
    from.push(dump.map_or_else(|| root.join(LOCK), Path::to_owned));
    let rust = api(&source.quests()?, &ours);
    Ok(Made { rust, from })
}

/// What our own files name.
#[derive(Default)]
struct Ours {
    checks: Checks,
    placements: BTreeMap<String, u64>,
    abilities: Words,
    areas: Words,
}

/// That each of our `listed` placements is one of the game's.
fn in_game(listed: &BTreeMap<String, u64>, placed: &Placements) -> Result<()> {
    for (name, hash) in listed {
        ensure!(
            placed.contains(hash),
            "{PLACEMENTS}: the game places no {name}, {hash}"
        );
    }
    Ok(())
}

/// The Rust for the game's `quests`, and for `ours`.
fn api(quests: &Quests, ours: &Ours) -> String {
    let mut rust = String::new();
    for (quest, Quest { name, steps }) in quests {
        let saved: Vec<u32> = steps.iter().map(|s| s.saved).collect();
        let named = steps
            .iter()
            .enumerate()
            .filter_map(|(at, s)| Some((at, s.name.as_ref()?)));
        let consts: String = named
            .map(|(at, step)| {
                format!(
                    "pub const {step}: crate::Step = \
                     crate::Step::new({name:#x}, Self::SAVED, {at}, {step:?});\n"
                )
            })
            .collect();
        rust += &format!(
            "/// A quest's steps.\n\
             pub enum {quest} {{}}\n\
             #[allow(non_upper_case_globals)]\n\
             impl {quest} {{\n\
             const SAVED: &'static [u32] = &{saved:?};\n\
             {consts}}}\n"
        );
    }
    rust += &hashes(
        "Check",
        "A check with a name for players, worth its hash.",
        (ours.checks.named.iter())
            .map(|(v, Check { name, hash })| (v, *hash, format!("`{name}`, "))),
    );
    rust += &hashes(
        "Placement",
        "One actor placed in the game's maps that is no named check, worth its hash.",
        (ours.placements.iter()).map(|(v, hash)| (v, *hash, String::new())),
    );
    rust += &words(
        "Ability",
        "What the rules say Link can do: a word of `player/abilities.toml`, or one derive wrote.",
        &ours.abilities,
    );
    rust += &words("Area", "A folder of the logic data.", &ours.areas);
    // Every one of them there was: `oot-api` tests that none came since.
    rust += &format!(
        "#[cfg(test)]\nconst CHECKS_FILES: &[&str] = &{:?};\n",
        ours.checks.files
    );
    rust
}

/// The enum `name`, a variant for each of `all`: what it's called, its hash,
/// and what its doc comment says before that hash.
fn hashes<'a>(
    name: &str,
    doc: &str,
    all: impl Iterator<Item = (&'a String, u64, String)>,
) -> String {
    let variants: String = all
        .map(|(variant, hash, says)| {
            let doc = format!("{says}{hash}.");
            format!("#[doc = {doc:?}]\n{variant} = {hash},\n")
        })
        .collect();
    format!(
        "/// {doc}\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\n\
         #[repr(u64)]\n\
         pub enum {name} {{\n{variants}}}\n"
    )
}

/// The enum `name`, a variant for each of `all`, and the word of each.
fn words(name: &str, doc: &str, all: &Words) -> String {
    let variants: String = all
        .iter()
        .map(|(variant, word)| {
            let doc = format!("`{word}`.");
            format!("#[doc = {doc:?}]\n{variant},\n")
        })
        .collect();
    let each: String = all.keys().map(|v| format!("Self::{v}, ")).collect();
    let said: Vec<&String> = all.values().collect();
    format!(
        "/// {doc}\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\n\
         pub enum {name} {{\n{variants}}}\n\
         impl {name} {{\n\
         pub const ALL: &'static [Self] = &[{each}];\n\
         const WORDS: &'static [&'static str] = &{said:?};\n\
         }}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Step, fixture, write_all};

    fn step(saved: u32, name: Option<&str>) -> Step {
        let name = name.map(str::to_owned);
        Step { saved, name }
    }

    #[test]
    fn a_quest_is_a_type_with_a_const_for_each_named_step() {
        let steps = vec![
            step(7, None),
            step(5, Some("Step01")),
            step(9, Some("Step01_2")),
        ];
        let quests = [("SageOfFake".to_owned(), Quest { name: 0xab, steps })].into();
        let rust = api(&quests, &Ours::default());
        for want in [
            "pub enum SageOfFake {}",
            "const SAVED: &'static [u32] = &[7, 5, 9];",
            "pub const Step01: crate::Step = crate::Step::new(0xab, Self::SAVED, 1, \"Step01\");",
            "pub const Step01_2: crate::Step = crate::Step::new(0xab, Self::SAVED, 2, \"Step01_2\");",
        ] {
            assert!(rust.contains(want), "no {want} in\n{rust}");
        }
        assert_eq!(rust.matches("crate::Step::new").count(), 2, "{rust}");
    }

    #[test]
    fn a_check_is_a_variant_worth_its_hash() {
        let (name, hash) = ("FH Fake's Pot".to_owned(), 12345678901234567890);
        let checks = Checks {
            named: [("FHFakesPot".to_owned(), Check { name, hash })].into(),
            files: vec!["crates/fake/checks.toml".to_owned()],
        };
        let ours = Ours {
            checks,
            ..Ours::default()
        };
        let rust = api(&Quests::new(), &ours);
        for want in [
            "#[repr(u64)]\npub enum Check {\n",
            "#[doc = \"`FH Fake's Pot`, 12345678901234567890.\"]\nFHFakesPot = 12345678901234567890,\n",
        ] {
            assert!(rust.contains(want), "no {want} in\n{rust}");
        }
    }

    #[test]
    fn a_placement_is_a_variant_worth_its_hash() {
        let ours = Ours {
            placements: [("FakeBoss".to_owned(), 12345678901234567890)].into(),
            ..Ours::default()
        };
        let rust = api(&Quests::new(), &ours);
        for want in [
            "#[repr(u64)]\npub enum Placement {\n",
            "#[doc = \"12345678901234567890.\"]\nFakeBoss = 12345678901234567890,\n",
        ] {
            assert!(rust.contains(want), "no {want} in\n{rust}");
        }
    }

    #[test]
    fn a_word_is_a_variant_beside_its_text() {
        let words = |all: &[(&str, &str)]| {
            (all.iter())
                .map(|(v, w)| ((*v).to_owned(), (*w).to_owned()))
                .collect()
        };
        let ours = Ours {
            abilities: words(&[("FakeFire", "fake-fire"), ("FakeHop", "fake-hop")]),
            areas: words(&[("FakeHill", "fake-hill")]),
            ..Ours::default()
        };
        let rust = api(&Quests::new(), &ours);
        for want in [
            "pub enum Ability {\n#[doc = \"`fake-fire`.\"]\nFakeFire,\n",
            "pub const ALL: &'static [Self] = &[Self::FakeFire, Self::FakeHop, ];",
            "const WORDS: &'static [&'static str] = &[\"fake-fire\", \"fake-hop\"];",
            "pub enum Area {\n#[doc = \"`fake-hill`.\"]\nFakeHill,\n",
        ] {
            assert!(rust.contains(want), "no {want} in\n{rust}");
        }
    }

    #[test]
    fn a_placement_the_game_does_not_have_is_refused_by_its_name() {
        let listed = [("FakeBoss".to_owned(), 335), ("FakeBox".to_owned(), 336)].into();
        let err = in_game(&listed, &[335].into()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "crates/oot-api/placements.toml: the game places no FakeBox, 336"
        );
        assert!(in_game(&listed, &[335, 336].into()).is_ok());
    }

    const CHECKS: &str = "crates/zootr-logic/data/areas/fake-hill/checks.toml";

    /// A workspace with each of our files, whose lock names a quest.
    fn workspace(name: &str) -> scratch::Scratch {
        let root = scratch::dir(name);
        write_all(
            &root,
            &[
                (LOCK, "quest SageOfFake ab 7\n"),
                (PLACEMENTS, ""),
                (ABILITIES[0], ""),
                (ABILITIES[1], ""),
                (CHECKS, ""),
            ],
        );
        root
    }

    #[test]
    fn a_build_watches_only_files_that_are_there() {
        let ws = workspace("api-watched");
        let dump = fixture::dump("api-watched-dump");
        for dump in [None, Some(&*dump)] {
            let from = made(&ws, dump).unwrap().from;
            assert!(from.iter().all(|file| file.is_file()), "{from:?}");
            let ours = [CHECKS, PLACEMENTS, ABILITIES[0], ABILITIES[1]].map(|f| ws.join(f));
            let read = dump.map_or_else(|| ws.join(LOCK), Path::to_owned);
            assert_eq!(from, [&ours[..], &[read]].concat());
        }
    }

    #[test]
    fn the_quests_are_the_dumps_or_else_the_locks() {
        let ws = workspace("api-quests");
        let dump = fixture::dump("api-quests-dump");
        let quests = |dump| made(&ws, dump).unwrap().rust.matches("A quest's").count();
        assert_eq!((quests(None), quests(Some(&dump))), (1, 2));
    }
}
