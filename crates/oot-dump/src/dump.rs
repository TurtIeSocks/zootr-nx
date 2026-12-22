//! The game's own data, read straight from the package a dump comes as.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use nup_format::{Dir, File, Node, Nup};
use ounce_formats::{Byml, BymlDoc, DICTS, Dicts, murmur3, stamped_among};

use crate::{Placements, Quest, Quests, SAVED, Step, hash, ident};

/// The game's title id. Its update's is this with `0x800` set.
pub const TITLE: u64 = 0x0400_4860_24DE_C000;
/// The 1.1.1 update's version, as its package has it.
pub const UPDATE: u32 = 131072;

/// The quest table: a row a quest, its id ending in the quest's file name.
const QUESTS: (&str, &str) = ("RSDB", "Challenge.Product.111.rstbl.byml.zs");
/// The save's entries, a quest's saved step among them.
const GAME_DATA: (&str, &str) = ("GameData", "GameDataList.Product.110.byml.zs");
/// The maps' folder, and what each map's file name ends in.
const MAPS: (&str, &str) = ("Banc", ".bcett.byml.zs");

/// The 1.1.1 romfs in a dump.
pub struct Dump {
    nup: Nup,
    romfs: Dir,
    dicts: Dicts,
}

impl Dump {
    /// The dump at `path`, which must hold the 1.1.1 update.
    pub fn open(path: &Path) -> Result<Self> {
        let at = path.display();
        let nup = Nup::open(path).with_context(|| format!("opening {at}"))?;
        let romfs = (nup.packages().iter())
            .find(|p| p.title_id == TITLE | 0x800 && p.version == UPDATE)
            .and_then(|p| p.romfs)
            .with_context(|| format!("{at} has no 1.1.1 update of the game"))?;
        let Some(Node::File(dicts)) = nup.find(romfs, DICTS) else {
            anyhow::bail!("{at} has no {DICTS}");
        };
        let dicts = Dicts::parse(&nup.read(dicts)?)?;
        Ok(Self { nup, romfs, dicts })
    }

    /// Every quest, each step named.
    pub fn quests(&self) -> Result<Quests> {
        let data = self.table(GAME_DATA)?;
        let enums = data.as_map()?.get("Data").context("no Data")?;
        let enums = enums.as_map()?.get("Enum").context("no Enum")?.as_array()?;
        let mut quests = Quests::new();
        for row in self.table(QUESTS)?.as_array()? {
            let id = field(row, "__RowId")?.as_string()?;
            // `Work/Challenge/<quest>.<type>.gyml`, empty for the first row.
            let file = id.rsplit('/').next().unwrap_or_default();
            let quest = file.split('.').next().unwrap_or_default();
            if quest.is_empty() {
                continue;
            }
            let entry = murmur3(format!("{SAVED}{quest}").as_bytes());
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
            ensure!(
                quests.insert(ours.clone(), found).is_none(),
                "the game has two quests we would call {ours}"
            );
        }
        Ok(quests)
    }

    /// Every placement in every map.
    pub fn placements(&self) -> Result<Placements> {
        let mut maps = Vec::new();
        self.files(self.folder(MAPS.0)?, &mut maps);
        let mut placed = Placements::new();
        for file in maps {
            let name = self.nup.name(Node::File(file));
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
                    placed.insert(at.as_int()?, hash(field(actor, "Gyaml")?.as_string()?));
                }
            }
        }
        Ok(placed)
    }

    fn folder(&self, name: &str) -> Result<Dir> {
        match self.nup.find(self.romfs, name) {
            Some(Node::Dir(dir)) => Ok(dir),
            _ => anyhow::bail!("the dump has no {name} folder"),
        }
    }

    /// Every file under `dir`.
    fn files(&self, dir: Dir, out: &mut Vec<File>) {
        for node in self.nup.children(dir) {
            match node {
                Node::Dir(dir) => self.files(dir, out),
                Node::File(file) => out.push(file),
            }
        }
    }

    /// The file `name` in `folder`, whichever version its name is stamped
    /// with.
    fn table(&self, (folder, name): (&str, &str)) -> Result<Byml> {
        let mut files = Vec::new();
        self.files(self.folder(folder)?, &mut files);
        let named = |f: &File| self.nup.name(Node::File(*f));
        let found = stamped_among(files.iter().map(named), name);
        let file = files.iter().find(|f| Some(named(f)) == found);
        let file = file.with_context(|| format!("the dump has no {folder}/{name}"))?;
        self.doc(*file)
            .with_context(|| format!("reading {folder}/{name}"))
    }

    fn doc(&self, file: File) -> Result<Byml> {
        let name = self.nup.name(Node::File(file));
        let data = self.dicts.decompress(name, &self.nup.read(file)?)?;
        Ok(BymlDoc::parse(&data)?.root)
    }
}

fn field<'a>(map: &'a Byml, key: &str) -> Result<&'a Byml> {
    map.as_map()?.get(key).with_context(|| format!("no {key}"))
}

/// An Enum entry's values with their names, in order.
fn steps(entry: &Byml) -> Result<Vec<Step>> {
    let saved = field(entry, "Values")?.as_array()?;
    let names = field(entry, "RawValues")?.as_array()?;
    ensure!(saved.len() == names.len(), "as many values as names");
    let step = |(saved, name): (&Byml, &Byml)| {
        Ok(Step {
            saved: saved.as_int()?,
            name: Some(name.as_string()?.to_string()),
        })
    };
    saved.iter().zip(names).map(step).collect()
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
    fn a_placement_has_its_actor_in_whichever_maps_it_stands() {
        let placed = Dump::open(&dump("dump-placed"))
            .unwrap()
            .placements()
            .unwrap();
        let want = [
            (335, hash("Enemy_FakeThief")),
            (336, hash("Npc_Fake")),
            (12345678901234567890, hash("Obj_FakePot")),
        ];
        assert_eq!(placed, want.into());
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
