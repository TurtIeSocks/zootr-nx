//! What breakables and enemies drop: Bombchus among the drops, and the
//! Resource Drops settings ([`Drops`]). Pots, grass, rocks, trees and
//! enemies roll a table of rows, each a drop, its odds and how many pieces
//! it leaves. One pass over the tables makes every change, since a table's
//! RESTBL entry can be grown only once. A spot whose drop the game sets
//! keeps it, at the size Drop Sizes picks.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ModBuilder, pack_file, pack_of};
use roead::sarc::{Sarc, SarcWriter};

use crate::known::{ActorName, Name, field, item};
use crate::packs::Packs;
use crate::progressive::Lines;
use crate::settings::{DropPick, Drops, Sizes, Source};
use packs::Family;
use table::{Kind, reference};

pub mod bags;
pub mod bombchus;
pub mod lent;
mod packs;
mod table;

/// What each drop is short of, what makes it so, and the actor each type
/// of drop leaves.
pub const GLOBALS: &str = "GameParameter/DropGlobalParam/Default.game__drop__DropGlobalParam.bgyml";

/// One seed's changes to the drop tables.
struct Pass<'a> {
    drops: &'a Drops,
    bombchus: bool,
    /// Which bags the seed shuffles.
    lines: Lines,
}

impl Pass<'_> {
    fn sized(&self) -> bool {
        self.drops.sizes.sizes != Sizes::Vanilla
    }

    /// Every pack with a table this seed changes, the game's own.
    fn packs(&self) -> impl Iterator<Item = &'static ActorName> {
        let changes = |source: &Source| self.sized() || source.pick != DropPick::Vanilla;
        [
            (
                self.bombchus || changes(&self.drops.breakables),
                packs::BREAKABLES,
            ),
            (changes(&self.drops.enemies), packs::ENEMIES),
            (self.sized(), packs::SETS),
        ]
        .into_iter()
        .filter(|(changed, _)| *changed)
        .flat_map(|(_, packs)| packs.iter().copied())
    }

    /// The ammo a table can take. Bombchus only join with their setting, as
    /// a game without it never drops one.
    fn ammo(&self) -> Vec<Kind> {
        let mut all = vec![Kind::Ranged, Kind::Bombs];
        all.extend(self.bombchus.then_some(Kind::Bombchus));
        all.extend([Kind::Nuts, Kind::Sticks]);
        all
    }

    /// The sub-table at `path` as this seed has it.
    fn table(&self, path: &str, table: &BymlMap) -> Result<BymlMap> {
        let mut new = match self.bombchus && bombchus::supply(path) {
            true => bombchus::stocked(table)?.unwrap_or_else(|| table.clone()),
            false => table.clone(),
        };
        let Some(family) = Family::of(path) else {
            return Ok(new);
        };
        let source = match family {
            Family::Breakable => self.drops.breakables,
            Family::Enemy => self.drops.enemies,
            Family::Set => Source::default(),
        };
        new = match source.pick {
            DropPick::Vanilla => new,
            DropPick::Nothing => table::empty(&new),
            DropPick::Custom => table::by_weight(&new, source.weights, &self.ammo())?,
            DropPick::AsNeeded => {
                let kinds = [vec![Kind::Magic], self.ammo(), vec![Kind::Heart]].concat();
                table::by_need(&new, &kinds)?
            }
        };
        if self.sized() {
            table::resize(&mut new, |kind| pieces(&self.drops.sizes, kind))?;
        }
        if self.drops.sizes.sizes == Sizes::Plentiful {
            table::enlarge_jars(&mut new)?;
        }
        Ok(new)
    }

    /// The drop globals as this seed has them.
    fn globals(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut doc = BymlDoc::parse(data)?;
        let root = doc.root.as_mut_map()?;
        let lottery = part(root, field::DROP_LOTTERY_MASTER_DATA)?.as_mut_map()?;
        if self.bombchus {
            bombchus::levels(lottery)?;
        }
        bags::lock(lottery, self.lines)?;
        if self.sized() {
            // Some enemies leave a bundle of five, which no count of threes makes.
            let small = part(lottery, field::ARROW_ACTOR)?.clone();
            *part(lottery, field::ARROW_ACTOR_MID)? = small;
        }
        if self.drops.sizes.sizes == Sizes::Plentiful {
            let large = Byml::String(reference(item::OBJ_MAGIC_JAR_LARGE).into());
            let lottery = part(root, field::DROP_LOTTERY_MASTER_DATA)?.as_mut_map()?;
            *part(lottery, field::MP_ACTOR)? = large;
            let unlocks = part(lottery, field::DROP_UNLOCK_CONDITION)?.as_mut_array()?;
            add_large_jar(unlocks, field::ACTOR)?;
            let ready = part(root, field::SHARE_PRE_LOAD_ACTOR_LIST)?.as_mut_array()?;
            add_large_jar(ready, field::ACTOR_NAME)?;
        }
        if self.sized() {
            let ready = part(root, field::SHARE_PRE_LOAD_ACTOR_LIST)?.as_mut_array()?;
            keep_ready(ready, &self.drops.sizes)?;
        }
        Ok(doc.to_binary())
    }
}

/// `map`'s value at `key`.
fn part<'a>(map: &'a mut BymlMap, key: &Name) -> Result<&'a mut Byml> {
    (map.get_mut(key.get())).with_context(|| format!("the drop globals have no {key}"))
}

/// Gives the large magic jar the row of `rows` that names the small one at
/// `key`: what unlocks it, or how many the game keeps ready.
fn add_large_jar(rows: &mut Vec<Byml>, key: &Name) -> Result<()> {
    let small = reference(item::OBJ_MAGIC_JAR_SMALL);
    let named = |row: &&Byml| {
        let name = row.as_map().ok().and_then(|r| r.get(key.get()));
        matches!(name, Some(Byml::String(n)) if **n == *small)
    };
    let mut row = (rows.iter().find(named))
        .context("the drop globals have no small magic jar")?
        .as_map()?
        .clone();
    let large = reference(item::OBJ_MAGIC_JAR_LARGE);
    row.insert(key.get().into(), Byml::String(large.into()));
    rows.push(Byml::Map(row));
    Ok(())
}

/// How many pieces the game keeps ready in all, whatever the rows ask. It
/// fills them in the rows' order, so past this the last rows get none.
const READY: i32 = 26;

/// Shares the pieces kept ready between `rows`, for a whole drop at `sizes`.
/// Grass is gone as soon as it's cut, and a piece that wasn't ready goes
/// with it, all but the first. An ammo that leaves five needs four ready.
/// Every other drop is one piece, and keeps one. The rows short of that fill
/// evenly, then what's left goes back to the game's own counts.
fn keep_ready(rows: &mut [Byml], sizes: &Packs) -> Result<()> {
    let mut shares = Vec::new();
    for row in rows.iter_mut() {
        let row = row.as_mut_map()?;
        let ammo = Kind::ALL.into_iter().find(|kind| {
            let named = |n: &str| kind.ammo().iter().any(|a| reference(a) == n);
            matches!(row.get(field::ACTOR_NAME.get()), Some(Byml::String(n)) if named(n))
        });
        let need = ammo
            .and_then(|kind| pieces(sizes, kind))
            .map_or(1, |n| n - 1);
        let num = part(row, field::NUM)?;
        shares.push((need, num.as_i32()?, num));
    }
    let wants = shares
        .iter()
        .map(|(need, own, _)| (*need, *own))
        .collect::<Vec<_>>();
    for ((.., num), ready) in shares.into_iter().zip(share(&wants, READY)) {
        *num = Byml::I32(ready);
    }
    Ok(())
}

/// Splits `room` between rows that each need some and had some of their
/// own: one at a time to every row short of its need, then of its own.
fn share(wants: &[(i32, i32)], room: i32) -> Vec<i32> {
    let mut got = vec![0; wants.len()];
    let mut left = room;
    for want in [|w: &(i32, i32)| w.0, |w: &(i32, i32)| w.0.max(w.1)] {
        let most = wants.iter().map(want).max().unwrap_or(0);
        for level in 0..most {
            for (got, row) in got.iter_mut().zip(wants) {
                if left > 0 && *got == level && *got < want(row) {
                    *got += 1;
                    left -= 1;
                }
            }
        }
    }
    got
}

/// How many pieces of `kind` make one drop at `sizes`, if it's ammo. A
/// loose bundle holds three arrows or seeds, and every other piece is one.
fn pieces(sizes: &Packs, kind: Kind) -> Option<i32> {
    let (at, each) = match kind {
        Kind::Bombs => (0, 1),
        Kind::Bombchus => (1, 1),
        Kind::Ranged => (2, 3),
        Kind::Nuts => (4, 1),
        Kind::Sticks => (5, 1),
        Kind::Heart | Kind::Magic | Kind::Rupee => return None,
    };
    Some((sizes.counts()[at] / each).max(1))
}

/// Makes the seed's drops, in the game's packs and in each copy of one the
/// seed made: whichever pack loads first serves its table to all. Runs
/// after everything that copies a breakable's or an enemy's pack.
pub fn write(builder: &mut ModBuilder, drops: &Drops, bombchus: bool, lines: Lines) -> Result<()> {
    let pass = Pass {
        drops,
        bombchus,
        lines,
    };
    let globals = builder.read(GLOBALS)?;
    let new = pass.globals(&globals)?;
    if new != globals {
        builder.scale(GLOBALS, globals.len(), new.len())?;
        builder.write(GLOBALS, &new)?;
    }
    let mut packs: BTreeSet<String> = pass.packs().map(|p| pack_file(p)).collect();
    if packs.is_empty() {
        return Ok(());
    }
    let made = (builder.written().iter()).filter(|rel| pack_of(rel).is_some());
    packs.extend(made.cloned());
    let mut sized = BTreeSet::new();
    for rel in packs {
        let sarc = Sarc::new(builder.read(&rel)?).with_context(|| format!("reading {rel}"))?;
        let mut files = Vec::new();
        for file in sarc.files() {
            let Some(path) = file.name().filter(|n| n.starts_with("Drop/DropSubTable/")) else {
                continue;
            };
            let mut doc = BymlDoc::parse(file.data())?;
            let old = doc.root.as_map()?;
            let table = pass.table(path, old).with_context(|| path.to_owned())?;
            if table == *old {
                continue;
            }
            let rows = [old, &table].map(|t| table::rows(t).count());
            doc.root = Byml::Map(table);
            let new = doc.to_binary();
            // Each row costs the game memory, and a row that picks by need
            // is a few bytes: sized by those, the Mac build crashed.
            let grew = match rows[1] > rows[0] {
                true => rows,
                false => [file.data().len(), new.len()],
            };
            files.push((path.to_owned(), grew, new));
        }
        if files.is_empty() {
            continue;
        }
        let mut writer = SarcWriter::from_sarc(&sarc);
        for (path, [old, now], new) in files {
            // One entry serves every pack's copy of a file.
            if sized.insert(path.clone()) {
                builder.scale(&path, old, now)?;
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
    use crate::game::{dev_dump, read_built};
    use crate::known::actor;
    use ounce_formats::Restbl;
    use ounce_romfs::Romfs;

    /// The drop sub-tables of the pack at `rel`, by path.
    fn tables(pack: &[u8]) -> Vec<(String, BymlMap)> {
        let sarc = Sarc::new(pack).unwrap();
        let named = |f: roead::sarc::File| Some((f.name()?.to_owned(), f.data().to_vec()));
        (sarc.files().filter_map(named))
            .filter(|(path, _)| path.starts_with("Drop/DropSubTable/"))
            .map(|(path, data)| (path, BymlDoc::parse(&data).unwrap()))
            .map(|(path, doc)| (path, doc.root.as_map().unwrap().clone()))
            .collect()
    }

    /// The pack at `rel` in the seed at `dir`, the game's own where the seed
    /// left it alone.
    fn pack(romfs: &Romfs, dir: &std::path::Path, rel: &str) -> Vec<u8> {
        match dir.join("romfs").join(rel).is_file() {
            true => read_built(romfs, dir, rel),
            false => romfs.read(rel).unwrap(),
        }
    }

    fn kinds(table: &BymlMap) -> Vec<Kind> {
        table::rows(table).filter_map(Kind::of).collect()
    }

    fn drops(breakables: DropPick, enemies: DropPick, sizes: Sizes) -> Drops {
        let source = |pick| Source {
            pick,
            weights: [25; 4],
        };
        Drops {
            breakables: source(breakables),
            enemies: source(enemies),
            sizes: Packs::at(sizes),
        }
    }

    /// `rel` and its tables in a seed with `drops`.
    fn built(
        romfs: &Romfs,
        name: &str,
        drops: &Drops,
        rels: &[String],
    ) -> Vec<Vec<(String, BymlMap)>> {
        let dir = scratch::dir(name);
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        write(&mut builder, drops, false, Lines::default()).unwrap();
        builder.finish().unwrap();
        let all = (rels.iter()).map(|rel| tables(&pack(romfs, &dir, rel)));
        all.collect()
    }

    #[test]
    fn a_game_with_every_drop_vanilla_keeps_its_own() {
        let vanilla = Drops::default();
        let pass = |bombchus| Pass {
            drops: &vanilla,
            bombchus,
            lines: Lines::default(),
        };
        assert_eq!(pass(false).packs().count(), 0);
        assert_eq!(pass(true).packs().count(), packs::BREAKABLES.len());
        let Some(romfs) = dev_dump() else {
            return;
        };
        // Written only where it changed, so it has to come back byte for byte.
        let globals = romfs.read(GLOBALS).unwrap();
        assert!(pass(false).globals(&globals).unwrap() == globals);
    }

    #[test]
    fn bombchus_join_bombs_in_every_supply_table() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-chu-drops");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        // A copy the seed made of a pot, which carries the pot's tables.
        let copy = pack_file("Obj_FakePot_001");
        let pot = pack_file(actor::OBJ_POT_A_01);
        builder
            .add(&copy, &romfs.read(&pot).unwrap(), &pot)
            .unwrap();
        write(&mut builder, &Drops::default(), true, Lines::default()).unwrap();
        builder.finish().unwrap();
        let own = packs::BREAKABLES
            .iter()
            .map(|p| (pack_file(p), pack_file(p)));
        let mut joined = 0;
        for (rel, like) in own.chain([(copy, pot)]) {
            let old = tables(&romfs.read(&like).unwrap());
            let new = tables(&pack(&romfs, &dir, &rel));
            assert_eq!(old.len(), new.len(), "{rel}");
            for ((path, old), (_, new)) in old.iter().zip(&new) {
                let bombs = bombchus::supply(path) && kinds(old).contains(&Kind::Bombs);
                let chus = kinds(new).iter().filter(|k| **k == Kind::Bombchus).count();
                assert_eq!(chus, usize::from(bombs), "{rel}: {path}");
                assert_eq!(kinds(new).len(), kinds(old).len() + chus, "{rel}: {path}");
                joined += chus;
            }
        }
        assert!(joined > 0);
    }

    /// A row costs the game memory of its own, and one that picks by need
    /// takes fewer bytes than the row it replaced.
    #[test]
    fn a_table_s_memory_grows_with_its_rows() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let rels = [actor::OBJ_POT_A_01, actor::ENEMY_STALCHILD].map(|p| pack_file(p));
        let restbl = romfs.restbl_rel().unwrap();
        let own = Restbl::parse(&romfs.read(&restbl).unwrap()).unwrap();
        for pick in [DropPick::AsNeeded, DropPick::Custom] {
            let dir = scratch::dir("zootr-drop-memory");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            let drops = drops(pick, pick, Sizes::Vanilla);
            write(&mut builder, &drops, false, Lines::default()).unwrap();
            builder.finish().unwrap();
            let sized = Restbl::parse(&read_built(&romfs, &dir, &restbl)).unwrap();
            let mut grew = 0;
            for rel in &rels {
                let old = tables(&romfs.read(rel).unwrap());
                let new = tables(&pack(&romfs, &dir, rel));
                for ((path, old), (_, new)) in old.iter().zip(&new) {
                    let [had, has] = [old, new].map(|t| table::rows(t).count());
                    if has <= had {
                        continue;
                    }
                    let [was, now] = [&own, &sized].map(|r| r.get(path).unwrap() as usize);
                    let row = was / had;
                    assert!(
                        now - was >= row * (has - had),
                        "{pick:?} {path}: {was} -> {now} for {had} -> {has} rows"
                    );
                    grew += 1;
                }
            }
            assert!(grew > 0, "{pick:?}");
        }
    }

    /// Each pick changes its own family's tables and no other's.
    #[test]
    fn each_source_drops_as_its_own_row_says() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let rels = [actor::OBJ_POT_A_01, actor::ENEMY_STALCHILD].map(|p| pack_file(p));
        let own: Vec<_> = (rels.iter())
            .map(|r| tables(&romfs.read(r).unwrap()))
            .collect();
        for pick in [DropPick::AsNeeded, DropPick::Custom, DropPick::Nothing] {
            for (at, family) in [Family::Breakable, Family::Enemy].into_iter().enumerate() {
                let picks = |f| if f == family { pick } else { DropPick::Vanilla };
                let drops = drops(
                    picks(Family::Breakable),
                    picks(Family::Enemy),
                    Sizes::Vanilla,
                );
                let new = built(&romfs, "zootr-drop-picks", &drops, &rels);
                assert_eq!(new[1 - at], own[1 - at], "{pick:?} {family:?}");
                for ((path, new), (_, old)) in new[at].iter().zip(&own[at]) {
                    // The pots before a boss pick by need in the game too.
                    let picks = old.contains_key(field::LOTTERY_TYPE.get());
                    let kept = picks && pick == DropPick::AsNeeded;
                    if kept || Family::of(path) != Some(family) {
                        assert_eq!(new, old, "{pick:?}: {path}");
                    } else if pick == DropPick::Nothing {
                        assert!(kinds(new).is_empty(), "{path}");
                    } else {
                        assert!(kinds(new).contains(&Kind::Heart), "{pick:?}: {path}");
                        assert!(kinds(new).contains(&Kind::Magic), "{pick:?}: {path}");
                    }
                }
            }
        }
    }

    /// A size is that many pieces, on a spot's set drop too.
    #[test]
    fn a_size_is_pieces_on_the_ground() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let count = |row: &Byml| {
            let count = row.as_map().unwrap().get(field::DROP_CREATE_COUNT.get());
            count.map_or(1, |n| n.as_i32().unwrap())
        };
        let rels = [actor::OBJ_POT_A_01, actor::ENEMY_STALCHILD].map(|p| pack_file(p));
        for (sizes, bombs, ranged, nuts) in [
            (Sizes::Sparse, 1, 1, 1),
            (Sizes::Normal, 3, 2, 2),
            (Sizes::Plentiful, 5, 3, 3),
            (Sizes::Custom, 10, 4, 7),
        ] {
            let mut drops = drops(DropPick::Vanilla, DropPick::Vanilla, sizes);
            drops.sizes.custom = [10, 10, 12, 12, 7, 7];
            let mut seen = 0;
            for (path, table) in built(&romfs, "zootr-drop-sizes", &drops, &rels).concat() {
                if Family::of(&path).is_none() {
                    continue;
                }
                for row in table::rows(&table) {
                    let want = match Kind::of(row) {
                        Some(Kind::Bombs | Kind::Bombchus) => bombs,
                        Some(Kind::Ranged) => ranged,
                        Some(Kind::Nuts | Kind::Sticks) => nuts,
                        _ => continue,
                    };
                    assert_eq!(count(row), want, "{sizes:?}: {path}");
                    seen += 1;
                }
            }
            assert!(seen > 0);
        }
    }

    /// Grass leaves only what the game keeps ready, and one.
    #[test]
    fn enough_of_each_ammo_is_ready_for_a_whole_drop() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let globals = romfs.read(GLOBALS).unwrap();
        let ready = |sizes, custom| {
            let mut drops = drops(DropPick::Vanilla, DropPick::Vanilla, sizes);
            drops.sizes.custom = custom;
            let pass = Pass {
                drops: &drops,
                bombchus: false,
                lines: Lines::default(),
            };
            let doc = BymlDoc::parse(&pass.globals(&globals).unwrap()).unwrap();
            let rows = &doc.root.as_map().unwrap()[field::SHARE_PRE_LOAD_ACTOR_LIST.get()];
            let rows = rows.as_array().unwrap().iter().map(|r| r.as_map().unwrap());
            let num = |r: &BymlMap| r[field::NUM.get()].as_i32().unwrap();
            assert!(rows.clone().map(num).sum::<i32>() <= READY);
            [
                item::OBJ_BOMB,
                item::OBJ_BOMBCHU,
                item::OBJ_ARROW_BUNDLE_SMALL,
                item::OBJ_DEKU_SEED,
                item::OBJ_DEKU_NUT,
                item::OBJ_DEKU_STICK,
            ]
            .map(|actor| {
                let name = Byml::String(reference(actor).into());
                let row = rows.clone().find(|r| r[field::ACTOR_NAME.get()] == name);
                num(row.unwrap())
            })
        };
        let none = [1; 6];
        assert_eq!(ready(Sizes::Vanilla, none), [2, 1, 2, 2, 2, 2]);
        assert_eq!(ready(Sizes::Normal, none), [2, 2, 2, 2, 2, 2]);
        assert_eq!(ready(Sizes::Plentiful, none), [4, 4, 2, 2, 2, 2]);
        let bombs = ready(Sizes::Custom, [10, 1, 3, 3, 1, 1]);
        assert_eq!(bombs[0], 9);
        // Both ages' ammo at ten bundles fits beside one of everything else.
        let arrows = ready(Sizes::Custom, [1, 1, 30, 30, 1, 1]);
        assert_eq!(arrows[2..4], [9, 9]);
        // Beside the rest at Normal it doesn't. Played: grass leaves seven.
        let arrows = ready(Sizes::Custom, [3, 3, 30, 30, 2, 2]);
        assert_eq!(arrows, [2, 2, 6, 6, 1, 1]);
        // Too much for the game to keep: each still leaves five.
        let all = ready(Sizes::Custom, [10, 10, 6, 6, 10, 10]);
        assert!(all.iter().all(|n| *n == 1 || *n >= 4), "{all:?}");
    }

    #[test]
    fn a_short_row_fills_before_one_that_has_its_need() {
        assert_eq!(share(&[(3, 0), (1, 4), (1, 1)], 6), [3, 2, 1]);
        assert_eq!(share(&[(9, 2), (9, 2), (1, 2)], 9), [4, 4, 1]);
    }

    #[test]
    fn plentiful_magic_is_a_large_jar_the_small_ones_flag_unlocks() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let globals = romfs.read(GLOBALS).unwrap();
        let jars = |sizes| {
            let drops = drops(DropPick::Vanilla, DropPick::Vanilla, sizes);
            let pass = Pass {
                drops: &drops,
                bombchus: false,
                lines: Lines::default(),
            };
            let doc = BymlDoc::parse(&pass.globals(&globals).unwrap()).unwrap();
            let root = doc.root.as_map().unwrap();
            let lottery = root[field::DROP_LOTTERY_MASTER_DATA.get()]
                .as_map()
                .unwrap();
            let large = Byml::String(reference(item::OBJ_MAGIC_JAR_LARGE).into());
            let named = |rows: &Byml, key: &Name| {
                let rows = rows.as_array().unwrap().iter();
                rows.filter(|r| r.as_map().unwrap()[key.get()] == large)
                    .count()
            };
            (
                lottery[field::MP_ACTOR.get()] == large,
                named(&lottery[field::DROP_UNLOCK_CONDITION.get()], field::ACTOR),
                named(
                    &root[field::SHARE_PRE_LOAD_ACTOR_LIST.get()],
                    field::ACTOR_NAME,
                ),
                lottery[field::ARROW_ACTOR.get()] == lottery[field::ARROW_ACTOR_MID.get()],
            )
        };
        assert_eq!(jars(Sizes::Vanilla), (false, 0, 0, false));
        assert_eq!(jars(Sizes::Normal), (false, 0, 0, true));
        assert_eq!(jars(Sizes::Plentiful), (true, 1, 1, true));
    }
}
