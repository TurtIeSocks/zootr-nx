//! Bombchus among the drops for what Link is low on. The game's supply
//! tables, which pots, crates, trees, grass and rocks fall back to, roll
//! hearts, magic, arrows or seeds, nuts and bombs, each likelier once Link
//! runs short of it. No table in the game holds Bombchus, though they have
//! a drop type and an unlock of their own: they drop once Link has found
//! some. Every supply table with bombs in it takes Bombchus beside them,
//! at the same chance, and Bombchus count as short where bombs do, by share
//! of what Link can hold. A setting of its own
//! ([`crate::settings::Setting::BombchuDrops`]), on in every randomizer.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap, murmur3};
use ounce_romfs::{ModBuilder, pack_file};
use roead::sarc::{Sarc, SarcWriter};
use zootr_hook::switches::BOMBS;

use crate::known::{Name, actor, field};

/// What each drop is short of, and what makes it so.
pub const GLOBALS: &str = "GameParameter/DropGlobalParam/Default.game__drop__DropGlobalParam.bgyml";

/// Every pack with a supply table that rolls bombs.
const PACKS: [&Name; 26] = [
    actor::LAND_TREE_BASE_M,
    actor::OBJ_BROKEN_BOX_A_01,
    actor::OBJ_BROKEN_BOX_A_01_DREAM,
    actor::OBJ_BROKEN_BOX_A_03,
    actor::OBJ_GERUDO_PALM_TREE_A_01,
    actor::OBJ_LIFT_ROCK_A_01,
    actor::OBJ_PLANT_GRASS_A_01,
    actor::OBJ_PLANT_GRASS_A_01_RESPAWN,
    actor::OBJ_POT_A_01,
    actor::OBJ_POT_A_02,
    actor::OBJ_POT_A_02_RESPAWN,
    actor::OBJ_POT_A_03,
    actor::OBJ_POT_A_03_DREAM,
    actor::OBJ_POT_A_04,
    actor::OBJ_POT_A_05,
    actor::OBJ_POT_A_05_DREAM,
    actor::OBJ_POT_A_05_RESPAWN,
    actor::OBJ_POT_A_06,
    actor::OBJ_POT_A_06_DREAM,
    actor::OBJ_POT_A_07,
    actor::OBJ_POT_A_07_RESPAWN,
    actor::OBJ_POT_A_08,
    actor::OBJ_POT_A_08_RESPAWN,
    actor::OBJ_TREE_A_01,
    actor::OBJ_TREE_A_02,
    actor::OBJ_TREE_TUTORIAL_A_01,
];

/// The drop type `word` names.
fn kind(word: &str) -> u32 {
    murmur3(word.as_bytes())
}

fn bombs() -> u32 {
    kind("Bomb")
}

fn bombchus() -> u32 {
    kind("Bombchu")
}

/// Whether `path`, a pack's file, is a supply table's rows.
fn supply(path: &str) -> bool {
    path.starts_with("Drop/DropSubTable/") && path.contains("ResourceSupply")
}

/// Whether `row` drops bombs.
fn is_bomb(row: &Byml) -> bool {
    let kind = row.as_map().ok().and_then(|r| r.get(field::TYPE.get()));
    matches!(kind, Some(Byml::U32(k)) if *k == bombs())
}

/// `row`, dropping Bombchus.
fn as_bombchus(row: &Byml) -> Result<Byml> {
    let mut row = row.as_map()?.clone();
    row.insert(field::TYPE.get().into(), Byml::U32(bombchus()));
    Ok(Byml::Map(row))
}

/// The rows of supply table `table` with Bombchus beside its bombs, if it
/// has any. A table that rolls takes a row like the bombs'. One that gives
/// the shortest of a list takes them in its list, also where bombs are its
/// first or last choice.
fn stocked(table: &BymlMap) -> Result<Option<BymlMap>> {
    let lists = [field::ITEMS, field::ITEMS_MAX_SECOND_CANDIDATE];
    let singles = [
        field::ITEMS_MAX_FIRST_CANDIDATE,
        field::ITEMS_MAX_THIRD_CANDIDATE,
    ];
    let listed = |key: &Name| table.get(key.get()).and_then(|l| l.as_array().ok());
    let bomb = (lists.iter().filter_map(|k| listed(k)).flatten())
        .chain(singles.iter().filter_map(|k| table.get(k.get())))
        .find(|row| is_bomb(row));
    let (Some(bomb), Some(key)) = (bomb, lists.iter().find(|k| listed(k).is_some())) else {
        return Ok(None);
    };
    let row = as_bombchus(bomb)?;
    let mut table = table.clone();
    (table.get_mut(key.get()))
        .context("a listed key is in its table")?
        .as_mut_array()?
        .push(row);
    Ok(Some(table))
}

/// The drop globals with Bombchus short where bombs are: bombs' levels,
/// one for each cap Bombchus can have, at the same share of it.
fn levels(globals: &[u8]) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(globals)?;
    let lottery = (doc.root.as_mut_map()?)
        .get_mut(field::DROP_LOTTERY_MASTER_DATA.get())
        .context("the drop globals have no lottery")?
        .as_mut_map()?;
    for key in [field::DEPLETED_INFO_DATA1, field::DEPLETED_INFO_DATA2] {
        let kinds = lottery
            .get_mut(key.get())
            .context("the lottery has no levels")?
            .as_mut_hash_map()?;
        let mut info = (kinds.get(&bombs()))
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
        kinds.insert(bombchus(), Byml::Map(info));
    }
    Ok(doc.to_binary())
}

/// Stock Bombchus in every supply table, and in each copy of one the seed
/// made: whichever pack loads first serves its table to all. Runs after
/// everything that copies a breakable's pack.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    let globals = builder.read(GLOBALS)?;
    let new = levels(&globals)?;
    builder.scale(GLOBALS, globals.len(), new.len())?;
    builder.write(GLOBALS, &new)?;

    let made = (builder.written().iter()).filter(|rel| rel.starts_with("Pack/Actor/"));
    let packs: BTreeSet<String> = (PACKS.iter().map(|p| pack_file(p)))
        .chain(made.cloned())
        .collect();
    let mut sized = BTreeSet::new();
    for rel in packs {
        let sarc = Sarc::new(builder.read(&rel)?).with_context(|| format!("reading {rel}"))?;
        let mut files = Vec::new();
        for file in sarc.files() {
            let Some(path) = file.name().filter(|n| supply(n)) else {
                continue;
            };
            let mut doc = BymlDoc::parse(file.data())?;
            let Some(table) = stocked(doc.root.as_map()?)? else {
                continue;
            };
            doc.root = Byml::Map(table);
            files.push((path.to_owned(), file.data().len(), doc.to_binary()));
        }
        if files.is_empty() {
            continue;
        }
        let mut writer = SarcWriter::from_sarc(&sarc);
        for (path, old, new) in files {
            // One entry serves every pack's copy of a file.
            if sized.insert(path.clone()) {
                builder.scale(&path, old, new.len())?;
            }
            writer.add_file(path, new);
        }
        builder.write(&rel, &writer.to_binary())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flags::pack_actors;
    use ounce_romfs::ActorPack;

    /// The supply tables of `pack`, by path.
    fn tables(pack: &[u8]) -> Vec<(String, BymlMap)> {
        let sarc = Sarc::new(pack).unwrap();
        let named = |f: roead::sarc::File| Some((f.name()?.to_owned(), f.data().to_vec()));
        (sarc.files().filter_map(named))
            .filter(|(path, _)| supply(path))
            .map(|(path, data)| (path, BymlDoc::parse(&data).unwrap()))
            .map(|(path, doc)| (path, doc.root.as_map().unwrap().clone()))
            .collect()
    }

    /// Each row `table` can drop, by its drop type.
    fn kinds(table: &BymlMap, key: &Name) -> Vec<u32> {
        let rows = match table.get(key.get()) {
            Some(Byml::Array(rows)) => rows.clone(),
            Some(row @ Byml::Map(_)) => vec![row.clone()],
            _ => vec![],
        };
        (rows.iter())
            .map(|r| r.as_map().unwrap()[field::TYPE.get()].as_u32().unwrap())
            .collect()
    }

    #[test]
    fn packs_lists_every_supply_of_bombs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let stocks = |name: &String| {
            let pack = ActorPack::load(&romfs, name).unwrap();
            let raw = romfs.read(&pack_file(&pack.name)).unwrap();
            (tables(&raw).iter()).any(|(_, t)| stocked(t).unwrap().is_some())
        };
        let mut all = pack_actors(&romfs).unwrap();
        all.retain(stocks);
        assert_eq!(all, PACKS);
    }

    #[test]
    fn bombchus_join_bombs_in_every_supply_table() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-chu-drops");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        // A copy the seed made of a pot, which carries the pot's tables.
        let copy = pack_file("Obj_FakePot_001");
        let pot = romfs.read(&pack_file(actor::OBJ_POT_A_01)).unwrap();
        builder
            .add(&copy, &pot, &pack_file(actor::OBJ_POT_A_01))
            .unwrap();
        write(&mut builder).unwrap();
        builder.finish().unwrap();
        let built = |rel: &str| crate::game::read_built(&romfs, &dir, rel);
        for (rel, like) in (PACKS.iter().map(|p| (pack_file(p), pack_file(p))))
            .chain([(copy, pack_file(actor::OBJ_POT_A_01))])
        {
            let (old, new) = (tables(&romfs.read(&like).unwrap()), tables(&built(&rel)));
            assert_eq!(old.len(), new.len(), "{rel}");
            for ((path, old), (_, new)) in old.iter().zip(&new) {
                let bombs = stocked(old).unwrap().is_some();
                let pooled = [field::ITEMS, field::ITEMS_MAX_SECOND_CANDIDATE]
                    .iter()
                    .flat_map(|k| kinds(new, k))
                    .filter(|k| *k == bombchus())
                    .count();
                assert_eq!(pooled, usize::from(bombs), "{rel}: {path}");
                for key in [
                    field::ITEMS_MAX_FIRST_CANDIDATE,
                    field::ITEMS_MAX_THIRD_CANDIDATE,
                ] {
                    assert_eq!(kinds(old, key), kinds(new, key), "{rel}: {path}");
                }
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_table_without_bombs_stays_as_it_was() {
        let row = |word: &str| {
            let mut row = BymlMap::default();
            row.insert(field::TYPE.get().into(), Byml::U32(kind(word)));
            Byml::Map(row)
        };
        let of = |word: &str| {
            let mut table = BymlMap::default();
            table.insert(field::ITEMS.get().into(), Byml::Array(vec![row(word)]));
            table
        };
        if !crate::known::names_loaded() {
            return;
        }
        assert!(stocked(&of("Hp")).unwrap().is_none());
        let bombs = stocked(&of("Bomb")).unwrap().unwrap();
        assert_eq!(kinds(&bombs, field::ITEMS), [super::bombs(), bombchus()]);
    }

    /// Bombchus run short at bombs' share of each cap they can have.
    #[test]
    fn bombchus_run_short_at_bombs_share_of_their_cap() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let doc = BymlDoc::parse(&levels(&romfs.read(GLOBALS).unwrap()).unwrap()).unwrap();
        let root = doc.root.as_map().unwrap();
        let lottery = root[field::DROP_LOTTERY_MASTER_DATA.get()]
            .as_map()
            .unwrap();
        let at = |key: &Name| -> Vec<(i32, i32)> {
            let kinds = lottery[key.get()].as_hash_map().unwrap();
            let info = kinds[&bombchus()].as_map().unwrap();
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
