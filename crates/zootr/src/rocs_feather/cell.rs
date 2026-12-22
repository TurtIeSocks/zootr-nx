//! Roc's Feather's own cell on the pause menu's Equipment page (Roc's
//! Feather spec, "The pause menu cell"). The page makes one cell per
//! entry of the pouch table's equipment list and binds each to the
//! layout part its button name names, so a cell is one more entry and
//! one more part: a copy of the Stone of Agony's hexagon, set beside it
//! under the boots.

use anyhow::{Context, Result, ensure};
use ounce_formats::layout::{Tree, add_part, move_pane};
use ounce_formats::{Byml, BymlDoc, BymlMap, replace_every};
use ounce_romfs::ModBuilder;

use super::{LIKE, NAME};
use crate::colors::files::COMMON_UI;
use crate::game::POUCH_TABLE;
use crate::known::{field, pane};

/// Where the Stone's hexagon moves and the feather's goes, in the
/// equipment panel: the two side by side under the boot columns.
const STONE_AT: [f32; 2] = [-3248.0, -848.0];
const FEATHER_AT: [f32; 2] = [-2810.0, -848.0];

/// The new part's name: the Stone's, numbered after the panel's last
/// head cell.
fn part_name() -> String {
    let stone = pane::PA_HEAD_EQUIP_00.get();
    format!("{}04", stone.strip_suffix("00").unwrap_or(stone))
}

/// The Equipment page's layout file in the archive.
fn layout_file() -> String {
    format!("{}.buil", pane::PA_EQUIPMENT_MENU_00.get())
}

/// The cell: its part in every copy of the page's layout, and its entry
/// in the pouch table.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    let archive = builder.read(COMMON_UI)?;
    let file = layout_file();
    let copies = ounce_formats::copies(&archive, &file)?;
    let layout = edit(&archive[copies[0].clone()])?;
    builder.write(COMMON_UI, &replace_every(&archive, &file, &layout)?)?;

    let mut doc = BymlDoc::parse(&builder.read(POUCH_TABLE)?)?;
    let before = crate::menu_slots::rows(&doc.root);
    entry(&mut doc.root)?;
    let after = crate::menu_slots::rows(&doc.root);
    builder.write(POUCH_TABLE, &doc.to_binary())?;
    builder.scale(POUCH_TABLE, before, after)
}

/// The page's layout with the feather's part added and the Stone's
/// moved beside it.
fn edit(layout: &[u8]) -> Result<Vec<u8>> {
    let mut tree = Tree::parse(layout)?;
    let stone = pane::PA_HEAD_EQUIP_00.get();
    add_part(
        &mut tree,
        stone,
        &part_name(),
        pane::N_EQUIPMENT_00.get(),
        FEATHER_AT,
    )?;
    move_pane(&mut tree, stone, STONE_AT)?;
    Ok(tree.build())
}

/// The equipment list's new last entry: the feather, usable at both
/// ages, on the new part. Page-edge jumps stay on the Stone's entry.
fn entry(root: &mut Byml) -> Result<()> {
    let list = (root.as_mut_map()?.get_mut(field::EQUIPMENT_ARRAY.get()))
        .context("the pause menu lacks its equipment list")?
        .as_mut_array()?;
    let stone = list
        .iter()
        .find(|row| names(row, LIKE.get()))
        .context("the Stone of Agony's entry")?;
    let mut actor = stone.as_map()?[field::ACTOR.get()].as_array()?[0]
        .as_map()?
        .clone();
    actor.insert(field::ACTOR_SHORT.get().into(), Byml::String(NAME.into()));
    ensure!(
        !list.iter().any(|row| names(row, NAME)),
        "the feather has a cell already"
    );
    let mut row = BymlMap::default();
    row.insert(
        field::ACTOR.get().into(),
        Byml::Array(vec![Byml::Map(actor)]),
    );
    row.insert(
        field::BTN_NAME.get().into(),
        Byml::String(part_name().into()),
    );
    list.push(Byml::Map(row));
    Ok(())
}

/// Whether table row `row` lists actor `name`.
fn names(row: &Byml, name: &str) -> bool {
    let actors = row.as_map().ok().and_then(|m| m.get(field::ACTOR.get()));
    let actors = actors.and_then(|a| a.as_array().ok()).unwrap_or_default();
    actors.iter().any(|a| {
        a.as_map()
            .ok()
            .and_then(|m| m.get(field::ACTOR_SHORT.get()))
            == Some(&Byml::String(name.into()))
    })
}

#[cfg(test)]
mod tests {
    use ounce_formats::layout::{Obj, Slot, anim_targets, key_pane};
    use ounce_formats::{city_hash64, copies_where};

    use super::*;
    use crate::colors::LAYOUT_ARCHIVES;
    use crate::game::dev_dump;

    /// Each distinct layout in the game's layout archives, by name.
    fn layouts() -> Vec<(String, Vec<u8>)> {
        let Some(romfs) = dev_dump() else {
            return vec![];
        };
        let mut out: Vec<(String, Vec<u8>)> = vec![];
        for archive in LAYOUT_ARCHIVES {
            let data = romfs.read(archive).unwrap();
            for (name, range) in copies_where(&data, |n| n.ends_with(".buil")).unwrap() {
                if !out.iter().any(|(n, _)| *n == name) {
                    out.push((name, data[range].to_vec()));
                }
            }
        }
        out
    }

    #[test]
    fn every_shipped_layout_writes_back_byte_for_byte() {
        for (name, data) in layouts() {
            let tree = Tree::parse(&data).unwrap_or_else(|e| panic!("{name}: {e:#}"));
            assert!(tree.build() == data, "{name} changed on its way back");
        }
    }

    #[test]
    fn every_dictionary_hash_is_its_names() {
        for (name, data) in layouts() {
            let tree = Tree::parse(&data).unwrap();
            for obj in &tree.objs {
                let Obj::Dict { items } = obj else { continue };
                for item in items {
                    let want = city_hash64(tree.text(item.name).as_bytes());
                    assert_eq!(item.hash, Some(want), "{name}: {}", tree.text(item.name));
                }
            }
        }
    }

    #[test]
    fn the_feather_s_part_copies_the_stone_s_beside_it() {
        let Some(romfs) = dev_dump() else { return };
        let archive = romfs.read(COMMON_UI).unwrap();
        let file = layout_file();
        let vanilla = &archive[ounce_formats::copies(&archive, &file).unwrap()[0].clone()];
        let before = Tree::parse(vanilla).unwrap();
        let built = edit(vanilla).unwrap();
        // It reads back, and writes back as built.
        let after = Tree::parse(&built).unwrap();
        assert!(after.build() == built);

        let panes = |t: &Tree| -> Vec<String> {
            t.dict(0x20)
                .unwrap()
                .iter()
                .map(|n| t.text(n.name).to_owned())
                .collect()
        };
        let (old, new) = (panes(&before), panes(&after));
        let at = new.iter().position(|n| *n == part_name()).unwrap();
        // One pane more, as the panel's last child; the rest in order.
        assert_eq!(new.len(), old.len() + 1);
        let mut without = new.clone();
        without.remove(at);
        assert_eq!(without, old);
        let rec = |t: &Tree, i: usize| t.buf(t.dict(0x20).unwrap()[i].obj).unwrap().clone();
        let u32_at = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let f32_at = |b: &[u8], o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let panel = new
            .iter()
            .position(|n| n == pane::N_EQUIPMENT_00.get())
            .unwrap();
        let feather = rec(&after, at);
        assert_eq!(u32_at(&feather, 0x28) as usize, panel);
        assert_eq!(u32_at(&feather, 0x34) as usize, at + 1);
        assert_eq!(u32_at(&rec(&after, panel), 0x34) as usize, at + 1);
        assert_eq!([f32_at(&feather, 0x1c), f32_at(&feather, 0x20)], FEATHER_AT);
        let stone = new
            .iter()
            .position(|n| n == pane::PA_HEAD_EQUIP_00.get())
            .unwrap();
        let stone = rec(&after, stone);
        assert_eq!([f32_at(&stone, 0x1c), f32_at(&stone, 0x20)], STONE_AT);
        // Every pane's subtree still ends past it, and its parent before it.
        for (i, name) in new.iter().enumerate() {
            let b = rec(&after, i);
            assert!(u32_at(&b, 0x34) as usize > i, "{name}");
            let up = u32_at(&b, 0x28);
            assert!(i == 0 || (up as usize) < i, "{name}");
        }

        // Each animation drives the pane it did, by name.
        let driven = |t: &Tree, names: &[String]| -> Vec<String> {
            let targets = anim_targets(t).unwrap();
            targets
                .iter()
                .map(|&(_, k)| names[key_pane(&t.pool[k])].clone())
                .collect()
        };
        assert_eq!(driven(&after, &new), driven(&before, &old));

        // The part: the Stone's record and frame, on the new pane, last.
        let parts = after.dict(0xc0).unwrap();
        let last = parts.last().unwrap();
        assert_eq!(after.text(last.name), part_name());
        assert_eq!(u32_at(after.buf(last.obj).unwrap(), 0x40) as usize, at);
        assert_eq!(u32_at(&feather, 0x40) >> 16, (parts.len() - 1) as u32);
        let Slot::Obj(anims) = after.slot(last.obj, 0x28) else {
            panic!("no frame")
        };
        let Slot::Obj(frame) = after.items(anims)[0] else {
            panic!("no frame")
        };
        assert_eq!(f32_at(after.buf(frame).unwrap(), 8), 25.0);
        // Its own objects, not the Stone's.
        let stone_part = before
            .dict(0xc0)
            .unwrap()
            .iter()
            .find(|n| before.text(n.name) == pane::PA_HEAD_EQUIP_00.get())
            .unwrap()
            .obj;
        assert_ne!(after.slot(last.obj, 0x28), before.slot(stone_part, 0x28));
    }

    #[test]
    fn the_table_gains_the_feather_s_entry() {
        let Some(romfs) = dev_dump() else { return };
        let mut doc = BymlDoc::parse(&romfs.read(POUCH_TABLE).unwrap()).unwrap();
        let before = crate::menu_slots::rows(&doc.root);
        entry(&mut doc.root).unwrap();
        assert_eq!(crate::menu_slots::rows(&doc.root), before + 1);
        let list = doc.root.as_map().unwrap()[field::EQUIPMENT_ARRAY.get()]
            .as_array()
            .unwrap();
        let last = list.last().unwrap();
        assert!(names(last, NAME));
        let row = last.as_map().unwrap();
        assert_eq!(row[field::BTN_NAME.get()], Byml::String(part_name().into()));
        assert_eq!(row.len(), 2, "no page-edge jumps of its own");
        assert!(entry(&mut doc.root).is_err(), "a second cell");
    }
}
