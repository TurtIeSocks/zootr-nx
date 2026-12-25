//! The game's names as consts, for `zootr-game`'s build script: `known::item`
//! and the eight lists beside it.
//!
//! A dump gives every name ([`Dump::known`]). Without one there are those in
//! [`NAMES_LOCK`], which our source uses, and in [`NAMES_TOML`], which no dump
//! gives as they are.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, ensure};

use crate::lock::wrong;
use crate::script::{self, Made};
use crate::{Dump, Given, Lock, hash};

mod listed;

/// The names our source uses, from the workspace's root.
pub const NAMES_LOCK: &str = "crates/zootr-game/names.lock";
/// The names written by hand, from the workspace's root.
pub const NAMES_TOML: &str = "crates/zootr-game/names.toml";

/// One of the lists the names are sorted into.
struct List {
    /// Its module in `known`.
    name: &'static str,
    /// The type of its names.
    kind: &'static str,
    /// What each of its names starts with, which our spelling leaves out.
    start: &'static str,
    /// The module's doc comment.
    doc: &'static str,
}

/// What the game starts the name of a cutscene with, and of what plays only in
/// one. The cutscenes' own list leaves it out and the others write it `DEMO_`,
/// since an actor can have a twin without it.
const DEMO: &str = "Dm_";

/// Every list, by name.
const LISTS: [List; 9] = [
    List {
        name: "actor",
        kind: "ActorName",
        start: "",
        doc: "The actors that are no item: a person, an enemy, a chest, a door.",
    },
    List {
        name: "area",
        kind: "AreaName",
        start: "",
        doc: "What the maps of one place share a name by. A dungeon is a map and an area by one name.",
    },
    List {
        name: "entry",
        kind: "EntryName",
        start: "",
        doc: "What only a flow holds: its entry points, and what its events do.",
    },
    List {
        name: "flag",
        kind: "FlagName",
        start: "",
        doc: "The entries of the game's saved data: flags, counts, values and structs of them.",
    },
    List {
        name: "flow",
        kind: "FlowName",
        start: "",
        doc: "The event flows, and the rows of the event table. A cutscene is in [`scene`].",
    },
    List {
        name: "item",
        kind: "ItemName",
        start: "Item_",
        doc: "The rows of the game's item table.",
    },
    List {
        name: "map",
        kind: "MapName",
        start: "",
        doc: "The maps, each with its age where a place has one of each.",
    },
    List {
        name: "module",
        kind: "ModuleName",
        start: "",
        doc: "The graphs in `Logic/` that the game runs for a map, a room or an actor.",
    },
    List {
        name: "scene",
        kind: "FlowName",
        start: DEMO,
        doc: "The cutscenes: the flows whose name starts with `Dm_`.",
    },
];

/// The list called `name`, as this crate holds it.
pub(crate) fn list(name: &str) -> Option<&'static str> {
    LISTS.iter().map(|l| l.name).find(|&l| l == name)
}

/// One of the game's names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// The name, as [`hash`] makes it.
    pub hash: u64,
    /// The name itself, which only a dump gives.
    pub text: Option<String>,
}

/// Names by their list and our spelling.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names(pub BTreeMap<&'static str, BTreeMap<String, Known>>);

impl Names {
    pub fn get(&self, list: &str, name: &str) -> Option<&Known> {
        self.0.get(list)?.get(name)
    }

    /// Our spelling of the name hashed `hash` in `list`.
    pub fn of(&self, list: &str, hash: u64) -> Option<&str> {
        let mut names = self.0.get(list)?.iter();
        Some(names.find(|(_, known)| known.hash == hash)?.0)
    }

    /// The names in the workspace at `root` that every build has, spelled the
    /// same with a dump and without: those our source uses, and those written by
    /// hand. `dumped` as in [`Names::lock`].
    pub fn ours(root: &Path, dumped: bool) -> Result<Self> {
        let mut names = Self::lock(root, dumped)?;
        names.extend(Self::by_hand(root)?);
        Ok(names)
    }

    /// Each name with its list and our spelling.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &str, &Known)> {
        (self.0.iter()).flat_map(|(list, names)| names.iter().map(|(n, k)| (*list, &**n, k)))
    }

    /// Adds `known`, over one spelled the same that's another of the game's.
    /// One that's here already keeps its text.
    pub(crate) fn add(&mut self, list: &'static str, name: String, known: Known) {
        let names = self.0.entry(list).or_default();
        if names.get(&name).is_none_or(|k| k.hash != known.hash) {
            names.insert(name, known);
        }
    }

    fn extend(&mut self, other: Self) {
        for (list, names) in other.0 {
            for (name, known) in names {
                self.add(list, name, known);
            }
        }
    }

    /// Adds the name a person or a lock wrote.
    pub(crate) fn written(&mut self, name_of: &str, name: &str, hash: &str) -> Result<()> {
        let list = list(name_of).with_context(|| format!("no list called {name_of}"))?;
        let sign = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
        ensure!(
            name.chars().all(sign) && name.starts_with(|c: char| !c.is_ascii_digit()),
            "{name} isn't a const's name"
        );
        let hash = u64::from_str_radix(hash, 16).with_context(|| format!("{name}'s hash"))?;
        self.add(list, name.to_owned(), Known { hash, text: None });
        Ok(())
    }

    /// The names in [`NAMES_LOCK`] of the workspace at `root`. A build with a
    /// dump skips a line that can't be read (`wrong`).
    pub fn lock(root: &Path, dumped: bool) -> Result<Self> {
        let text = std::fs::read_to_string(root.join(NAMES_LOCK)).context(NAMES_LOCK)?;
        let lock = Lock::read(&text, wrong(dumped));
        Ok(lock.context(NAMES_LOCK)?.names)
    }

    /// The names in [`NAMES_TOML`] of the workspace at `root`.
    pub fn by_hand(root: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(root.join(NAMES_TOML)).context(NAMES_TOML)?;
        let lists: BTreeMap<String, BTreeMap<String, String>> =
            toml::from_str(&text).context(NAMES_TOML)?;
        let mut names = Self::default();
        for (list, lines) in lists {
            for (name, hash) in lines {
                names.written(&list, &name, &hash).context(NAMES_TOML)?;
            }
        }
        Ok(names)
    }

    /// The game's names `found` in a dump, each list's by our spelling. Those
    /// of a list that come out spelled alike are left out: no const can say
    /// which is meant, so one we need goes in [`NAMES_TOML`].
    fn spelled(found: BTreeMap<&'static str, Vec<String>>) -> Self {
        let mut names = Self::default();
        for List { name, start, .. } in &LISTS {
            let mut ours: BTreeMap<String, Option<Known>> = BTreeMap::new();
            for text in found.get(name).into_iter().flatten() {
                let known = Known {
                    hash: hash(text),
                    text: Some(text.clone()),
                };
                let text = match (text.strip_prefix(start), text.strip_prefix(DEMO)) {
                    (Some(rest), _) if !start.is_empty() => spelled(rest),
                    (_, Some(rest)) => spelled(&format!("Demo_{rest}")),
                    _ => spelled(text),
                };
                (ours.entry(text))
                    .and_modify(|k| *k = k.take().filter(|k| *k == known))
                    .or_insert(Some(known));
            }
            let kept = (ours.into_iter()).filter_map(|(name, known)| Some((name, known?)));
            names.0.insert(name, kept.collect());
        }
        names
    }

    /// The Rust for them: a module for each list, a const for each name.
    fn rust(&self) -> String {
        let mut rust = String::new();
        for List {
            name, kind, doc, ..
        } in &LISTS
        {
            rust += &format!("/// {doc}\npub mod {name} {{\nuse super::{kind};\n");
            for (name, Known { hash, text }) in self.0.get(name).into_iter().flatten() {
                if let Some(text) = text {
                    // Escaped, so nothing a dump has in a name can be code.
                    rust += &format!("#[doc = {:?}]\n", format!("`{text}`"));
                    if searched(text) && text != name {
                        rust += &format!("#[doc(alias = {text:?})]\n");
                    }
                }
                rust += &format!("pub const {name}: &{kind} = &{kind}(n!({hash:#018x}));\n");
            }
            rust += "}\n";
        }
        rust
    }
}

/// Whether rustdoc's search can find a const by `text` too. It refuses the
/// build for an alias with a quote or a line's end in it, or one that is the
/// const's own name.
fn searched(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
}

/// How a const spells the game's `name`: in capitals, with a `_` where its
/// case changes.
fn spelled(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).map(|i| chars[i]);
        let starts = c.is_ascii_uppercase()
            && before.is_some_and(|b| match b.is_ascii_uppercase() {
                // The last capital of a run starts the word after it.
                true => chars.get(i + 1).is_some_and(char::is_ascii_lowercase),
                false => true,
            });
        if (starts || !c.is_ascii_alphanumeric()) && !out.ends_with('_') {
            out.push('_');
        }
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_uppercase());
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// All that `zootr-game`'s build script does: writes `known.rs` for the crate
/// to include, and tells cargo what to run it again for.
pub fn build() -> Result<()> {
    script::run("known.rs", made)
}

/// The names of the workspace and of a project's own lock, and every other of
/// the dump's. Those our source uses and those written by hand win over one
/// spelled the same, so they're the same consts with a dump and without.
fn made(Given { root, dump, lock }: &Given) -> Result<Made> {
    let mut names = Names::default();
    let mut from = vec![root.join(NAMES_LOCK), root.join(NAMES_TOML)];
    from.extend([dump, lock].into_iter().flatten().cloned());
    if let Some(dump) = dump {
        names = Dump::open(dump)?.known()?;
    }
    names.extend(Lock::theirs(lock.as_deref())?.names);
    names.extend(Names::ours(root, dump.is_some())?);
    let rust = names.rust();
    Ok(Made { rust, from })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::given;
    use crate::{fixture, write_all};

    #[test]
    fn a_const_is_spelled_in_words() {
        for (name, ours) in [
            ("FakeHill_Child", "FAKE_HILL_CHILD"),
            ("Obj_FakeTBox", "OBJ_FAKE_T_BOX"),
            ("FakeRoom_B3FB4F", "FAKE_ROOM_B3_FB4_F"),
            ("Challenge.Get_Fake", "CHALLENGE_GET_FAKE"),
            ("Fake__Two-Ways", "FAKE_TWO_WAYS"),
            ("0010_Fake", "_0010_FAKE"),
        ] {
            assert_eq!(spelled(name), ours);
        }
    }

    const LOCKED: &str = "\
# Written by `zootr api lock`. Never edit by hand.
actor NPC_FAKE 00000000000000ab
item FAKE_BOMB 0000000000000001
";
    const HAND: &str = "[map]\nFAKE_HILL_ADULT = \"00000000000000cd\"\n";

    /// A workspace with `lock` and one name by hand, which a dump has by the
    /// same spelling.
    fn workspace(name: &str, lock: &str) -> scratch::Scratch {
        let ws = scratch::dir(name);
        write_all(&ws, &[(NAMES_LOCK, lock), (NAMES_TOML, HAND)]);
        ws
    }

    #[test]
    fn a_lock_reads_back_as_it_was() {
        let ws = workspace("known-lock", LOCKED);
        assert_eq!(
            Lock::from(Names::lock(&ws, false).unwrap()).to_string(),
            LOCKED
        );
    }

    /// `zootr api lock` settles a lock two branches changed, and has to build
    /// first.
    #[test]
    fn a_line_that_is_no_name_stops_only_a_build_with_no_dump() {
        for bad in [
            "<<<<<<< HEAD",
            "npc FAKE 0000000000000001",
            "item Fake_Bomb 0000000000000001",
            "item 1FAKE 0000000000000001",
            "item FAKE_BOMB bomb",
        ] {
            let ws = workspace("known-bad", &format!("{LOCKED}{bad}\n"));
            let err = format!("{:#}", Names::lock(&ws, false).unwrap_err());
            assert!(err.starts_with(&format!("{NAMES_LOCK}: line 4 ")), "{err}");
            let names = Names::lock(&ws, true).unwrap();
            assert_eq!(Lock::from(names).to_string(), LOCKED);
        }
    }

    #[test]
    fn a_name_that_holds_code_stays_in_its_comment() {
        let bad = "Fake\npub static X: u8 = 0;\"]";
        let names = Names::spelled(BTreeMap::from([("item", vec![bad.to_owned()])]));
        let rust = names.rust();
        assert!(!rust.lines().any(|l| l.starts_with("pub static")), "{rust}");
        let doc = r#"#[doc = "`Fake\npub static X: u8 = 0;\"]`"]"#;
        assert!(rust.contains(doc) && !rust.contains("alias"), "{rust}");
    }

    /// Rustdoc refuses an alias that is the const's own name.
    #[test]
    fn a_name_spelled_as_the_game_does_has_no_alias() {
        let found = ["FAKE", "FakeHill"].map(str::to_owned).to_vec();
        let rust = Names::spelled(BTreeMap::from([("map", found)])).rust();
        assert_eq!(rust.matches("alias").count(), 1, "{rust}");
        assert!(rust.contains("#[doc(alias = \"FakeHill\")]\npub const FAKE_HILL:"));
    }

    /// The names our source uses are the same consts on every machine: the
    /// lock's and those by hand win over a dump's.
    #[test]
    fn a_name_in_use_is_the_same_with_a_dump_and_without() {
        let ws = workspace("known-made", LOCKED);
        let dump = fixture::dump("known-made-dump");
        let [without, with] =
            [None, Some(&*dump)].map(|dump| made(&given(&ws, dump, None)).unwrap());
        let line = |list: &str, name: &str, hash: &str| {
            let kind = LISTS.iter().find(|l| l.name == list).unwrap().kind;
            format!("pub const {name}: &{kind} = &{kind}(n!(0x{hash}));\n")
        };
        for (list, name, hash) in [
            ("actor", "NPC_FAKE", "00000000000000ab"),
            ("item", "FAKE_BOMB", "0000000000000001"),
            ("map", "FAKE_HILL_ADULT", "00000000000000cd"),
        ] {
            for made in [&without, &with] {
                assert!(
                    made.rust.contains(&line(list, name, hash)),
                    "{list}::{name}"
                );
            }
        }
        assert_eq!(without.rust.matches("pub const ").count(), 3);
        assert_eq!(without.rust.matches("pub mod ").count(), LISTS.len());
        // Hovering one shows the game's own name.
        let theirs = format!("{:016x}", hash("Obj_FakeShield"));
        let shield = line("item", "OBJ_FAKE_SHIELD", &theirs);
        let doc = "#[doc = \"`Obj_FakeShield`\"]\n#[doc(alias = \"Obj_FakeShield\")]";
        assert!(with.rust.contains(&format!("{doc}\n{shield}")));
        assert!(!without.rust.contains("Obj_FakeShield"));

        let ours = [NAMES_LOCK, NAMES_TOML].map(|file| ws.join(file));
        assert_eq!(without.from, ours);
        assert_eq!(with.from, [&ours[..], &[dump.to_path_buf()]].concat());
    }

    /// With no dump a project has the names in its own lock too. Ours win over
    /// one spelled the same.
    #[test]
    fn a_projects_lock_adds_its_names() {
        let ws = workspace("known-theirs", LOCKED);
        let lock = "quest SageOfFake ab 7\nactor NPC_FAKE 00000000000000ff\nmap FAKE_DALE ef\n";
        write_all(&ws, &[("theirs/oot.lock", lock)]);
        let theirs = ws.join("theirs/oot.lock");
        let made = made(&given(&ws, None, Some(&theirs))).unwrap();
        let consts = made.rust.lines().filter(|l| l.starts_with("pub const"));
        let consts: Vec<_> = consts
            .map(|l| l.split([' ', ':']).nth(2).unwrap())
            .collect();
        let want = ["NPC_FAKE", "FAKE_BOMB", "FAKE_DALE", "FAKE_HILL_ADULT"];
        assert_eq!(consts, want);
        assert!(made.rust.contains("0x00000000000000ab") && !made.rust.contains("ff));"));
        assert_eq!(made.from.last(), Some(&theirs));
    }
}
