//! Edits to a layout's tree: a new part, text box or picture copied from
//! another, and a pane moved.
//!
//! Panes are in pre-order: each record names its parent (+0x28) and the
//! end of its subtree (+0x34, exclusive), by index. A new pane goes in
//! as its parent's last child, so the panes after it and the ends that
//! span it move up by one. Each type's dictionary (parts, pictures, ...)
//! is in pane order, and a pane's +0x40 indexes its type's dictionary in
//! its high half.

use anyhow::{Context, Result, bail, ensure};

use super::schema::{ANIMS, CAPTURES, LISTS, MATERIALS, PANES, PARTS, PASSES, PICTURES, TEXTS};
use super::tree::{Named, Obj, Slot, Tree};
use crate::reader::Reader;

/// A pane record's fields.
const TRANSLATE: usize = 0x1c;
const PARENT: usize = 0x28;
const END: usize = 0x34;
const TYPED: usize = 0x40;
/// A pane's size, and its material (the low half; a text record names
/// it again).
const SIZE: usize = 0x2c;
const PANE_MATERIAL: usize = 0x3c;
const TEXT_MATERIAL: usize = 0x88;
/// The root's word per material (all zero in the game's layouts) and
/// their count, which the root keeps beside its pointer.
const MATERIAL_WORDS: usize = 0x208;
const MATERIAL_WORD_COUNT: usize = 0x210;
/// A material's first draw pass, and how many a text box's and a plain
/// picture's have.
const FIRST_PASS: usize = 0x14;
const TEXT_PASSES: usize = 5;
const PICTURE_PASSES: usize = 1;
/// A material's white and black palette indices, a picture record's
/// material, and a pass's texture corners: (u, v) for the top left, top
/// right, bottom left and bottom right.
const WHITE: usize = super::WHITE;
const BLACK: usize = 0x2c;
const PICTURE_MATERIAL: usize = 0x10;
const PASS_CORNERS: usize = 0x30;
/// A text record's key (`@NAME`: the code fills it; empty: the message
/// file's line named by its pane's path does), where its text sits in its
/// box, and its own pane index.
const TEXT_KEY: usize = 0x18;
const TEXT_PLACE: usize = 0x70;
const TEXT_PANE: usize = 0x8c;
/// A part record's own pane index, and its property and extra arrays.
const OWN_PANE: usize = 0x40;
const PROPS: usize = 0x18;
const EXTRA: usize = 0x38;

fn set_u32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// Where `name` is in the root's dictionary at `slot`.
fn find(tree: &Tree, slot: usize, name: &str) -> Result<usize> {
    tree.dict(slot)?
        .iter()
        .position(|n| tree.text(n.name) == name)
        .with_context(|| format!("no {name} in the layout"))
}

/// Move pane `name` to `at` (x, y; y up), relative to its parent.
pub fn move_pane(tree: &mut Tree, name: &str, at: [f32; 2]) -> Result<()> {
    let pane = tree.dict(PANES)?[find(tree, PANES, name)?].obj;
    place(tree.buf_mut(pane)?, at);
    Ok(())
}

/// Where pane `name` is in the root (x, y; y up): its place in its parent
/// and each parent's in its own. No parent is turned or scaled in the
/// layouts this is for.
pub fn pane_at(tree: &Tree, name: &str) -> Result<[f32; 2]> {
    let panes = tree.dict(PANES)?;
    let mut at = [0.0; 2];
    let mut next = find(tree, PANES, name)?;
    while next != 0 {
        let r = Reader(tree.buf(panes[next].obj)?);
        let [x, y] = r.f32s(TRANSLATE)?;
        at = [at[0] + x, at[1] + y];
        let up = r.offset(PARENT)?;
        ensure!(up < next, "a pane before its parent");
        next = up;
    }
    Ok(at)
}

fn place(buf: &mut [u8], at: [f32; 2]) {
    buf[TRANSLATE..TRANSLATE + 4].copy_from_slice(&at[0].to_le_bytes());
    buf[TRANSLATE + 4..TRANSLATE + 8].copy_from_slice(&at[1].to_le_bytes());
}

/// A copy of pane `source`'s record, not yet in the dictionary: pane
/// `index`, a child of pane `parent`, at `at` in it, the `typed`th of its
/// type.
fn copy_pane(
    tree: &mut Tree,
    source: &str,
    parent: usize,
    index: usize,
    typed: usize,
    at: [f32; 2],
) -> Result<usize> {
    let from = tree.dict(PANES)?[find(tree, PANES, source)?].obj;
    let pane = tree.copy(from);
    let typed = Reader(tree.buf(from)?).u32(TYPED)? & 0xffff | (typed as u32) << 16;
    let buf = tree.buf_mut(pane)?;
    set_u32(buf, PARENT, parent as u32);
    set_u32(buf, END, index as u32 + 1);
    set_u32(buf, TYPED, typed);
    place(buf, at);
    Ok(pane)
}

/// Add part `name`, a copy of part `source` (its record and all it
/// owns), as the last child of pane `parent`, at `at` in it.
///
/// Refused where the copy would need more than renumbering panes and
/// animation keys: a source with properties or extras (they name panes),
/// and a layout with texts, captures, slide lists or animation events,
/// or a part on a pane the insert moves.
pub fn add_part(
    tree: &mut Tree,
    source: &str,
    name: &str,
    parent: &str,
    at: [f32; 2],
) -> Result<()> {
    ensure!(find(tree, PANES, name).is_err(), "{name} is already a pane");
    let parent = find(tree, PANES, parent)?;
    let panes: Vec<usize> = tree.dict(PANES)?.iter().map(|n| n.obj).collect();
    let index = Reader(tree.buf(panes[parent])?).offset(END)?;
    for slot in [TEXTS, CAPTURES, LISTS] {
        ensure!(
            tree.dict(slot)?.is_empty(),
            "renumbering a layout's texts, captures or lists isn't supported"
        );
    }
    renumber_anims(tree, index)?;
    let parts: Vec<usize> = tree.dict(PARTS)?.iter().map(|n| n.obj).collect();
    for &part in &parts {
        let own = Reader(tree.buf(part)?).offset(OWN_PANE)?;
        ensure!(
            own < index,
            "a part's pane would move: renumbering parts isn't supported"
        );
    }

    let from = tree.dict(PARTS)?[find(tree, PARTS, source)?].obj;
    for slot in [PROPS, EXTRA] {
        ensure!(
            owned(tree, from, slot)?.is_empty(),
            "{source} has properties or extras naming panes"
        );
    }
    let part = tree.copy(from);
    set_u32(tree.buf_mut(part)?, OWN_PANE, index as u32);

    let pane = copy_pane(tree, source, parent, index, parts.len(), at)?;

    // The panes after the insert move up, and so does every end that
    // spans it: the parent's and its ancestors'.
    for (i, &p) in panes.iter().enumerate() {
        let buf = tree.buf_mut(p)?;
        let end = Reader(buf).offset(END)?;
        if i >= index {
            let up = Reader(buf).offset(PARENT)?;
            if up >= index && up != u32::MAX as usize {
                set_u32(buf, PARENT, up as u32 + 1);
            }
            set_u32(buf, END, end as u32 + 1);
        } else if i <= parent && end > parent {
            set_u32(buf, END, end as u32 + 1);
        }
    }

    let name = tree.intern(name);
    tree.dict_mut(PANES)?.insert(
        index,
        Named {
            name,
            obj: pane,
            hash: None,
        },
    );
    tree.dict_mut(PARTS)?.push(Named {
        name,
        obj: part,
        hash: None,
    });
    Ok(())
}

/// Where a text sits across its box, as text records keep it (read from
/// the game's layouts: choices 0, titles and captions 1, item counts 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Left = 0,
    Centre = 1,
    Right = 2,
}

/// A text box to add: a copy of text pane `source` named `name`, at `at`
/// in the root (x, y; y up), `size` big, its text at `place` in it and
/// its key `key`.
pub struct NewText<'a> {
    pub source: &'a str,
    pub name: &'a str,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub place: Place,
    pub key: &'a str,
}

/// Add `text` as the root's last child, so last of all panes.
pub fn add_text(tree: &mut Tree, text: &NewText) -> Result<()> {
    let from = tree.dict(TEXTS)?[find(tree, TEXTS, text.source)?].obj;
    let record = tree.copy(from);
    let source = Reader(tree.buf(record)?).offset(TEXT_MATERIAL)?;
    let material = copy_material(tree, source, TEXT_PASSES)?;
    let key = tree.intern(text.key);
    tree.set_slot(record, TEXT_KEY, Slot::Pool(key))?;
    let index = tree.dict(PANES)?.len();
    let buf = tree.buf_mut(record)?;
    set_u32(buf, TEXT_PLACE, text.place as u32);
    set_u32(buf, TEXT_PANE, index as u32);
    set_u32(buf, TEXT_MATERIAL, material.obj_index as u32);
    let new = Last {
        source: text.source,
        name: text.name,
        at: text.at,
        size: text.size,
        kind: TEXTS,
        record,
        material,
    };
    add_last(tree, new)
}

/// A picture to add: a copy of picture pane `source`, one plain texture,
/// named `name`, at `at` in the root (x, y; y up) and `size` big. `flip`
/// turns its texture left to right. `color` is the palette entry it takes
/// whole, white and black.
pub struct NewPicture<'a> {
    pub source: &'a str,
    pub name: &'a str,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub flip: bool,
    pub color: u32,
}

/// Add `picture` as the root's last child, so last of all panes.
pub fn add_picture(tree: &mut Tree, picture: &NewPicture) -> Result<()> {
    let from = tree.dict(PICTURES)?[find(tree, PICTURES, picture.source)?].obj;
    let record = tree.copy(from);
    let source = Reader(tree.buf(record)?).offset(PICTURE_MATERIAL)?;
    let material = copy_material(tree, source, PICTURE_PASSES)?;
    set_u32(
        tree.buf_mut(record)?,
        PICTURE_MATERIAL,
        material.obj_index as u32,
    );
    let buf = tree.buf_mut(material.obj)?;
    set_u32(buf, WHITE, picture.color);
    set_u32(buf, BLACK, picture.color);
    if picture.flip {
        flip(tree, material.first_pass)?;
    }
    let new = Last {
        source: picture.source,
        name: picture.name,
        at: picture.at,
        size: picture.size,
        kind: PICTURES,
        record,
        material,
    };
    add_last(tree, new)
}

/// Turn the textures of the root's pass `pass` left to right: the left
/// corners and the right ones trade places.
fn flip(tree: &mut Tree, pass: usize) -> Result<()> {
    let Slot::Obj(passes) = tree.slot(0, PASSES) else {
        bail!("a layout without passes");
    };
    let Some(&Slot::Obj(pass)) = tree.items(passes).get(pass) else {
        bail!("a picture without its pass");
    };
    let corners = owned(tree, pass, PASS_CORNERS)?;
    ensure!(!corners.is_empty(), "a picture's pass without its corners");
    for corner in corners {
        let Slot::Obj(corner) = corner else {
            bail!("a picture's pass without its corners");
        };
        let buf = tree.buf_mut(corner)?;
        ensure!(buf.len() >= 32, "a texture without its four corners");
        for row in buf[..32].as_chunks_mut::<16>().0 {
            let (left, right) = row.split_at_mut(8);
            left.swap_with_slice(right);
        }
    }
    Ok(())
}

/// A pane to add with its record of `kind` (the root's dictionary of its
/// type) and its material, neither yet in a dictionary.
struct Last<'a> {
    source: &'a str,
    name: &'a str,
    at: [f32; 2],
    size: [f32; 2],
    kind: usize,
    record: usize,
    material: NewMaterial,
}

/// Add `new` as the root's last child, so last of all panes: no pane
/// moves, and only the root's end and the new record name its index.
/// It has its own copy of the source's material and that material's
/// passes, as every pane has its own: text boxes sharing one draw where
/// one of them is.
fn add_last(tree: &mut Tree, new: Last) -> Result<()> {
    ensure!(
        find(tree, PANES, new.name).is_err(),
        "{} is already a pane",
        new.name
    );
    let panes = tree.dict(PANES)?;
    let index = panes.len();
    let root = panes.first().context("a layout without panes")?.obj;
    ensure!(
        Reader(tree.buf(root)?).offset(END)? == index,
        "the root doesn't end the panes"
    );
    let typed = tree.dict(new.kind)?.len();
    let pane = copy_pane(tree, new.source, 0, index, typed, new.at)?;
    let buf = tree.buf_mut(pane)?;
    let kept = Reader(buf).u32(PANE_MATERIAL)? & !0xffff;
    set_u32(buf, PANE_MATERIAL, kept | new.material.obj_index as u32);
    buf[SIZE..SIZE + 4].copy_from_slice(&new.size[0].to_le_bytes());
    buf[SIZE + 4..SIZE + 8].copy_from_slice(&new.size[1].to_le_bytes());
    set_u32(tree.buf_mut(root)?, END, index as u32 + 1);

    let name = tree.intern(new.name);
    let named = |obj| Named {
        name,
        obj,
        hash: None,
    };
    tree.dict_mut(PANES)?.push(named(pane));
    tree.dict_mut(new.kind)?.push(named(new.record));
    tree.dict_mut(MATERIALS)?.push(named(new.material.obj));
    Ok(())
}

/// A material's copy, not yet in the dictionary: its object, the index it
/// will have and its first pass.
struct NewMaterial {
    obj: usize,
    obj_index: usize,
    first_pass: usize,
}

/// A copy of material `source`, its `count` passes copied to the end of
/// the root's passes.
fn copy_material(tree: &mut Tree, source: usize, count: usize) -> Result<NewMaterial> {
    let materials = tree.dict(MATERIALS)?;
    let obj_index = materials.len();
    let from = materials
        .get(source)
        .context("a pane without its material")?
        .obj;
    let first = Reader(tree.buf(from)?).offset(FIRST_PASS)?;
    let Slot::Obj(passes) = tree.slot(0, PASSES) else {
        bail!("a layout without passes");
    };
    let copied: Vec<Slot> = (tree.items(passes).get(first..first + count))
        .context("a material without its passes")?
        .to_vec();
    let copied: Vec<Slot> = copied
        .into_iter()
        .map(|p| match p {
            Slot::Obj(o) => Slot::Obj(tree.copy(o)),
            other => other,
        })
        .collect();
    let first_pass = tree.items(passes).len();
    tree.items_mut(passes)?.extend(copied);
    let obj = tree.copy(from);
    set_u32(tree.buf_mut(obj)?, FIRST_PASS, first_pass as u32);
    // The material's word: the game reads one per material, by the count.
    let Slot::Obj(words) = tree.slot(0, MATERIAL_WORDS) else {
        bail!("a layout without its material words");
    };
    let root = tree.buf_mut(0)?;
    ensure!(
        Reader(root).offset(MATERIAL_WORD_COUNT)? == obj_index,
        "the material words don't count the materials"
    );
    set_u32(root, MATERIAL_WORD_COUNT, obj_index as u32 + 1);
    tree.buf_mut(words)?.extend([0; 4]);
    Ok(NewMaterial {
        obj,
        obj_index,
        first_pass,
    })
}

/// What object `id`'s array at `slot` holds; a typed extra holds its
/// array at +0.
fn owned(tree: &Tree, id: usize, slot: usize) -> Result<Vec<Slot>> {
    let mut held = tree.slot(id, slot);
    if let Slot::Obj(x) = held
        && let Obj::Node { .. } = &tree.objs[x]
    {
        held = tree.slot(x, 0);
    }
    Ok(match held {
        Slot::Obj(arr) => tree.items(arr).to_vec(),
        _ => vec![],
    })
}

/// Animations name the panes they drive by index, in their targets'
/// keys: those at or after `index` move up by one. Events name panes
/// too, and none is renumbered.
fn renumber_anims(tree: &mut Tree, index: usize) -> Result<()> {
    for anim in tree.dict(ANIMS)?.iter().map(|n| n.obj) {
        ensure!(
            owned(tree, anim, 0x18)?.is_empty(),
            "renumbering animation events isn't supported"
        );
    }
    for (target, key) in anim_targets(tree)? {
        let mut k = tree.pool[key].clone();
        let pane = key_pane(&k);
        if pane >= index {
            set_key_pane(&mut k, pane + 1)?;
            let moved = tree.intern_bytes(k);
            tree.set_slot(target, 0, Slot::Pool(moved))?;
        }
    }
    Ok(())
}

/// Every animation target in the layout, with its key's pool entry.
pub fn anim_targets(tree: &Tree) -> Result<Vec<(usize, usize)>> {
    let mut out = vec![];
    for anim in tree.dict(ANIMS)?.iter().map(|n| n.obj) {
        let Slot::Obj(data) = tree.slot(anim, 0) else {
            continue;
        };
        for target in owned(tree, data, 8)? {
            let Slot::Obj(target) = target else {
                bail!("an empty animation target")
            };
            let Slot::Pool(key) = tree.slot(target, 0) else {
                bail!("an animation target without a key")
            };
            out.push((target, key));
        }
    }
    Ok(out)
}

/// The pane a target's key names: 9 bits, the low four in bits 3 to 6 of
/// byte 1 and the rest in bits 0 to 4 of byte 2.
pub fn key_pane(k: &[u8]) -> usize {
    ((k[1] >> 3) & 15) as usize | ((k[2] & 31) as usize) << 4
}

fn set_key_pane(k: &mut [u8], pane: usize) -> Result<()> {
    ensure!(pane < 1 << 9, "pane {pane} doesn't fit an animation key");
    k[1] = k[1] & 0x87 | ((pane & 15) as u8) << 3;
    k[2] = k[2] & !31 | (pane >> 4) as u8;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_s_pane_moves_and_its_other_bits_stay() {
        // A shipped key naming pane 20 (4 in byte 1, 1 in byte 2).
        let mut k = [0x7f, 0x27, 0x61, 0x02, 0, 0];
        assert_eq!(key_pane(&k), 20);
        set_key_pane(&mut k, 31).unwrap();
        assert_eq!(key_pane(&k), 31);
        set_key_pane(&mut k, 21).unwrap();
        assert_eq!(k, [0x7f, 0x2f, 0x61, 0x02, 0, 0]);
        assert!(set_key_pane(&mut k, 512).is_err());
    }

    #[test]
    fn a_key_s_top_bit_stays_when_its_pane_moves() {
        let mut k = [0x7f, 0xa7, 0x61, 0x02, 0, 0];
        assert_eq!(key_pane(&k), 20);
        set_key_pane(&mut k, 21).unwrap();
        assert_eq!(k, [0x7f, 0xaf, 0x61, 0x02, 0, 0]);
    }
}
