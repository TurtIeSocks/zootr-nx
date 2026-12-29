//! An actor whose pack has no drop param drops nothing, whatever its
//! placement names: a bush ([`crate::bushes`]) and a few enemies. Each is
//! lent grass's empty one ([`field::DROP_DEFAULT`]), whose only table is
//! empty: the item placed in it drops, and nothing else does.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file, pack_path};

use crate::actors::{PARENT, actor_path, components, path_of, raw, with_ref};
use crate::known::{ActorName, actor, field};
use crate::standins::chain;

/// The pack lending its drop param and respawn setting: a grass tuft's.
pub(crate) const LENDER: &ActorName = actor::OBJ_PLANT_GRASS_A_01;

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

/// Whether actor `name` has a drop param of its own. One that clears its
/// parent's names an empty one.
fn drops(builder: &ModBuilder, name: &str) -> Result<bool> {
    let param = builder.pack(name)?.param()?;
    let parts = components(&param)?;
    let drop = parts.get(field::DROP_REF.get());
    Ok(drop.is_some_and(|d| d.as_string().is_ok_and(|d| !d.is_empty())))
}

/// Lend grass's drop param to each of `names` that has none, each host
/// before its marked copy, and grass's respawn setting too when they
/// `regrow` as it does. Runs after the marked copies are written, which it
/// reads back.
pub(crate) fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    names: impl IntoIterator<Item = String>,
    regrow: bool,
) -> Result<()> {
    let lender = ActorPack::load(romfs, LENDER)?;
    let drop = chain::param(field::DROP_DEFAULT.get());
    let files = files(&lender, &drop)?;
    let like = actor_path(&lender.name);
    let like_param = raw(&lender, &like)?;
    // Not a file of the pack, so none is lent: the game looks it up by name.
    let setting = field::ACTOR_GAME_DATA_SETTING.get();
    let respawn = path_of(&lender, setting)?;
    let mut edited: Vec<(String, Vec<u8>)> = Vec::new();
    for name in names {
        if drops(builder, &name)? {
            continue;
        }
        let pack = builder.pack(&name)?;
        let mut writer = pack.writer();
        // A file the actor already carries stays its own.
        for (path, data) in &files {
            if writer.get_file(path.as_str()).is_none() {
                writer.add_file(path.clone(), data.clone());
            }
        }
        let at = actor_path(&name);
        let old = raw(&pack, &at)?;
        let param = BymlDoc::parse(&old)?;
        let mut new = with_ref(param.root.as_map()?, field::DROP_REF.get(), &drop)?;
        if regrow {
            new = with_ref(&new, setting, &respawn)?;
        }
        let new = crate::actors::doc(new, &param).to_binary();
        // A component costs the game more than its bytes: sized like
        // grass's param, which carries both.
        builder.resize_like(&at, old.len(), new.len(), &like, like_param.len())?;
        edited.push((at, new));
        // A marked copy's pack holds its host's param too, and the game
        // keeps whichever loads first.
        for (path, data) in &edited {
            if pack.raw(path).is_some() {
                writer.add_file(path.clone(), data.clone());
            }
        }
        builder.write(&pack_file(&name), &writer.to_binary())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::pickups::foes;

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

    /// Four of the kinds that are checks have no drop param of their own.
    #[test]
    fn every_enemy_with_a_check_can_drop_an_item_once_lent_to() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-lent-drop");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let kinds: Vec<_> = foes::all().flat_map(|group| group.actors).collect();
        let bare: Vec<&str> = (kinds.iter())
            .filter(|a| !drops(&builder, a).unwrap())
            .map(|a| a.get())
            .collect();
        let without = [
            actor::ENEMY_AMOS_ALWAYS_RESPAWN,
            actor::ENEMY_ANUBIS,
            actor::ENEMY_MIDDLE_BOSS_LIZALFOS,
            actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
        ];
        assert_eq!(bare, without.map(|a| a.get()));
        let names = kinds.iter().map(|a| a.to_string());
        write(&romfs, &mut builder, names, false).unwrap();
        for a in kinds {
            assert!(drops(&builder, a).unwrap(), "{a}");
        }
    }
}
