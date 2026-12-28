//! The arrows on each side of a slot while Link picks from it (slot picker
//! arrows spec): the page's own arrow, which its edge has for the next
//! page, and its shadow, copied to the slot's edges. They're the page's
//! last panes, drawn over its cells, and transparent until the hook colors
//! them ([`zootr_hook::Slot::arrows`]).

use anyhow::{Context, Result};
use ounce_formats::layout::{NewPicture, Tree, add_picture, palette, pane_at};
use ounce_formats::{Byml, Fields};
use ounce_romfs::ModBuilder;
use zootr_hook::ui::Page;

use super::Cycled;
use crate::known::{Name, field, pane};
use crate::layouts::edit_layout;
use crate::paths::COMMON_UI;

/// How a page's arrows sit: how far from the slot's middle, and their size,
/// in the layout's units (a 3840 by 2160 screen).
struct Look {
    layout: &'static Name,
    away: f32,
    size: f32,
}

/// The cells of a page touch, so an arrow sits across its slot's edge, half
/// over the next cell, as the Quick Swap wheel's do.
fn look(page: Page) -> Look {
    match page {
        Page::Items => Look {
            layout: pane::PA_ITEM_MENU_00,
            away: 170.0,
            size: 160.0,
        },
        Page::Equipment => Look {
            layout: pane::PA_EQUIPMENT_MENU_00,
            away: 220.0,
            size: 220.0,
        },
    }
}

/// The arrows of each of `cycled`'s slots, on their pages' layouts. `table`
/// is the pause menu's, its rows split.
pub(super) fn write(builder: &mut ModBuilder, cycled: &Cycled, table: &Byml) -> Result<()> {
    if cycled.is_empty() {
        return Ok(());
    }
    let mut archive = builder.read(COMMON_UI)?;
    for page in Page::ALL {
        let buttons = buttons(cycled, page, table)?;
        if !buttons.is_empty() {
            let file = format!("{}.buil", look(page).layout.get());
            archive = edit_layout(&archive, &file, |layout| add(layout, page, &buttons))?;
        }
    }
    builder.write(COMMON_UI, &archive)
}

/// The layout part each of `cycled`'s slots on `page` is drawn in, in the
/// slots' order.
fn buttons(cycled: &Cycled, page: Page, table: &Byml) -> Result<Vec<String>> {
    let slots = cycled.slots.iter().filter(|s| s.page == page);
    slots
        .map(|slot| {
            let row = (table.look(slot.list))
                .and_then(|l| l.as_array().ok())
                .and_then(|l| l.get(usize::from(cycled.cell(slot))));
            let button = row.and_then(|r| r.text(field::BTN_NAME));
            Ok(button.context("the slot's button")?.to_owned())
        })
        .collect()
}

/// `layout`, `page`'s, with the arrows of the slots drawn in `buttons`.
fn add(layout: &[u8], page: Page, buttons: &[String]) -> Result<Vec<u8>> {
    let clear = (palette(layout)?.iter())
        .position(|c| c.rgba == [0.0; 4])
        .context("a palette with no clear color")? as u32;
    let mut tree = Tree::parse(layout)?;
    let look = look(page);
    let mut n = 0;
    for button in buttons {
        let [x, y] = pane_at(&tree, button)?;
        for (away, flip) in [(-look.away, false), (look.away, true)] {
            for source in [pane::P_ARROW_SH_00, pane::P_ARROW_00] {
                add_picture(
                    &mut tree,
                    &NewPicture {
                        source: source.get(),
                        name: &format!("ZnxArrow{n:02}"),
                        at: [x + away, y],
                        size: [look.size; 2],
                        flip,
                        color: clear,
                    },
                )?;
                n += 1;
            }
        }
    }
    Ok(tree.build())
}

#[cfg(test)]
mod tests {
    use ounce_formats::BymlDoc;
    use ounce_formats::layout::{Slot, anim_targets, key_pane, records};
    use zootr_hook::ARROWS;

    use super::*;
    use crate::game::{POUCH_TABLE, dev_dump};

    const PANES: usize = 0x20;
    const MATERIALS: usize = 0x40;
    const PICTURES: usize = 0x60;
    const PASSES: usize = 0x130;

    fn u32_at(b: &[u8], o: usize) -> usize {
        u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize
    }

    fn f32_at(b: &[u8], o: usize) -> f32 {
        f32::from_le_bytes(b[o..o + 4].try_into().unwrap())
    }

    /// Each page's layout before its slots' arrows, the feathers' cell on
    /// it, and with them, with the parts the slots are drawn in. Each test
    /// writes through a scratch folder `dir` of its own.
    fn pages(dir: &str) -> Vec<(Page, Vec<String>, Vec<u8>, Vec<u8>)> {
        let Some(romfs) = dev_dump() else {
            return vec![];
        };
        let dir = scratch::dir(dir);
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        crate::feathers::cell::write(&mut builder).unwrap();
        let before = builder.read(COMMON_UI).unwrap();
        let cycled = Cycled::every();
        super::super::write(&mut builder, &cycled).unwrap();
        let after = builder.read(COMMON_UI).unwrap();
        let table = BymlDoc::parse(&builder.read(POUCH_TABLE).unwrap()).unwrap();
        (Page::ALL.into_iter())
            .map(|page| {
                let file = format!("{}.buil", look(page).layout.get());
                let layout = |archive: &[u8]| {
                    let copy = ounce_formats::copies(archive, &file).unwrap()[0].clone();
                    archive[copy].to_vec()
                };
                let buttons = buttons(&cycled, page, &table.root).unwrap();
                (page, buttons, layout(&before), layout(&after))
            })
            .collect()
    }

    #[test]
    fn a_seed_with_no_slot_to_pick_from_keeps_the_game_s_layouts() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-menu-no-arrows");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        super::super::write(
            &mut builder,
            &Cycled {
                slots: vec![],
                opened: vec![],
            },
        )
        .unwrap();
        assert!(!builder.written().iter().any(|p| p.to_string() == COMMON_UI));
    }

    #[test]
    fn a_slot_s_arrows_are_the_page_s_last_panes_on_its_two_sides() {
        for (page, buttons, before, after) in pages("zootr-arrows-sides") {
            let tree = Tree::parse(&after).unwrap();
            assert!(tree.build() == after, "{page:?} reads back");
            let old = records(&before, PANES).unwrap();
            let new = records(&after, PANES).unwrap();
            let added = buttons.len() * usize::from(ARROWS);
            assert_eq!(new.len(), old.len() + added);
            let names = |of: &[(String, usize)]| -> Vec<String> {
                of.iter().map(|(n, _)| n.clone()).collect()
            };
            assert_eq!(names(&new)[..old.len()], names(&old), "no pane moves");
            assert_eq!(u32_at(&after[new[0].1..], 0x34), new.len(), "the root");
            for (button, four) in buttons.iter().zip(new[old.len()..].chunks(4)) {
                let [x, y] = pane_at(&tree, button).unwrap();
                let at = |i: usize| {
                    let b = &after[four[i].1..];
                    [f32_at(b, 0x1c), f32_at(b, 0x20)]
                };
                let away = look(page).away;
                assert_eq!([at(0), at(1)], [[x - away, y]; 2], "{button}");
                assert_eq!([at(2), at(3)], [[x + away, y]; 2], "{button}");
            }
        }
    }

    #[test]
    fn an_arrow_is_clear_and_its_own_and_the_right_ones_are_turned() {
        for (page, buttons, before, after) in pages("zootr-arrows-clear") {
            let tree = Tree::parse(&after).unwrap();
            let (panes, materials) = (tree.dict(PANES).unwrap(), tree.dict(MATERIALS).unwrap());
            let pictures = tree.dict(PICTURES).unwrap();
            let Slot::Obj(passes) = tree.slot(0, PASSES) else {
                panic!("no passes")
            };
            let clear = palette(&after).unwrap();
            let first = panes.len() - buttons.len() * usize::from(ARROWS);
            let mut seen = vec![];
            for (i, arrow) in panes[first..].iter().enumerate() {
                let pane = tree.buf(arrow.obj).unwrap();
                let (material, picture) = (u32_at(pane, 0x3c) & 0xffff, u32_at(pane, 0x40) >> 16);
                let record = tree.buf(pictures[picture].obj).unwrap();
                assert_eq!(u32_at(record, 0x10), material);
                let colors = tree.buf(materials[material].obj).unwrap();
                for color in [0x28, 0x2c] {
                    assert_eq!(clear[u32_at(colors, color)].rgba, [0.0; 4]);
                }
                let pass = u32_at(colors, 0x14);
                let Slot::Obj(pass_obj) = tree.items(passes)[pass] else {
                    panic!("no pass")
                };
                let Slot::Obj(corners) = tree.slot(pass_obj, 0x30) else {
                    panic!("no corners")
                };
                let Slot::Obj(corners) = tree.items(corners)[0] else {
                    panic!("no corners")
                };
                let left = f32_at(tree.buf(corners).unwrap(), 0);
                let right = usize::from(ARROWS) / 2 <= i % usize::from(ARROWS);
                assert_eq!(left, f32::from(right), "{page:?} {i}");
                seen.push((material, pass));
            }
            seen.dedup();
            assert_eq!(seen.len(), panes.len() - first, "each has its own");
            let words = |l: &[u8]| ounce_formats::layout::words(l, 0x208).unwrap().len();
            assert_eq!(words(&after), words(&before) + seen.len());
        }
    }

    #[test]
    fn every_animation_drives_the_pane_it_did() {
        for (page, _, before, after) in pages("zootr-arrows-anims") {
            let driven = |l: &[u8]| -> Vec<usize> {
                let tree = Tree::parse(l).unwrap();
                (anim_targets(&tree).unwrap().iter())
                    .map(|&(_, k)| key_pane(&tree.pool[k]))
                    .collect()
            };
            assert_eq!(driven(&after), driven(&before), "{page:?}");
        }
    }
}
