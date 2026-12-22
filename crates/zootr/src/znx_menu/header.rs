//! The − pause menu header with a fourth tab: the layout half (the hook
//! draws the fourth slot and names it). The − header takes the + header's
//! tab positions and four-tab highlight shapes, and shows its last tab.

use anyhow::{Context, Result, ensure};
use ounce_formats::layout::{Slot, Tree, key_pane};
use ounce_formats::replace_every;
use ounce_romfs::ModBuilder;

use crate::colors::files::COMMON_UI;
use crate::known::{field, menu};

/// The root's dictionaries.
const PANES: usize = 0x20;
const MATERIALS: usize = 0x40;
const PARTS: usize = 0xc0;
const ANIMS: usize = 0x140;
/// A part's layout name, state frames and own pane.
const PART_LAYOUT: usize = 0;
const PART_FRAMES: usize = 0x28;
const PART_PANE: usize = 0x40;
/// A state frame's value.
const FRAME: usize = 8;
/// An animation's data and length; the data's length, targets, curves
/// and constants.
const ANIM_DATA: usize = 0;
const ANIM_LENGTH: usize = 0x28;
const DATA_LENGTH: usize = 0x5c;
const TARGETS: usize = 8;
const CURVES: usize = 0x18;
const CONSTANTS: usize = 0x38;
/// A target's curve and constant (u16, none: 0xffff) and property.
const TARGET_CURVE: usize = 8;
const TARGET_CONST: usize = 0xa;
const TARGET_PROP: usize = 0xe;
/// A curve's key frames and values, and the frames' end.
const CURVE_FRAMES: usize = 0;
const CURVE_VALUES: usize = 8;
const CURVE_END: usize = 4;
/// A curve's values span: its last value less its first.
const VALUES_SPAN: usize = 0;
const KEYS: usize = 8;
/// A material's texture maps, and a map's texture names.
const TEX_MAPS: usize = 0;
const TEXTURES: usize = 0;

/// `PlusToMinus`'s constants: the − header's x for tabs 0 to 2, tab 3's
/// visibility, then the rest. Four tabs take the + header's x (tab 3
/// keeps its own) and show tab 3.
const MINUS_CONSTANTS: [f32; 9] = [1.0, -520.0, 0.0, 520.0, 0.0, 1.0, 1.0, 1.0, 1.0];
const FOUR_TABS: [f32; 4] = [-690.0, -230.0, 230.0, 1.0];
/// What constants 1 to 4 drive in each tab's pane: group and property
/// (x for tabs 0 to 2, visibility for tab 3).
const TAB_X: (u8, u16) = (1, 0xe);
const TAB_SHOWN: (u8, u16) = (2, 0);

/// `MinusMenuHeaderState` on the − background: its group, length, frames
/// and (value, slope) keys, before and after. Shapes 0 to 3 like the +
/// one's.
const STATE_GROUP: u8 = 28;
const STATE_LENGTH: [u32; 2] = [2, 3];
const STATE_SPAN: [f32; 2] = [2.0, 3.0];
const STATE_FRAMES: [[f32; 5]; 2] = [[0.0, 1.0, 1.0, 2.0, 2.0], [0.0, 1.0, 2.0, 3.0, 3.0]];
const STATE_VALUES: [[f32; 10]; 2] = [
    [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 2.0, 0.0],
    [0.0, 0.0, 1.0, 0.0, 2.0, 0.0, 3.0, 0.0, 3.0, 0.0],
];
/// Tab 3's state frames: its − shape becomes its + one, the last.
const TAB3_MINUS_FRAME: f32 = 0.0;
const TAB3_PLUS_FRAME: f32 = 3.0;

/// A layout's edit.
type Edit = fn(&[u8]) -> Result<Vec<u8>>;

/// The − header with a fourth tab: every copy of both layouts in the Common UI archive.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    let mut archive = builder.read(COMMON_UI)?;
    let edits: [(&str, Edit); 2] = [
        (field::MENU_OVERLAY_00.get(), overlay),
        (menu::CATEGORY_LAYOUT.get(), category),
    ];
    for (name, edit) in edits {
        let file = format!("{name}.buil");
        let copies = ounce_formats::copies(&archive, &file)?;
        let first = &archive[copies[0].clone()];
        ensure!(
            copies.iter().all(|c| archive[c.clone()] == *first),
            "the copies of {file} differ"
        );
        let layout = edit(first).with_context(|| format!("editing {file}"))?;
        archive = replace_every(&archive, &file, &layout)?;
    }
    builder.write(COMMON_UI, &archive)
}

/// The header: `PlusToMinus` ends on four tabs, tab 3 shown, and tab 3's
/// − shape is the last.
fn overlay(layout: &[u8]) -> Result<Vec<u8>> {
    let mut tree = Tree::parse(layout)?;
    let tabs = tabs(&tree)?;
    let data = obj(tree.slot(named(&tree, ANIMS, menu::PLUS_TO_MINUS.get())?, ANIM_DATA))?;
    let targets: Vec<usize> = (tree.items(obj(tree.slot(data, TARGETS))?).iter())
        .map(|&s| obj(s))
        .collect::<Result<_>>()?;
    for (i, &(_, pane)) in tabs.iter().enumerate() {
        let (group, prop) = if i < 3 { TAB_X } else { TAB_SHOWN };
        let mut driven = vec![];
        for &t in &targets {
            if u16_at(tree.buf(t)?, TARGET_CONST)? as usize == i + 1 {
                driven.push(target(&tree, t)?);
            }
        }
        ensure!(
            driven == [(pane, group, prop)],
            "constant {} drives {driven:?}, not tab {i}",
            i + 1
        );
    }
    let constants = tree.buf_mut(obj(tree.slot(data, CONSTANTS))?)?;
    ensure!(
        f32s(constants, 0, 9)? == MINUS_CONSTANTS,
        "the − header's constants changed"
    );
    put_f32s(constants, 4, &FOUR_TABS);

    let frames = obj(tree.slot(tabs[3].0, PART_FRAMES))?;
    let frame = |tree: &Tree, name: &str| -> Result<usize> {
        for &s in tree.items(frames) {
            let f = obj(s)?;
            if let Slot::Pool(p) = tree.slot(f, 0)
                && tree.text(p) == name
            {
                return Ok(f);
            }
        }
        anyhow::bail!("tab 3 has no {name} frame")
    };
    let minus = frame(&tree, menu::MINUS_HEADER_STATE.get())?;
    let plus = frame(&tree, menu::PLUS_HEADER_STATE.get())?;
    ensure!(
        f32s(tree.buf(minus)?, FRAME, 1)? == [TAB3_MINUS_FRAME]
            && f32s(tree.buf(plus)?, FRAME, 1)? == [TAB3_PLUS_FRAME],
        "tab 3's state frames changed"
    );
    put_f32s(tree.buf_mut(minus)?, FRAME, &[TAB3_PLUS_FRAME]);
    Ok(tree.build())
}

/// The header's tabs: each part of the tab layout, with its own pane.
fn tabs(tree: &Tree) -> Result<Vec<(usize, usize)>> {
    let mut out = vec![];
    for part in tree.dict(PARTS)?.iter().map(|n| n.obj) {
        if let Slot::Pool(p) = tree.slot(part, PART_LAYOUT)
            && tree.text(p) == menu::CATEGORY_LAYOUT.get()
        {
            out.push((part, u32_at(tree.buf(part)?, PART_PANE)? as usize));
        }
    }
    ensure!(out.len() == 4, "the header has {} tabs, not 4", out.len());
    Ok(out)
}

/// The tab: the − background takes the + one's texture list, and its
/// state animation runs through the four shapes.
fn category(layout: &[u8]) -> Result<Vec<u8>> {
    let mut tree = Tree::parse(layout)?;
    let minus = tex_map(&tree, menu::MINUS_TAB_BG.get())?;
    let plus = tex_map(&tree, menu::PLUS_TAB_BG.get())?;
    let textures = |map: usize| -> Result<Vec<String>> {
        let list = obj(tree.slot(map, TEXTURES))?;
        Ok((tree.items(list).iter())
            .map(|s| match s {
                Slot::Pool(p) => tree.text(*p).to_owned(),
                _ => String::new(),
            })
            .collect())
    };
    let (old, new) = (textures(minus)?, textures(plus)?);
    ensure!(
        old.len() == 3 && old[0] == menu::HEADER_SELECT_04.get(),
        "the − background's textures changed: {old:?}"
    );
    ensure!(
        new.len() == 4 && new[0] == menu::HEADER_SELECT_00.get(),
        "the + background's textures changed: {new:?}"
    );
    let list = tree.copy(obj(tree.slot(plus, TEXTURES))?);
    tree.set_slot(minus, TEXTURES, Slot::Obj(list))?;

    let anim = named(&tree, ANIMS, menu::MINUS_HEADER_STATE.get())?;
    let data = obj(tree.slot(anim, ANIM_DATA))?;
    let pane = (tree.dict(PANES)?.iter())
        .position(|n| tree.text(n.name) == menu::MINUS_TAB_BG.get())
        .context("no − background pane")?;
    let targets = tree.items(obj(tree.slot(data, TARGETS))?).to_vec();
    let curves = tree.items(obj(tree.slot(data, CURVES))?).to_vec();
    ensure!(
        targets.len() == 1 && curves.len() == 1,
        "the − state animation changed"
    );
    let t = obj(targets[0])?;
    let (driven, group, _) = target(&tree, t)?;
    ensure!(
        (driven, group, u16_at(tree.buf(t)?, TARGET_CURVE)?) == (pane, STATE_GROUP, 0),
        "the − state animation drives another pane"
    );
    let curve = obj(curves[0])?;
    let frames = obj(tree.slot(curve, CURVE_FRAMES))?;
    let frame_keys = obj(tree.slot(frames, KEYS))?;
    let values = obj(tree.slot(curve, CURVE_VALUES))?;
    let value_keys = obj(tree.slot(values, KEYS))?;
    let [old, new] = STATE_LENGTH;
    ensure!(
        u32_at(tree.buf(anim)?, ANIM_LENGTH)? == old
            && u32_at(tree.buf(data)?, DATA_LENGTH)? == old
            && f32s(tree.buf(frames)?, CURVE_END, 1)? == [old as f32]
            && f32s(tree.buf(values)?, VALUES_SPAN, 1)? == [STATE_SPAN[0]]
            && f32s(tree.buf(frame_keys)?, 0, 5)? == STATE_FRAMES[0]
            && f32s(tree.buf(value_keys)?, 0, 10)? == STATE_VALUES[0],
        "the − state animation changed"
    );
    put_u32(tree.buf_mut(anim)?, ANIM_LENGTH, new);
    put_u32(tree.buf_mut(data)?, DATA_LENGTH, new);
    put_f32s(tree.buf_mut(frames)?, CURVE_END, &[new as f32]);
    put_f32s(tree.buf_mut(values)?, VALUES_SPAN, &[STATE_SPAN[1]]);
    put_f32s(tree.buf_mut(frame_keys)?, 0, &STATE_FRAMES[1]);
    put_f32s(tree.buf_mut(value_keys)?, 0, &STATE_VALUES[1]);
    Ok(tree.build())
}

/// Material `name`'s one texture map.
fn tex_map(tree: &Tree, name: &str) -> Result<usize> {
    let maps = tree.items(obj(tree.slot(named(tree, MATERIALS, name)?, TEX_MAPS))?);
    ensure!(maps.len() == 1, "{name} has {} texture maps", maps.len());
    obj(maps[0])
}

/// An animation target's pane, group and property.
fn target(tree: &Tree, t: usize) -> Result<(usize, u8, u16)> {
    let Slot::Pool(key) = tree.slot(t, 0) else {
        anyhow::bail!("an animation target without a key")
    };
    let key = &tree.pool[key];
    Ok((key_pane(key), key[3], u16_at(tree.buf(t)?, TARGET_PROP)?))
}

/// The object named `name` in the root's dictionary at `slot`.
fn named(tree: &Tree, slot: usize, name: &str) -> Result<usize> {
    (tree.dict(slot)?.iter())
        .find(|n| tree.text(n.name) == name)
        .map(|n| n.obj)
        .with_context(|| format!("no {name} in the layout"))
}

fn obj(slot: Slot) -> Result<usize> {
    match slot {
        Slot::Obj(id) => Ok(id),
        _ => anyhow::bail!("an empty pointer where an object was"),
    }
}

fn bytes<const N: usize>(buf: &[u8], at: usize) -> Result<[u8; N]> {
    Ok((buf.get(at..at + N).context("a field past its object")?).try_into()?)
}

fn u16_at(buf: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(bytes(buf, at)?))
}

fn u32_at(buf: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(bytes(buf, at)?))
}

fn put_u32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn f32s(buf: &[u8], at: usize, n: usize) -> Result<Vec<f32>> {
    (0..n)
        .map(|i| Ok(f32::from_le_bytes(bytes(buf, at + 4 * i)?)))
        .collect()
}

fn put_f32s(buf: &mut [u8], at: usize, values: &[f32]) {
    for (i, v) in values.iter().enumerate() {
        buf[at + 4 * i..at + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use ounce_formats::copies;

    use super::*;
    use crate::game::dev_dump;

    /// Each layout's first copy in the game's Common UI archive.
    fn vanilla() -> Option<[Vec<u8>; 2]> {
        let archive = dev_dump()?.read(COMMON_UI).unwrap();
        let first = |name: &str| {
            let file = format!("{name}.buil");
            archive[copies(&archive, &file).unwrap()[0].clone()].to_vec()
        };
        Some([
            first(field::MENU_OVERLAY_00.get()),
            first(menu::CATEGORY_LAYOUT.get()),
        ])
    }

    #[test]
    fn the_unedited_layouts_write_back_byte_for_byte() {
        let Some(layouts) = vanilla() else { return };
        for layout in layouts {
            assert!(Tree::parse(&layout).unwrap().build() == layout);
        }
    }

    #[test]
    fn the_header_ends_on_four_tabs_with_tab_3_shown() {
        let Some([layout, _]) = vanilla() else { return };
        let built = overlay(&layout).unwrap();
        let tree = Tree::parse(&built).unwrap();
        assert!(tree.build() == built);
        let anim = named(&tree, ANIMS, menu::PLUS_TO_MINUS.get()).unwrap();
        let data = obj(tree.slot(anim, ANIM_DATA)).unwrap();
        let constants = obj(tree.slot(data, CONSTANTS)).unwrap();
        assert_eq!(
            f32s(tree.buf(constants).unwrap(), 0, 9).unwrap(),
            [1.0, -690.0, -230.0, 230.0, 1.0, 1.0, 1.0, 1.0, 1.0]
        );
        let tab3 = tabs(&tree).unwrap()[3].0;
        let frames = tree.items(obj(tree.slot(tab3, PART_FRAMES)).unwrap());
        let frame = |i: usize| f32s(tree.buf(obj(frames[i]).unwrap()).unwrap(), FRAME, 1).unwrap();
        assert_eq!([frame(0), frame(1)], [[3.0], [3.0]]);
        // In place: four constants and one frame, nothing else.
        assert_eq!(built.len(), layout.len());
        let changed = (built.chunks(4).zip(layout.chunks(4)))
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(changed, 5);
        // A second edit finds the vanilla values gone.
        assert!(overlay(&built).is_err());
    }

    #[test]
    fn the_tab_s_minus_background_takes_its_own_four_shapes() {
        let Some([_, layout]) = vanilla() else { return };
        let built = category(&layout).unwrap();
        let tree = Tree::parse(&built).unwrap();
        assert!(tree.build() == built);
        let minus = tex_map(&tree, menu::MINUS_TAB_BG.get()).unwrap();
        let plus = tex_map(&tree, menu::PLUS_TAB_BG.get()).unwrap();
        let (a, b) = (tree.slot(minus, TEXTURES), tree.slot(plus, TEXTURES));
        assert_ne!(a, b);
        let names = |s: Slot| -> Vec<String> {
            (tree.items(obj(s).unwrap()).iter())
                .map(|s| match s {
                    Slot::Pool(p) => tree.text(*p).to_owned(),
                    _ => panic!("an empty texture"),
                })
                .collect()
        };
        assert_eq!(names(a).len(), 4);
        assert_eq!(names(a), names(b));
        assert_eq!(names(a)[0], menu::HEADER_SELECT_00.get());

        let anim = named(&tree, ANIMS, menu::MINUS_HEADER_STATE.get()).unwrap();
        let data = obj(tree.slot(anim, ANIM_DATA)).unwrap();
        let curve = obj(tree.items(obj(tree.slot(data, CURVES)).unwrap())[0]).unwrap();
        let frames = obj(tree.slot(curve, CURVE_FRAMES)).unwrap();
        let values = obj(tree.slot(curve, CURVE_VALUES)).unwrap();
        let keys = |id: usize, n: usize| {
            f32s(tree.buf(obj(tree.slot(id, KEYS)).unwrap()).unwrap(), 0, n).unwrap()
        };
        assert_eq!(u32_at(tree.buf(anim).unwrap(), ANIM_LENGTH).unwrap(), 3);
        assert_eq!(u32_at(tree.buf(data).unwrap(), DATA_LENGTH).unwrap(), 3);
        assert_eq!(
            f32s(tree.buf(frames).unwrap(), CURVE_END, 1).unwrap(),
            [3.0]
        );
        assert_eq!(keys(frames, 5), [0.0, 1.0, 2.0, 3.0, 3.0]);
        assert_eq!(
            f32s(tree.buf(values).unwrap(), VALUES_SPAN, 1).unwrap(),
            [3.0]
        );
        assert_eq!(
            keys(values, 10),
            [0.0, 0.0, 1.0, 0.0, 2.0, 0.0, 3.0, 0.0, 3.0, 0.0]
        );
        assert!(category(&built).is_err());
    }

    #[test]
    fn every_copy_of_both_layouts_is_written() {
        let Some(romfs) = dev_dump() else { return };
        let Some([header, tab]) = vanilla() else {
            return;
        };
        let dir = scratch::dir("zootr-znx-header");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&mut builder).unwrap();
        let archive = builder.read(COMMON_UI).unwrap();
        for (name, want) in [
            (field::MENU_OVERLAY_00.get(), overlay(&header).unwrap()),
            (menu::CATEGORY_LAYOUT.get(), category(&tab).unwrap()),
        ] {
            let all = copies(&archive, &format!("{name}.buil")).unwrap();
            assert_eq!(all.len(), 4);
            assert!(all.iter().all(|c| archive[c.clone()] == want), "{name}");
        }
    }
}
