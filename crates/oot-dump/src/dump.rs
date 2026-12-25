//! The game's own data, read straight from the package a dump comes as.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use nup_format::{Dir, File, Node, Nup};
use ounce_formats::{Byml, BymlDoc, DICT_PACK, Dicts, murmur3, paths, stamped_among};

use crate::{Placements, Quest, Quests, SAVED, Step, hash, ident, in_word};

/// The game's title id. Its update's is this with `0x800` set.
pub const TITLE: u64 = 0x0400_4860_24DE_C000;
/// The 1.1.1 update's version, as its package has it: the only update zootr
/// reads. Its romfs names its resource size table `Product.111`.
pub const UPDATE: u32 = 131072;

/// The quest table: a row a quest, its id ending in the quest's file name.
const QUESTS: (&str, &str) = ("RSDB", "Challenge.Product.111.rstbl.byml.zs");
/// The save's entries, a quest's saved step among them.
pub(crate) const GAME_DATA: (&str, &str) = ("GameData", "GameDataList.Product.110.byml.zs");
/// The maps' folder, and what each map's file name ends in.
pub(crate) const MAPS: (&str, &str) = ("Banc", ".bcett.byml.zs");

/// The 1.1.1 romfs in a dump.
pub struct Dump {
    pub(crate) nup: Nup,
    romfs: Dir,
    dicts: Dicts,
}

impl Dump {
    /// The dump at `path`, which must hold the 1.1.1 update.
    pub fn open(path: &Path) -> Result<Self> {
        let at = path.display();
        let nup = Nup::open(path).with_context(|| format!("opening {at}"))?;
        let romfs = (nup.find_package(TITLE | 0x800, UPDATE))
            .and_then(|p| p.romfs)
            .with_context(|| format!("{at} has no 1.1.1 update of the game"))?;
        let Some(Node::File(dicts)) = nup.find(romfs, DICT_PACK) else {
            anyhow::bail!("{at} has no {DICT_PACK}");
        };
        let dicts = Dicts::parse(&nup.read(dicts)?)?;
        Ok(Self { nup, romfs, dicts })
    }

    /// Every quest, each step named.
    pub fn quests(&self) -> Result<Quests> {
        let data = self.table(GAME_DATA)?;
        let enums = field(field(&data, "Data")?, "Enum")?.as_array()?;
        let mut quests = Quests::new();
        for row in self.table(QUESTS)?.as_array()? {
            let id = field(row, "__RowId")?.as_string()?;
            // `Work/Challenge/<quest>.<type>.gyml`, empty for the first row.
            let quest = paths::stem(id);
            if quest.is_empty() {
                continue;
            }
            let entry = murmur3(format!("{SAVED}{quest}"));
            let entry = (enums.iter())
                .find(|e| {
                    field(e, "Hash").is_ok_and(|h| h.as_int::<u32>().is_ok_and(|h| h == entry))
                })
                .with_context(|| format!("{quest} has no saved step"))?;
            let found = Quest {
                name: hash(quest),
                steps: steps(entry).with_context(|| format!("{quest}'s steps"))?,
            };
            let ours = ident(quest);
            word(&ours)?;
            ensure!(
                quests.insert(ours.clone(), found).is_none(),
                "the game has two quests we would call {ours}"
            );
        }
        Ok(quests)
    }

    /// Every placement in every map.
    pub fn placements(&self) -> Result<Placements> {
        let mut placed = Placements::new();
        for (name, file) in self.nup.files(self.folder(MAPS.0)?)? {
            if !name.ends_with(MAPS.1) {
                continue;
            }
            let doc = self.doc(file).with_context(|| format!("reading {name}"))?;
            let Some(actors) = doc.as_map()?.get("Actors") else {
                continue;
            };
            for actor in actors.as_array()? {
                // One with no hash of its own can't be named by one.
                if let Ok(at) = field(actor, "Hash") {
                    placed.insert(at.as_int()?);
                }
            }
        }
        Ok(placed)
    }

    pub(crate) fn folder(&self, name: &str) -> Result<Dir> {
        match self.nup.find(self.romfs, name) {
            Some(Node::Dir(dir)) => Ok(dir),
            _ => anyhow::bail!("the dump has no {name} folder"),
        }
    }

    /// The file `name` in `folder`, whichever version its name is stamped
    /// with.
    pub(crate) fn table(&self, (folder, name): (&str, &str)) -> Result<Byml> {
        let files = self.nup.files(self.folder(folder)?)?;
        let named = |(_, f): &(String, File)| self.nup.name(Node::File(*f));
        let found = stamped_among(files.iter().map(named), name);
        let file = files.iter().find(|f| Some(named(f)) == found);
        let (_, file) = file.with_context(|| format!("the dump has no {folder}/{name}"))?;
        self.doc(*file)
            .with_context(|| format!("reading {folder}/{name}"))
    }

    fn doc(&self, file: File) -> Result<Byml> {
        Ok(BymlDoc::parse(&self.data(file)?)?.root)
    }

    /// What `file` holds, decompressed.
    pub(crate) fn data(&self, file: File) -> Result<Vec<u8>> {
        let name = self.nup.name(Node::File(file));
        self.dicts.decompress(name, &self.nup.read(file)?)
    }
}

pub(crate) fn field<'a>(map: &'a Byml, key: &str) -> Result<&'a Byml> {
    map.as_map()?.get(key).with_context(|| format!("no {key}"))
}

/// An Enum entry's values with their names, in order.
fn steps(entry: &Byml) -> Result<Vec<Step>> {
    let saved = field(entry, "Values")?.as_array()?;
    let names = field(entry, "RawValues")?.as_array()?;
    ensure!(saved.len() == names.len(), "as many values as names");
    let step = |(saved, name): (&Byml, &Byml)| {
        let name = name.as_string()?;
        word(name)?;
        Ok(Step {
            saved: saved.as_int()?,
            name: Some(name.to_string()),
        })
    };
    saved.iter().zip(names).map(step).collect()
}

/// That `name`, which a dump gives, is a plain word. A build writes it into its
/// Rust, where anything else would be code.
fn word(name: &str) -> Result<()> {
    ensure!(
        name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(in_word),
        "{name:?} can't be a name in our code"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{QUESTS, dump, package};
    use crate::hash;

    #[test]
    fn quests_come_in_our_spelling_with_their_steps_in_order() {
        let quests = Dump::open(&dump("dump-quests")).unwrap().quests().unwrap();
        assert_eq!(
            quests.keys().collect::<Vec<_>>(),
            ["GetFakeStone", "SageOfFake"]
        );
        let stone = &quests["GetFakeStone"];
        assert_eq!(stone.name, hash("Get_FakeStone"));
        let names: Vec<_> = stone
            .steps
            .iter()
            .map(|s| s.name.as_deref().unwrap())
            .collect();
        assert_eq!(names, QUESTS[0].1);
        assert_eq!(stone.steps[2].saved, ounce_formats::murmur3(b"Step01"));
    }

    #[test]
    fn a_placement_in_two_maps_is_one() {
        let placed = Dump::open(&dump("dump-placed"))
            .unwrap()
            .placements()
            .unwrap();
        assert_eq!(placed, [335, 336, 12345678901234567890].into());
    }

    #[test]
    fn two_quests_our_spelling_makes_one_are_refused() {
        let steps: &[&str] = &["Ready"];
        let two = package(
            "dump-two",
            TITLE | 0x800,
            UPDATE,
            &[("A_Fake", steps), ("AFake", steps)],
        );
        let err = Dump::open(&two).unwrap().quests().unwrap_err();
        assert_eq!(
            err.to_string(),
            "the game has two quests we would call AFake"
        );
    }

    #[test]
    fn a_quest_or_step_that_is_no_plain_word_is_refused() {
        let quest: (&str, &[&str]) = ("Fake {} fn made() {}", &["Ready"]);
        let step: (&str, &[&str]) = ("Get_FakeStone", &["Ready: u8 = 0;\nconst X"]);
        for bad in [quest, step] {
            let dump = package("dump-word", TITLE | 0x800, UPDATE, &[bad]);
            let err = Dump::open(&dump).unwrap().quests().unwrap_err();
            assert!(format!("{err:#}").ends_with("can't be a name in our code"));
        }
    }

    #[test]
    fn a_dump_without_the_update_is_refused() {
        let base = package("dump-base", TITLE, 65536, &QUESTS);
        let err = Dump::open(&base).map(drop).unwrap_err();
        assert!(
            format!("{err:#}").ends_with("has no 1.1.1 update of the game"),
            "{err:#}"
        );
    }

    #[test]
    fn a_file_that_is_no_dump_is_refused_by_its_path() {
        let path = scratch::dir("dump-not");
        std::fs::write(&path, b"not a package").unwrap();
        let err = Dump::open(&path).map(drop).unwrap_err();
        assert!(err.to_string().starts_with("opening "), "{err:#}");
    }
}
