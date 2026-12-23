//! Bombchus among the drops for what Link is low on. The game's supply
//! tables, which pots, crates, trees, grass and rocks fall back to, roll
//! hearts, magic, arrows or seeds, nuts and bombs, each likelier once Link
//! runs short of it. No table in the game holds Bombchus, though they have
//! a drop type and an unlock of their own: they drop once Link has found
//! some. Every supply table with bombs in it takes Bombchus beside them,
//! at the same chance, and Bombchus count as short where bombs do, by share
//! of what Link can hold. A setting of its own
//! ([`crate::settings::Setting::BombchuDrops`]), on in every randomizer.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlMap};
use zootr_hook::switches::BOMBS;

use super::table::{Kind, LISTS, rows};
use crate::actors::Tables;
use crate::known::{Name, actor, field};
use crate::rsdb;

/// Whether `path`, a pack's file, is a supply table's rows.
pub(super) fn supply(path: &str) -> bool {
    path.starts_with("Drop/DropSubTable/") && path.contains("ResourceSupply")
}

/// Has a loose Bombchu give one, as a loose bomb does. The game never drops
/// one, and its row holds the five a shop's bundle gave. Before anything
/// reads the rows.
pub fn write_loose(tables: &mut Tables) -> Result<()> {
    let edited = tables.edit_pouch(|row| {
        let id = row.get(rsdb::ROW_ID).and_then(|v| v.as_string().ok());
        let loose = id.is_some_and(|id| **id == **actor::OBJ_BOMBCHU);
        if loose {
            row.insert(field::BUNDLE_ACTOR_NUM.get().into(), Byml::I32(1));
        }
        loose
    })?;
    ensure!(edited == 1, "{edited} rows for a loose Bombchu");
    Ok(())
}

/// The rows of supply table `table` with Bombchus beside its bombs, if it
/// has any. A table that rolls takes a row like the bombs'. One that gives
/// the shortest of a list takes them in its list, also where bombs are its
/// first or last choice.
pub(super) fn stocked(table: &BymlMap) -> Result<Option<BymlMap>> {
    let bomb = rows(table).find(|row| Kind::of(row) == Some(Kind::Bombs));
    let list = LISTS.iter().find(|k| table.contains_key(k.get()));
    let (Some(bomb), Some(list)) = (bomb, list) else {
        return Ok(None);
    };
    let mut row = bomb.as_map()?.clone();
    row.insert(field::TYPE.get().into(), Byml::U32(Kind::Bombchus.word()));
    let mut table = table.clone();
    (table.get_mut(list.get()))
        .context("a listed key is in its table")?
        .as_mut_array()?
        .push(Byml::Map(row));
    Ok(Some(table))
}

/// Has Bombchus in the drop globals' `lottery` be short where bombs are:
/// bombs' levels, one for each cap Bombchus can have, at the same share of
/// it.
pub(super) fn levels(lottery: &mut BymlMap) -> Result<()> {
    for key in [field::DEPLETED_INFO_DATA1, field::DEPLETED_INFO_DATA2] {
        let kinds = lottery
            .get_mut(key.get())
            .context("the lottery has no levels")?
            .as_mut_hash_map()?;
        let mut info = (kinds.get(&Kind::Bombs.word()))
            .context("bombs have no levels")?
            .as_map()?
            .clone();
        let list = info
            .get_mut(field::DEPLETED_VALUE_LIST.get())
            .context("bombs' levels have no list")?
            .as_mut_array()?;
        let bomb = list.first().context("bombs have no level")?.as_map()?;
        let of = |key: &Name| -> Result<i32> {
            let value = bomb.get(key.get()).context("a level lacks a number")?;
            Ok(value.as_i32()?)
        };
        let (max, now) = (of(field::MAX_NUM)?, of(field::NOW_NUM)?);
        ensure!(max > 0, "bombs' level has no cap");
        let level = |cap: i32| {
            let mut level = bomb.clone();
            level.insert(field::MAX_NUM.get().into(), Byml::I32(cap));
            // Rounded up, so no cap's level is a smaller share than bombs'.
            let now = (now * cap + max - 1) / max;
            level.insert(field::NOW_NUM.get().into(), Byml::I32(now));
            Byml::Map(level)
        };
        *list = BOMBS.map(level).to_vec();
        kinds.insert(Kind::Bombchus.word(), Byml::Map(info));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drops::GLOBALS;
    use ounce_formats::BymlDoc;

    #[test]
    fn a_table_without_bombs_stays_as_it_was() {
        if !crate::known::names_loaded() {
            return;
        }
        let of = |kind: Kind| {
            let mut row = BymlMap::default();
            row.insert(field::TYPE.get().into(), Byml::U32(kind.word()));
            let mut table = BymlMap::default();
            table.insert(field::ITEMS.get().into(), Byml::Array(vec![Byml::Map(row)]));
            table
        };
        assert!(stocked(&of(Kind::Heart)).unwrap().is_none());
        let bombs = stocked(&of(Kind::Bombs)).unwrap().unwrap();
        let kinds: Vec<_> = rows(&bombs).filter_map(Kind::of).collect();
        assert_eq!(kinds, [Kind::Bombs, Kind::Bombchus]);
    }

    /// Bombchus run short at bombs' share of each cap they can have.
    #[test]
    fn bombchus_run_short_at_bombs_share_of_their_cap() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(GLOBALS).unwrap()).unwrap();
        let root = doc.root.as_mut_map().unwrap();
        let lottery = root.get_mut(field::DROP_LOTTERY_MASTER_DATA.get());
        let lottery = lottery.unwrap().as_mut_map().unwrap();
        levels(lottery).unwrap();
        let at = |key: &Name| -> Vec<(i32, i32)> {
            let kinds = lottery[key.get()].as_hash_map().unwrap();
            let info = kinds[&Kind::Bombchus.word()].as_map().unwrap();
            let list = info[field::DEPLETED_VALUE_LIST.get()].as_array().unwrap();
            let number = |l: &Byml, k: &Name| l.as_map().unwrap()[k.get()].as_i32().unwrap();
            (list.iter())
                .map(|l| (number(l, field::MAX_NUM), number(l, field::NOW_NUM)))
                .collect()
        };
        assert_eq!(at(field::DEPLETED_INFO_DATA1), [(20, 3), (30, 5), (40, 6)]);
        assert_eq!(
            at(field::DEPLETED_INFO_DATA2),
            [(20, 8), (30, 12), (40, 16)]
        );
    }
}
