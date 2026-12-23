//! Bushes as checks: the ferns and leafy plants Link cuts
//! ([`crate::pickups::BUSHES`]). They drop nothing in vanilla and grow back with
//! every map load: their packs carry no drop param, and no key keeps one
//! cut. With the setting on, each bush becomes a grass tuft's kind of
//! breakable:
//!
//! - its pack takes grass's empty drop param ([`field::DROP_DEFAULT`]), so
//!   the item placed in a bush drops when it's cut. An undealt bush, or a
//!   dealt one's vanilla twin, still drops nothing: that param's only table
//!   is empty.
//! - its pack takes grass's respawn setting, its row in the game's actor
//!   table grass's word that a break sets the key ([`Tables::keep_broken`]),
//!   and each bush a key copied from a breakable's in its own map ([`keys`]),
//!   so a cut bush stays cut until its area's countdown, as grass does. The
//!   known poll then sees it break. With no such word in the row, the cut
//!   bush dropped its item and its key stayed off (Mac, 2026-12-22).
//!
//! A bush's marked copy takes the same edit.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file, pack_path};

use crate::actors::{Tables, actor_path, path_of, raw, with_ref};
use crate::checks;
use crate::gamedata::GameData;
use crate::known::{ActorName, actor, field};
use crate::pickups::BUSHES;
use crate::standins::chain;

/// The key naming a param file's parent.
const PARENT: &str = "$parent";

/// The pack lending its drop param and respawn setting: a grass tuft's.
const LENDER: &ActorName = actor::OBJ_PLANT_GRASS_A_01;

/// The file `reference` names inside a pack.
fn named(reference: &Byml) -> Option<String> {
    reference.as_string().ok().map(|r| pack_path(r))
}

/// Drop param `root` and every file it names: its `$parent`, the drop's
/// blackboard, its tables and theirs, as `lender` carries them, by path.
fn files(lender: &ActorPack, root: &str) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut next = vec![root.to_owned()];
    while let Some(path) = next.pop() {
        if files.contains_key(&path) {
            continue;
        }
        let data = raw(lender, &path)?;
        let doc = BymlDoc::parse(&data).with_context(|| format!("{}: {path}", lender.name))?;
        let map = doc.root.as_map()?;
        for key in [PARENT, field::BLACKBOARD_TABLE_REF.get()] {
            next.extend(map.get(key).and_then(named));
        }
        for list in [field::DROP_TABLE_RESOURCE_LIST, field::SUB_TABLE_LIST] {
            if let Some(Byml::Array(refs)) = map.get(list.get()) {
                next.extend(refs.iter().filter_map(named));
            }
        }
        files.insert(path, data);
    }
    Ok(files)
}

/// Make each bush, and its marked copy, drop and keep its key as grass
/// does. Runs after the marked copies are written, which it reads back.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let lender = ActorPack::load(romfs, LENDER)?;
    let drop = chain::param(field::DROP_DEFAULT.get());
    let files = files(&lender, &drop)?;
    let like = actor_path(&lender.name);
    let like_param = raw(&lender, &like)?;
    // Not a file of the pack, so none is lent: the game looks it up by name.
    let setting = field::ACTOR_GAME_DATA_SETTING.get();
    let respawn = path_of(&lender, setting)?;
    let packs = (BUSHES.actors.iter())
        .flat_map(|bush| [Some(bush.to_string()), crate::marks::marked_actor(bush)]);
    for name in packs.flatten() {
        tables.keep_broken(&name)?;
        let rel = pack_file(&name);
        let pack = ActorPack::from_bytes(&name, builder.read(&rel)?)?;
        let mut writer = pack.writer();
        // A file the bush already carries stays its own.
        for (path, data) in &files {
            if writer.get_file(path.as_str()).is_none() {
                writer.add_file(path.clone(), data.clone());
            }
        }
        let at = actor_path(&name);
        let old = raw(&pack, &at)?;
        let param = BymlDoc::parse(&old)?;
        let edited = with_ref(param.root.as_map()?, field::DROP_REF.get(), &drop)?;
        let edited = with_ref(&edited, setting, &respawn)?;
        let new = crate::actors::doc(edited, &param).to_binary();
        // A component costs the game more than its bytes: sized like
        // grass's param, which carries both.
        builder.resize_like(&at, old.len(), new.len(), &like, like_param.len())?;
        writer.add_file(at, new);
        builder.write(&rel, &writer.to_binary())?;
    }
    Ok(())
}

/// The map a Banc file belongs to: its path with no `_Static` or
/// `_Dynamic` part, which split one map's placements in two.
fn map_of(file: &str) -> &str {
    let stem = file.split('.').next().unwrap_or(file);
    (stem
        .strip_suffix("_Static")
        .or_else(|| stem.strip_suffix("_Dynamic")))
    .unwrap_or(stem)
}

/// A key for each bush placement, as [`gamedata::add_keys`] takes it: a
/// breakable's in the same map, then the bush's. A key carries its area's
/// countdown, so a bush copies one from its own map's.
///
/// [`gamedata::add_keys`]: crate::gamedata::add_keys
pub fn keys(romfs: &Romfs, gd: &GameData) -> Result<Vec<(u64, u64)>> {
    let resets: HashMap<u64, i64> = gd.key_resets().collect();
    let breakable = |h: &u64| resets.get(h) == Some(&crate::gamedata::BREAKABLE);
    let mut by_map: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for bush in BUSHES.checks(romfs)? {
        by_map
            .entry(map_of(&bush.file).to_owned())
            .or_default()
            .push(bush.hash);
    }
    let mut keys = vec![];
    for file in checks::banc_files(romfs)? {
        let Some(bushes) = by_map.remove(map_of(&file)) else {
            continue;
        };
        let doc = checks::load_banc(romfs, &file)?;
        let placed = checks::actors(&doc.root)?
            .iter()
            .filter_map(checks::hash_of);
        match placed.into_iter().find(breakable) {
            Some(like) => keys.extend(bushes.into_iter().map(|b| (like, b))),
            // Its other file may have one.
            None => _ = by_map.insert(map_of(&file).to_owned(), bushes),
        }
    }
    if let Some(map) = by_map.keys().next() {
        anyhow::bail!("{map} has no breakable's key for its bushes to copy");
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    /// The lent files are the param and its parent, the blackboard, and one
    /// table and subtable, both empty.
    #[test]
    fn the_lent_drop_is_grass_s_empty_one() {
        let Some(romfs) = dev_dump() else { return };
        let lender = ActorPack::load(&romfs, LENDER).unwrap();
        let files = files(&lender, &chain::param(field::DROP_DEFAULT.get())).unwrap();
        let kinds: Vec<_> = files.keys().map(|p| p.split('/').nth(1).unwrap()).collect();
        assert_eq!(
            kinds,
            [
                "Blackboard",
                "DropParam",
                "DropParam",
                "DropSubTable",
                "DropTable"
            ],
            "{files:?}",
        );
    }

    #[test]
    fn a_map_s_static_and_dynamic_files_are_one_map() {
        for file in [
            "Banc/FakeWood/FakeWood_Adult_Static.bcett.byml.zs",
            "Banc/FakeWood/FakeWood_Adult_Dynamic.bcett.byml.zs",
        ] {
            assert_eq!(map_of(file), "Banc/FakeWood/FakeWood_Adult");
        }
    }

    /// Every bush gets a key, each copied from a breakable's in its own map,
    /// and none had one before.
    #[test]
    fn each_bush_takes_a_breakable_s_key_from_its_own_map() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let keys = keys(&romfs, &gd).unwrap();
        assert_eq!(keys.len(), 160);
        let resets: HashMap<u64, i64> = gd.key_resets().collect();
        for (like, bush) in &keys {
            assert_eq!(resets.get(like), Some(&crate::gamedata::BREAKABLE));
            assert!(!resets.contains_key(bush), "{bush} already has a key");
        }
    }

    /// A break sets a bush's key once its row says so, as grass's does.
    #[test]
    fn a_bush_keeps_broken_as_grass_does() {
        let Some(romfs) = dev_dump() else { return };
        let mut tables = Tables::load(&romfs).unwrap();
        let keeps = |tables: &Tables, name: &str| {
            let row = crate::actors::row(&tables.game, name).unwrap();
            row.get(field::IS_RESPAWN.get()).cloned()
        };
        let grass = keeps(&tables, LENDER.get());
        assert_eq!(grass, Some(Byml::Bool(true)));
        for bush in BUSHES.actors {
            assert_eq!(keeps(&tables, bush), None, "{bush} in vanilla");
            tables.keep_broken(bush).unwrap();
            assert_eq!(keeps(&tables, bush), grass, "{bush}");
        }
    }

    /// No bush pack drops in vanilla: each has no drop param of its own.
    #[test]
    fn no_bush_has_a_drop_of_its_own() {
        let Some(romfs) = dev_dump() else { return };
        for bush in BUSHES.actors {
            let pack = ActorPack::load(&romfs, bush).unwrap();
            let param = pack.actor_param().unwrap().unwrap();
            let refs = crate::actors::components(&param).unwrap();
            assert!(!refs.contains_key(field::DROP_REF.get()), "{bush}");
        }
    }
}
