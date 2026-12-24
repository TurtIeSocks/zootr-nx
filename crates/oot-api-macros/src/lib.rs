//! The macro behind `oot-api`, which is what our code imports. It only turns
//! what `oot-dump` reads into Rust.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use oot_dump::names::{
    ABILITIES, Check, Checks, PLACEMENTS, Words, abilities, areas, checks, placements,
};
use oot_dump::{Placements, Quest, Quests, Source};
use proc_macro::{TokenStream, TokenTree};

/// The API of the dump at a path from the workspace's root: a type for each
/// quest with a const for each step, and the `Check`, `Placement`, `Ability`
/// and `Area` enums. For `oot-api` alone.
#[proc_macro]
pub fn dump(input: TokenStream) -> TokenStream {
    let made = || {
        let path = path(input.into_iter().next())?;
        let root = root()?;
        let source = Source::open(&root, &path)?;
        let checks = checks(&root)?;
        let ours = Ours {
            placements: placements(&root, &checks)?,
            checks,
            abilities: abilities(&root)?,
            areas: areas(&root)?,
        };
        if let Some(placed) = source.placements()? {
            in_game(&ours.placements, &placed)?;
        }
        Ok(api(&source.quests()?, &ours, &path))
    };
    or_error(made())
        .parse()
        .expect("the Rust written here parses")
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

/// The path in a string literal.
fn path(token: Option<TokenTree>) -> Result<String> {
    let text = token.map(|t| t.to_string()).unwrap_or_default();
    let path = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
    Ok(path
        .context("expected the dump's path, in quotes")?
        .to_owned())
}

/// The workspace of the crate being compiled.
fn root() -> Result<PathBuf> {
    let from = std::env::var("CARGO_MANIFEST_DIR").context("cargo runs the compiler")?;
    oot_dump::root(Path::new(&from))
}

/// The Rust for the `quests` of the dump at `path`, and for `ours`.
fn api(quests: &Quests, ours: &Ours, path: &str) -> String {
    let mut rust = format!(
        "/// The dump this comes from, by its path from the workspace's root.\n\
         pub const DUMP: &str = {path:?};\n"
    );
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
    // A changed file rebuilds what uses the names. From `oot-api`'s `src`.
    let files = ours.checks.files.iter().map(String::as_str);
    for file in files.chain([PLACEMENTS]).chain(ABILITIES) {
        let file = format!("../../../{file}");
        rust += &format!("const _: &str = include_str!({file:?});\n");
    }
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

/// `rust`, else a compile error that says what went wrong.
fn or_error(rust: Result<String>) -> String {
    rust.unwrap_or_else(|e| format!("::core::compile_error!({:?});", format!("{e:#}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oot_dump::Step;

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
        let rust = api(&quests, &Ours::default(), "dump/oot.nup");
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
        let rust = api(&Quests::new(), &ours, "dump/oot.nup");
        for want in [
            "#[repr(u64)]\npub enum Check {\n",
            "#[doc = \"`FH Fake's Pot`, 12345678901234567890.\"]\nFHFakesPot = 12345678901234567890,\n",
            "const _: &str = include_str!(\"../../../crates/fake/checks.toml\");\n",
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
        let rust = api(&Quests::new(), &ours, "dump/oot.nup");
        for want in [
            "#[repr(u64)]\npub enum Placement {\n",
            "#[doc = \"12345678901234567890.\"]\nFakeBoss = 12345678901234567890,\n",
            "const _: &str = include_str!(\"../../../crates/oot-api/placements.toml\");\n",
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
        let rust = api(&Quests::new(), &ours, "dump/oot.nup");
        for want in [
            "pub enum Ability {\n#[doc = \"`fake-fire`.\"]\nFakeFire,\n",
            "pub const ALL: &'static [Self] = &[Self::FakeFire, Self::FakeHop, ];",
            "const WORDS: &'static [&'static str] = &[\"fake-fire\", \"fake-hop\"];",
            "pub enum Area {\n#[doc = \"`fake-hill`.\"]\nFakeHill,\n",
            "const _: &str = include_str!(\"../../../crates/zootr-logic/data/player/abilities.toml\");\n",
            "const _: &str = include_str!(\"../../../crates/zootr-logic/data/player/abilities.derived.toml\");\n",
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

    #[test]
    fn the_dumps_path_is_there_for_the_lock_to_read_the_same_one() {
        let rust = api(&Quests::new(), &Ours::default(), "dump/oot.nup");
        let want = "pub const DUMP: &str = \"dump/oot.nup\";";
        assert!(rust.contains(want), "{rust}");
    }

    #[test]
    fn an_error_becomes_a_compile_error_with_its_cause() {
        assert_eq!(or_error(Ok("1".into())), "1");
        let err = anyhow::anyhow!("no \"x\"").context("reading");
        assert_eq!(
            or_error(Err(err)),
            r#"::core::compile_error!("reading: no \"x\"");"#
        );
    }
}
