//! Actor packs: `Pack/Actor/<name>.pack.zs`, a SARC of the actor's BGYML
//! params. A param file can name a `$parent` it inherits from, usually also
//! inside the pack.

use anyhow::{Context, Result, ensure};
use ounce_formats::{BymlDoc, Fields};
use roead::byml::{Byml, Map};
use roead::sarc::{Sarc, SarcWriter};

use crate::Romfs;

/// The key a param file names the file it inherits from by.
pub const PARENT: &str = "$parent";
/// An actor file's map of its components, each naming a file of its own.
pub const COMPONENTS: &str = "Components";

pub struct ActorPack {
    pub name: String,
    sarc: Sarc<'static>,
}

/// `Work/Actor/X.engine__actor__ActorParam.gyml` and
/// `?Actor/X.engine__actor__ActorParam.bgyml` both live at
/// `Actor/X.engine__actor__ActorParam.bgyml` in the pack.
pub fn pack_path(reference: &str) -> String {
    let path = reference
        .trim_start_matches('?')
        .trim_start_matches("Work/");
    match path.strip_suffix(".gyml") {
        Some(stem) => format!("{stem}.bgyml"),
        None => path.to_owned(),
    }
}

/// A pack file's path as another file names it, [`pack_path`] undone:
/// `Work/…`, text YAML.
pub fn work(path: &str) -> String {
    let stem = path.strip_suffix(".bgyml").unwrap_or(path);
    format!("Work/{stem}.gyml")
}

/// What an actor's own param file is called, before and after its name.
const PARAM: (&str, &str) = ("Actor/", ".engine__actor__ActorParam");

/// The file in actor `name`'s pack that names all its others.
pub fn actor_path(name: &str) -> String {
    format!("{}{name}{}.bgyml", PARAM.0, PARAM.1)
}

/// How a file names actor `name`: by that actor's [`actor_path`].
pub fn actor_ref(name: &str) -> String {
    work(&actor_path(name))
}

/// The actor `reference` names, [`actor_ref`] undone.
pub fn actor_of(reference: &str) -> Option<&str> {
    (reference.strip_prefix("Work/")?.strip_prefix(PARAM.0)?)
        .strip_suffix(".gyml")?
        .strip_suffix(PARAM.1)
}

/// `child` over `parent`, recursing into maps both have.
fn merge(parent: Map, child: &Map) -> Map {
    let mut out = parent;
    for (k, v) in child {
        let merged = match (out.remove(k), v) {
            (Some(Byml::Map(p)), Byml::Map(c)) => Byml::Map(merge(p, c)),
            _ => v.clone(),
        };
        out.insert(k.clone(), merged);
    }
    out.remove(PARENT);
    out
}

/// Where the actor packs are, and what follows an actor's name there.
pub const PACKS: (&str, &str) = ("Pack/Actor", ".pack.zs");

/// The romfs path of actor `name`'s pack.
pub fn pack_file(name: &str) -> String {
    format!("{}/{name}{}", PACKS.0, PACKS.1)
}

/// The actor whose pack `rel` is, [`pack_file`] undone.
pub fn pack_of(rel: &str) -> Option<&str> {
    (rel.strip_prefix(PACKS.0)?.strip_prefix('/')?).strip_suffix(PACKS.1)
}

/// What the game sets aside for an actor file with no components, over its
/// bytes.
const ACTOR_MEMORY: usize = 5144;
/// What each component costs it more. It reads them into a map of its own,
/// and one with no room left crashes the Mac build, and no other.
const COMPONENT_MEMORY: usize = 48;

/// The RESTBL size of an actor's own file, which holds for every one the
/// game ships. `None` if `data` isn't one.
pub fn actor_memory(data: &[u8]) -> Option<u32> {
    let doc = BymlDoc::parse(data).ok()?;
    let parts = doc.root.as_map().ok()?.get(COMPONENTS);
    let parts = parts.map_or(Some(0), |p| Some(p.as_map().ok()?.len()))?;
    let size = data.len().next_multiple_of(32) + ACTOR_MEMORY + parts * COMPONENT_MEMORY;
    u32::try_from(size).ok()
}

/// Each actor file in the pack `data`, with its [`actor_memory`].
pub(crate) fn actors_memory(data: &[u8]) -> Vec<(String, u32)> {
    let Ok(pack) = Sarc::new(data) else {
        return Vec::new();
    };
    let actors = pack.files().filter_map(|f| {
        let name = f.name.filter(|name| name.starts_with("Actor/"))?;
        Some((name.to_owned(), actor_memory(f.data)?))
    });
    actors.collect()
}

impl ActorPack {
    pub fn load(romfs: &Romfs, name: &str) -> Result<Self> {
        Self::from_bytes(name, romfs.read(&pack_file(name))?)
    }

    /// A pack built in memory as actor `name`, from its SARC's bytes.
    pub fn from_bytes(name: &str, data: Vec<u8>) -> Result<Self> {
        let sarc = Sarc::new(data).with_context(|| format!("reading {name}'s pack"))?;
        Ok(Self {
            name: name.to_owned(),
            sarc,
        })
    }

    /// Every file in the pack, by path.
    pub fn files(&self) -> Vec<String> {
        self.sarc
            .files()
            .filter_map(|f| f.name().map(str::to_owned))
            .collect()
    }

    /// A writer holding every file in the pack, to build a changed copy.
    pub fn writer(&self) -> SarcWriter {
        SarcWriter::from_sarc(&self.sarc)
    }

    /// A file's bytes as stored, for files that aren't BYML.
    pub fn raw(&self, path: &str) -> Option<&[u8]> {
        self.sarc.get_data(path)
    }

    /// The pack path `reference` points at, and that file's bytes as stored.
    pub fn find(&self, reference: &str) -> Option<(String, &[u8])> {
        let path = pack_path(reference);
        let data = self.sarc.get_data(&path)?;
        Some((path, data))
    }

    /// The param file `reference` points at, then its `$parent`, and theirs:
    /// each one's path in the pack and its bytes as stored. A parent outside
    /// the pack ends the chain, and one that leads back into it is an error.
    /// Empty if the file itself isn't in the pack.
    pub fn chain(&self, reference: &str) -> Result<Vec<(String, &[u8])>> {
        let mut out: Vec<(String, &[u8])> = Vec::new();
        let mut next = self.find(reference);
        while let Some((path, data)) = next {
            ensure!(
                out.iter().all(|(seen, _)| *seen != path),
                "{}: {path} is its own parent",
                self.name
            );
            let doc = self.read(&path, data)?;
            next = doc.as_map()?.text(PARENT).and_then(|p| self.find(p));
            out.push((path, data));
        }
        Ok(out)
    }

    /// The param file `reference` points at, with its [`Self::chain`] merged
    /// in. `None` if the file itself isn't in the pack.
    pub fn resolve(&self, reference: &str) -> Result<Option<Map>> {
        let mut merged = None;
        for (path, data) in self.chain(reference)?.iter().rev() {
            let own = self.read(path, data)?;
            merged = Some(merge(merged.unwrap_or_default(), own.as_map()?));
        }
        Ok(merged)
    }

    fn read(&self, path: &str, data: &[u8]) -> Result<Byml> {
        Byml::from_binary(data).with_context(|| format!("{}: {path}", self.name))
    }

    /// The [`actor_path`] file, resolved.
    pub fn actor_param(&self) -> Result<Option<Map>> {
        self.resolve(&actor_path(&self.name))
    }

    /// [`Self::actor_param`] of a pack that has to have one.
    pub fn param(&self) -> Result<Map> {
        (self.actor_param()?).with_context(|| format!("{} has no actor param", self.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_and_ref_paths_map_into_the_pack() {
        let want = "Actor/X.engine__actor__ActorParam.bgyml";
        assert_eq!(
            pack_path("Work/Actor/X.engine__actor__ActorParam.gyml"),
            want
        );
        assert_eq!(pack_path("?Actor/X.engine__actor__ActorParam.bgyml"), want);
        assert_eq!(actor_path("X"), want);
    }

    #[test]
    fn an_actor_is_read_back_from_what_names_it() {
        let named = actor_ref("FakePot");
        assert_eq!(named, "Work/Actor/FakePot.engine__actor__ActorParam.gyml");
        assert_eq!(actor_of(&named), Some("FakePot"));
        // The file in the pack, and another kind of file.
        for other in [
            actor_path("FakePot"),
            work("Component/FakePot.fake.bgyml"),
            named.replace("Actor/", "Other/"),
        ] {
            assert_eq!(actor_of(&other), None, "{other}");
        }
    }

    #[test]
    fn a_pack_is_read_back_from_its_file() {
        let rel = pack_file("FakePot");
        assert_eq!(rel, "Pack/Actor/FakePot.pack.zs");
        assert_eq!(pack_of(&rel), Some("FakePot"));
        for other in ["Pack/Actor/FakePot.pack", "Pack/Other/FakePot.pack.zs"] {
            assert_eq!(pack_of(other), None, "{other}");
        }
    }

    #[test]
    fn child_wins_and_maps_merge() {
        let map = |pairs: &[(&str, Byml)]| -> Map {
            pairs
                .iter()
                .map(|(k, v)| ((*k).into(), v.clone()))
                .collect()
        };
        let parent = map(&[
            ("A", Byml::I32(1)),
            (
                "C",
                Byml::Map(map(&[("x", Byml::I32(1)), ("y", Byml::I32(1))])),
            ),
        ]);
        let child = map(&[
            (PARENT, Byml::String("p".into())),
            ("A", Byml::I32(2)),
            ("C", Byml::Map(map(&[("y", Byml::I32(2))]))),
        ]);
        let out = merge(parent, &child);
        assert_eq!(out.get("A"), Some(&Byml::I32(2)));
        assert_eq!(out["C"].as_map().unwrap().get("x"), Some(&Byml::I32(1)));
        assert_eq!(out["C"].as_map().unwrap().get("y"), Some(&Byml::I32(2)));
        assert!(!out.contains_key(PARENT));
    }

    /// A pack of `files`, each a value and the parent it names.
    fn pack(files: &[(&str, i32, Option<&str>)]) -> ActorPack {
        let mut sarc = SarcWriter::new(roead::Endian::Little);
        for (name, value, parent) in files {
            let mut map = Map::default();
            map.insert((*name).into(), Byml::I32(*value));
            map.insert("Own".into(), Byml::I32(*value));
            if let Some(parent) = parent {
                map.insert(PARENT.into(), Byml::String((*parent).into()));
            }
            sarc.add_file(*name, Byml::Map(map).to_binary(roead::Endian::Little));
        }
        ActorPack::from_bytes("Fake", sarc.to_binary()).unwrap()
    }

    #[test]
    fn a_file_takes_what_every_parent_in_the_pack_has() {
        let pack = pack(&[
            ("a.bgyml", 1, Some("Work/b.gyml")),
            ("b.bgyml", 2, Some("c.bgyml")),
            ("c.bgyml", 3, Some("elsewhere.bgyml")),
        ]);
        let got = pack.resolve("a.bgyml").unwrap().unwrap();
        for (key, want) in [("Own", 1), ("a.bgyml", 1), ("b.bgyml", 2), ("c.bgyml", 3)] {
            assert_eq!(got.get(key), Some(&Byml::I32(want)), "{key}");
        }
        assert_eq!(got.len(), 4);
        assert!(pack.resolve("elsewhere.bgyml").unwrap().is_none());
    }

    #[test]
    fn parents_in_a_circle_are_refused() {
        let pack = pack(&[
            ("a.bgyml", 1, Some("b.bgyml")),
            ("b.bgyml", 2, Some("a.bgyml")),
        ]);
        assert!(pack.resolve("a.bgyml").is_err());
    }

    /// Two parts more, as Talon's gray adds, cost 96 bytes over the file's
    /// own: without them the child's Market crashed.
    #[test]
    fn an_actor_file_costs_its_bytes_and_each_component() {
        let file = |parts: usize| {
            let parts = (0..parts).map(|i| (format!("Fake{i}").into(), Byml::Null));
            let root = [(COMPONENTS.into(), Byml::Map(parts.collect()))];
            Byml::Map(root.into_iter().collect()).to_binary(roead::Endian::Little)
        };
        let over = |parts| {
            let data = file(parts);
            actor_memory(&data).unwrap() as usize - data.len().next_multiple_of(32)
        };
        assert_eq!(over(3), 5288);
        assert_eq!(over(5), over(3) + 96);
        assert_eq!(actor_memory(b"Fake"), None);
    }
}
