//! Bushes as checks: the ferns and leafy plants Link cuts
//! ([`crate::pickups::BUSHES`]). They drop nothing in vanilla and grow back with
//! every map load: their packs carry no drop param, and no key keeps one
//! cut. With the setting on, each bush becomes a grass tuft's kind of
//! breakable:
//!
//! - its pack takes grass's empty drop param ([`lent`]), so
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

use anyhow::Result;
use ounce_romfs::{ModBuilder, Romfs};

use crate::actors::Tables;
use crate::checks;
use crate::drops::lent;
use crate::gamedata::GameData;
use crate::pickups::BUSHES;
use crate::placed::map_of;

/// Make each bush, and its marked copy, drop and keep its key as grass
/// does. Runs after the marked copies are written, which it reads back.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let packs = (BUSHES.actors.iter())
        .flat_map(|bush| [Some(bush.to_string()), crate::marks::marked_actor(bush)]);
    let packs: Vec<String> = packs.flatten().collect();
    for name in &packs {
        tables.keep_broken(name)?;
    }
    lent::write(romfs, builder, packs, true)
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
    use ounce_formats::Byml;
    use ounce_romfs::ActorPack;

    use super::*;
    use crate::drops::lent::LENDER;
    use crate::game::dev_dump;
    use crate::known::field;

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
            let param = pack.param().unwrap();
            let refs = crate::actors::components(&param).unwrap();
            assert!(!refs.contains_key(field::DROP_REF.get()), "{bush}");
        }
    }
}
