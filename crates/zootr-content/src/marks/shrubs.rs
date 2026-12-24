//! Shrubs, which the foliage system draws from leaf types, not models. A
//! marked shrub is a copy of its actor whose FoliageParam names a copy of
//! its leaf type with the leaves' color set gold. The game reads leaf
//! types from the foliage pack, not an actor's own, so the copy's leaf
//! type and the files named for it go there, and its geometry beside the
//! host's.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap, murmur3, paths};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};
use roead::sarc::{Sarc, SarcWriter};

use super::marked;
use super::paint::GOLD;
use crate::actors::{
    CopyFile, Tables, actor_path, doc, path_of, raw, renamed, with_ref, write_clone,
};
use crate::known::{FOLIAGE_PACK, Name, field};
use crate::rsdb::Tags;

/// How strongly the gold colors a marked shrub's leaves, 0 to 1.
const STRENGTH: f32 = 0.9;

/// Writes `host`'s marked copy and its gold leaf type, with its host's
/// rows and tags.
pub(super) fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    tags: &mut Tags,
    host: &Name,
) -> Result<()> {
    let name = marked(host)?;
    let template = ActorPack::load(romfs, host)?;
    let (foliage_like, foliage_doc) = foliage(&template)?;
    let leaf = leaf_of(&foliage_doc)?;
    // The gold leaf type takes the copy's own name: a leaf type's can mark to
    // one a disk that ignores case reads as the game's own.
    write_leaf(romfs, builder, &leaf, &name)?;

    let foliage_at = renamed(&foliage_like, &name);
    let foliage = pointed(foliage_doc.root.as_map()?, &leaf, &name)?;
    let actor_like = actor_path(&template.name);
    let actor_doc = BymlDoc::parse(&raw(&template, &actor_like)?)?;
    let actor = with_ref(
        actor_doc.root.as_map()?,
        field::FOLIAGE_REF.get(),
        &foliage_at,
    )?;
    write_clone(
        builder,
        &template,
        &name,
        [
            CopyFile {
                path: actor_path(&name),
                doc: doc(actor, &actor_doc),
                like: actor_like,
            },
            CopyFile {
                path: foliage_at,
                doc: doc(foliage, &foliage_doc),
                like: foliage_like,
            },
        ],
    )?;
    tables.copy(&name, host)?;
    tags.copy(&name, host)
}

/// `actor`'s FoliageParam: its path in the pack, and the document.
fn foliage(actor: &ActorPack) -> Result<(String, BymlDoc)> {
    let path = path_of(actor, field::FOLIAGE_REF.get())?;
    let doc = BymlDoc::parse(&raw(actor, &path)?)?;
    Ok((path, doc))
}

/// The one leaf type a FoliageParam names.
fn leaf_of(foliage: &BymlDoc) -> Result<String> {
    match foliage.root.as_map()?.get(field::SHOOT_LEAF_LIST.get()) {
        Some(Byml::String(s)) => leaf_name(s)
            .map(str::to_owned)
            .context("a leaf type's name"),
        _ => anyhow::bail!("a FoliageParam that names no single leaf type"),
    }
}

/// The leaf type a `Work/Foliage/ResShootLeaf/NAME.….gyml` reference names.
fn leaf_name(reference: &str) -> Option<&str> {
    Some(paths::stem(reference)).filter(|n| !n.is_empty())
}

/// Leaf type `leaf`'s geometry.
fn geometry(leaf: &str) -> String {
    format!("Foliage/NodeTreeShootLeaf/{leaf}.foliage.flnt.zs")
}

/// FoliageParam `foliage` naming leaf type `to` where it named `from`.
fn pointed(foliage: &BymlMap, from: &str, to: &str) -> Result<BymlMap> {
    let list = field::SHOOT_LEAF_LIST.get();
    let mut foliage = foliage.clone();
    let reference = match foliage.get(list) {
        Some(Byml::String(s)) if s.contains(from) => s.replace(from, to),
        Some(Byml::String(s)) => anyhow::bail!("a FoliageParam of {s}, not {from}"),
        _ => anyhow::bail!("a FoliageParam that names no single leaf type"),
    };
    foliage.insert(list.into(), Byml::String(reference.into()));
    Ok(foliage)
}

/// Writes `marked`, leaf type `leaf`'s gold copy: a copy of each file the
/// foliage pack names for `leaf`, its leaf type gold and its FoliageParam
/// naming it, and a copy of its geometry. It builds on the pack as the
/// mod has it so far, so each shrub's leaf type keeps the others'.
fn write_leaf(romfs: &Romfs, builder: &mut ModBuilder, leaf: &str, marked: &str) -> Result<()> {
    let data = builder.read(FOLIAGE_PACK)?;
    let pack = Sarc::new(&data)?;
    let mut writer = SarcWriter::from_sarc(&pack);
    let named = format!("/{leaf}.");
    let mut copied = 0;
    for file in pack.files() {
        let Some(path) = file.name.filter(|p| p.contains(&named)) else {
            continue;
        };
        let at = path.replacen(&named, &format!("/{marked}."), 1);
        let copy = if path.starts_with("Foliage/ResShootLeaf/") {
            let host = BymlDoc::parse(file.data)?;
            doc(gold(host.root.as_map()?, marked)?, &host).to_binary()
        } else if path.starts_with("Component/FoliageParam/") {
            let host = BymlDoc::parse(file.data)?;
            doc(pointed(host.root.as_map()?, leaf, marked)?, &host).to_binary()
        } else {
            file.data.to_vec()
        };
        // A file the game doesn't size (an empty node tree) needs no entry.
        if builder.has_entry(path) {
            builder.add_entry(&at, path, file.data.len(), copy.len())?;
        }
        writer.add_file(&at, copy);
        copied += 1;
    }
    anyhow::ensure!(copied > 0, "no foliage file names {leaf}");
    builder.write(FOLIAGE_PACK, &writer.to_binary())?;
    let like = geometry(leaf);
    builder.add(&geometry(marked), &romfs.read(&like)?, &like)
}

/// Leaf type `leaf` as the marked one `name`: its leaves colored gold, and
/// its hash its own name's.
fn gold(leaf: &BymlMap, name: &str) -> Result<BymlMap> {
    let mut leaf = leaf.clone();
    let key = field::LEAF_MOD_COLOR.get();
    let mut modded = leaf.get(key).context("no leaf color")?.as_map()?.clone();
    let [r, g, b] = GOLD.map(|c| Byml::Float(c as f32 / 255.0));
    let color = BymlMap::from_iter([
        ("R".into(), r),
        ("G".into(), g),
        ("B".into(), b),
        ("A".into(), Byml::Float(STRENGTH)),
    ]);
    modded.insert(field::COLOR.get().into(), Byml::Map(color));
    leaf.insert(key.into(), Byml::Map(modded));
    leaf.insert(field::LEAF_MOD_COLOR_ENABLE.get().into(), Byml::Bool(true));
    let hash = murmur3(name);
    let hash = match leaf.get(field::HASH.get()) {
        Some(Byml::I32(_)) => Byml::I32(hash as i32),
        _ => Byml::U32(hash),
    };
    leaf.insert(field::HASH.get().into(), hash);
    Ok(leaf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leaf_reference_names_its_type() {
        assert_eq!(
            leaf_name(
                "Work/Foliage/ResShootLeaf/Land_FakePlant_A_01.game__foliage__ResShootLeaf.gyml"
            ),
            Some("Land_FakePlant_A_01")
        );
        assert_eq!(leaf_name(""), None);
    }

    #[test]
    fn a_pointed_foliage_names_the_marked_leaf() {
        let reference =
            "Work/Foliage/ResShootLeaf/Land_FakePlant_A_01.game__foliage__ResShootLeaf.gyml";
        let foliage = BymlMap::from_iter([(
            field::SHOOT_LEAF_LIST.get().into(),
            Byml::String(reference.into()),
        )]);
        let pointed = pointed(&foliage, "Land_FakePlant_A_01", "Land_FakePlant_Z_01").unwrap();
        let Byml::String(s) = &pointed[field::SHOOT_LEAF_LIST.get()] else {
            panic!("not a string");
        };
        assert_eq!(leaf_name(s), Some("Land_FakePlant_Z_01"));
    }

    #[test]
    fn a_marked_leaf_is_gold_and_hashes_its_own_name() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let template = ActorPack::load(&romfs, crate::marks::SHRUBS[0]).unwrap();
        let leaf = leaf_of(&foliage(&template).unwrap().1).unwrap();
        let named = format!("Foliage/ResShootLeaf/{leaf}.");
        let pack = Sarc::new(romfs.read(FOLIAGE_PACK).unwrap()).unwrap();
        let data = (pack.files())
            .find(|f| f.name.is_some_and(|n| n.starts_with(&named)))
            .expect("the shrub's leaf type")
            .data;
        let host = BymlDoc::parse(data).unwrap();
        let host = host.root.as_map().unwrap();
        assert!(host.get(field::LEAF_MOD_COLOR.get()).is_some());
        let leaf = gold(host, "Land_FakePlant_Z_01").unwrap();
        let color = leaf[field::LEAF_MOD_COLOR.get()].as_map().unwrap()[field::COLOR.get()]
            .as_map()
            .unwrap()
            .clone();
        assert_eq!(color["R"], Byml::Float(1.0));
        assert_eq!(leaf[field::LEAF_MOD_COLOR_ENABLE.get()], Byml::Bool(true));
        let hash = murmur3(b"Land_FakePlant_Z_01");
        assert!(
            matches!(
                leaf[field::HASH.get()],
                Byml::U32(h) if h == hash
            ) || matches!(leaf[field::HASH.get()], Byml::I32(h) if h as u32 == hash)
        );
    }

    /// Every path in the foliage pack `data`.
    fn in_pack(data: &[u8]) -> Vec<String> {
        let pack = Sarc::new(data).unwrap();
        pack.files()
            .filter_map(|f| f.name.map(str::to_owned))
            .collect()
    }

    /// Every path the marked shrubs add, in the mod and in the foliage pack,
    /// lowercase as a disk that ignores case compares them.
    fn added(romfs: &Romfs, test: &str) -> Vec<String> {
        let dir = scratch::dir(&format!("zootr-shrubs-{test}"));
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        let mut tables = Tables::load(romfs).unwrap();
        let mut tags = Tags::load(romfs).unwrap();
        for host in crate::marks::SHRUBS {
            write(romfs, &mut builder, &mut tables, &mut tags, host).unwrap();
        }
        let game = in_pack(&romfs.read(FOLIAGE_PACK).unwrap());
        let mut paths = in_pack(&builder.read(FOLIAGE_PACK).unwrap());
        paths.retain(|p| !game.contains(p));
        paths.extend(
            builder
                .written()
                .iter()
                .filter(|p| *p != FOLIAGE_PACK)
                .cloned(),
        );
        paths.iter().map(|p| p.to_lowercase()).collect()
    }

    #[test]
    fn no_two_shrubs_write_one_path_on_a_disk_that_ignores_case() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut paths = added(&romfs, "apart");
        paths.sort();
        let twice: Vec<_> = paths.windows(2).filter(|w| w[0] == w[1]).collect();
        assert!(twice.is_empty(), "{twice:?}");
    }

    #[test]
    fn no_marked_shrub_s_name_is_the_game_s_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game: std::collections::BTreeSet<String> = in_pack(&romfs.read(FOLIAGE_PACK).unwrap())
            .iter()
            .filter_map(|p| leaf_name(p))
            .map(str::to_owned)
            .chain(crate::flags::pack_actors(&romfs).unwrap())
            .map(|n| n.to_lowercase())
            .collect();
        for path in added(&romfs, "own") {
            assert!(!game.contains(leaf_name(&path).unwrap()), "{path}");
        }
    }
}
