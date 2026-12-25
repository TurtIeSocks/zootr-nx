//! What `oot-api`'s build script writes: the Rust our code imports.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Result, ensure};

use crate::known::{NAMES_LOCK, NAMES_TOML, Names};
use crate::names::{
    ABILITIES, Check, Checks, PLACEMENTS, Words, abilities, areas, checks, placements, variant,
};
use crate::script::{self, Made};
use crate::{CHECKS_LOCK, ChecksLock, Given, Held, LOCK, Placements, Quest, Quests, Source};

/// All that `oot-api`'s build script does: writes `api.rs` for the crate to
/// include, and tells cargo what to run it again for.
pub fn build() -> Result<()> {
    script::run("api.rs", made)
}

/// The API, by the dump or else by the locks: a type for each quest with a
/// const for each step, and the `Check`, `Placement`, `Ability` and `Area`
/// enums.
fn made(given: &Given) -> Result<Made> {
    let (root, source) = (&*given.root, Source::open(given)?);
    let checks = checks(root)?;
    let ours = Ours {
        placements: placements(root, &checks)?,
        checks,
        held: ChecksLock::committed(root, given.dump.is_some())?,
        names: Names::ours(root, given.dump.is_some())?,
        abilities: abilities(root)?,
        areas: areas(root)?,
    };
    if let Some(placed) = source.placements()? {
        in_game(&ours.placements, &placed)?;
    }
    let files = ours.checks.files.iter().map(String::as_str);
    let mut from: Vec<PathBuf> = files
        .chain([PLACEMENTS, CHECKS_LOCK, NAMES_LOCK, NAMES_TOML])
        .chain(ABILITIES)
        .map(|file| root.join(file))
        .collect();
    from.push(given.dump.clone().unwrap_or_else(|| root.join(LOCK)));
    from.extend(given.lock.clone());
    let rust = api(&source.quests()?, &ours);
    Ok(Made { rust, from })
}

/// What our own files name.
#[derive(Default)]
struct Ours {
    checks: Checks,
    held: ChecksLock,
    /// What our code calls the items and maps in `held`.
    names: Names,
    placements: BTreeMap<String, u64>,
    abilities: Words,
    areas: Words,
}

impl Ours {
    /// What `check`'s doc comment says: its name for players, then its area, the
    /// item it holds and its maps, each a link to what our code calls it.
    fn about(&self, Check { name, hash, area }: &Check) -> String {
        let area = variant(area);
        let mut doc = format!("`{name}`, in [`{area}`](Area::{area}).");
        let Held { item, maps } = self.held.0.get(hash).cloned().unwrap_or_default();
        let on: Vec<String> = maps.iter().map(|map| self.link("map", *map)).collect();
        let on = on.join(" and ");
        doc += &match (item.map(|item| self.link("item", item)), on.is_empty()) {
            (Some(item), false) => format!(" Holds {item}, on {on}."),
            (Some(item), true) => format!(" Holds {item}."),
            (None, false) => format!(" On {on}."),
            (None, true) => String::new(),
        };
        doc
    }

    /// A link to the const of the `list` name hashed `hash`, or that hash where
    /// our code has no name for it.
    fn link(&self, list: &str, hash: u64) -> String {
        match self.names.of(list, hash) {
            Some(name) => format!("[`{name}`](known::{list}::{name})"),
            None => format!("`#{hash:016x}`"),
        }
    }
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
        (ours.checks.named.iter()).map(|(v, check)| (v, check.hash, ours.about(check))),
    );
    rust += &rows(&ours.checks, &ours.held);
    rust += &hashes(
        "Placement",
        "One actor placed in the game's maps that is no named check, worth its hash.",
        (ours.placements.iter()).map(|(v, hash)| (v, *hash, format!("{hash}."))),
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
/// and its doc comment.
fn hashes<'a>(
    name: &str,
    doc: &str,
    all: impl Iterator<Item = (&'a String, u64, String)>,
) -> String {
    let variants: String = all
        .map(|(variant, hash, doc)| format!("#[doc = {doc:?}]\n{variant} = {hash},\n"))
        .collect();
    format!(
        "/// {doc}\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\n\
         #[repr(u64)]\n\
         pub enum {name} {{\n{variants}}}\n"
    )
}

/// What the `Check` enum knows of each of `checks`: its name for players, its
/// area, and what it holds by `held`. One the table doesn't have yet holds
/// nothing and is on no map, which `oot-api` tests for.
fn rows(checks: &Checks, held: &ChecksLock) -> String {
    let each: String = checks
        .named
        .keys()
        .map(|v| format!("Self::{v}, "))
        .collect();
    let rows: String = (checks.named.iter())
        .map(|(v, Check { name, hash, area })| {
            let Held { item, maps } = held.0.get(hash).cloned().unwrap_or_default();
            let item = item.map(|item| format!("&ItemName(known::Name({item:#018x}))"));
            let item = item.map_or("None".to_owned(), |item| format!("Some({item})"));
            let maps: String = (maps.iter())
                .map(|map| format!("&MapName(known::Name({map:#018x})), "))
                .collect();
            let area = variant(area);
            format!(
                "Self::{v} => &Row {{ name: {name:?}, area: Area::{area}, item: {item}, \
                 maps: &[{maps}] }},\n"
            )
        })
        .collect();
    format!(
        "impl Check {{\n\
         /// Every check, by its name in our code.\n\
         pub const ALL: &'static [Self] = &[{each}];\n\
         const fn row(self) -> &'static Row {{\nmatch self {{\n{rows}}}\n}}\n\
         }}\n"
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
    use std::path::Path;

    use super::*;
    use crate::source::given;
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
        let check = Check {
            name: "FH Fake's Pot".to_owned(),
            hash: 12345678901234567890,
            area: "fake-hill".to_owned(),
        };
        let checks = Checks {
            named: [("FHFakesPot".to_owned(), check)].into(),
            files: vec!["crates/fake/checks.toml".to_owned()],
        };
        let held = Held {
            item: Some(0xab),
            maps: vec![0xcd, 0xef],
        };
        let mut names = Names::default();
        names.written("item", "FAKE_BOMB", "ab").unwrap();
        names.written("map", "FAKE_HILL_CHILD", "cd").unwrap();
        let ours = Ours {
            checks,
            held: ChecksLock([(12345678901234567890, held)].into()),
            names,
            ..Ours::default()
        };
        let rust = api(&Quests::new(), &ours);
        for want in [
            "#[repr(u64)]\npub enum Check {\n",
            // The second map has no const to link to.
            "#[doc = \"`FH Fake's Pot`, in [`FakeHill`](Area::FakeHill). \
             Holds [`FAKE_BOMB`](known::item::FAKE_BOMB), \
             on [`FAKE_HILL_CHILD`](known::map::FAKE_HILL_CHILD) and `#00000000000000ef`.\"]\nFHFakesPot = 12345678901234567890,\n",
            "pub const ALL: &'static [Self] = &[Self::FHFakesPot, ];",
            "Self::FHFakesPot => &Row { name: \"FH Fake's Pot\", area: Area::FakeHill, \
             item: Some(&ItemName(known::Name(0x00000000000000ab))), \
             maps: &[&MapName(known::Name(0x00000000000000cd)), \
             &MapName(known::Name(0x00000000000000ef)), ] },\n",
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
                (CHECKS_LOCK, ""),
                (NAMES_LOCK, ""),
                (NAMES_TOML, ""),
                (ABILITIES[0], ""),
                (ABILITIES[1], ""),
                (CHECKS, ""),
            ],
        );
        root
    }

    #[test]
    fn a_checks_docs_link_to_the_names_in_the_lock() {
        let ws = workspace("api-linked");
        write_all(
            &ws,
            &[
                (CHECKS, "[[check]]\nhash = 7\nname = \"FH Pot\"\n"),
                (CHECKS_LOCK, "7 00000000000000ab 00000000000000cd\n"),
                (NAMES_LOCK, "item FAKE_BOMB 00000000000000ab\n"),
                (NAMES_TOML, "[map]\nFAKE_HILL = \"00000000000000cd\"\n"),
            ],
        );
        let rust = made(&given(&ws, None, None)).unwrap().rust;
        for link in ["(known::item::FAKE_BOMB)", "(known::map::FAKE_HILL)"] {
            assert!(rust.contains(link), "no {link} in\n{rust}");
        }
    }

    #[test]
    fn a_build_watches_only_files_that_are_there() {
        let ws = workspace("api-watched");
        let dump = fixture::dump("api-watched-dump");
        for dump in [None, Some(&*dump)] {
            let from = made(&given(&ws, dump, None)).unwrap().from;
            assert!(from.iter().all(|file| file.is_file()), "{from:?}");
            let ours = [CHECKS, PLACEMENTS, CHECKS_LOCK, NAMES_LOCK, NAMES_TOML];
            let ours = [&ours[..], &ABILITIES].concat().into_iter();
            let ours: Vec<_> = ours.map(|f| ws.join(f)).collect();
            let read = dump.map_or_else(|| ws.join(LOCK), Path::to_owned);
            assert_eq!(from, [&ours[..], &[read]].concat());
        }
    }

    #[test]
    fn the_quests_are_the_dumps_or_else_the_locks() {
        let ws = workspace("api-quests");
        let dump = fixture::dump("api-quests-dump");
        write_all(&ws, &[("oot.lock", "quest GetFakeRock cd 7 5=Step01\n")]);
        let theirs = ws.join("oot.lock");
        let quests = |dump, lock| {
            let made = made(&given(&ws, dump, lock)).unwrap();
            made.rust.matches("A quest's").count()
        };
        assert_eq!((quests(None, None), quests(Some(&*dump), None)), (1, 2));
        assert_eq!(
            quests(None, Some(&*theirs)),
            2,
            "a project's lock adds its own"
        );
    }
}
