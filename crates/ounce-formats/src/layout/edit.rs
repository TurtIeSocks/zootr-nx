//! Edits to a layout's tree: a new part copied from another, and a pane
//! moved.
//!
//! Panes are in pre-order: each record names its parent (+0x28) and the
//! end of its subtree (+0x34, exclusive), by index. A new pane goes in
//! as its parent's last child, so the panes after it and the ends that
//! span it move up by one. Each type's dictionary (parts, pictures, ...)
//! is in pane order, and a pane's +0x40 indexes its type's dictionary in
//! its high half.

use anyhow::{Context, Result, bail, ensure};

use super::tree::{Named, Obj, Slot, Tree};

/// The root's dictionaries this edit reads.
const PANES: usize = 0x20;
const TEXTS: usize = 0x80;
const PARTS: usize = 0xc0;
const CAPTURES: usize = 0xe0;
const LISTS: usize = 0x100;
const ANIMS: usize = 0x140;
/// A pane record's fields.
const TRANSLATE: usize = 0x1c;
const PARENT: usize = 0x28;
const END: usize = 0x34;
const TYPED: usize = 0x40;
/// A part record's own pane index, and its property and extra arrays.
const OWN_PANE: usize = 0x40;
const PROPS: usize = 0x18;
const EXTRA: usize = 0x38;

fn u32_at(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(buf[at..at + 4].try_into().unwrap())
}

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

fn place(buf: &mut [u8], at: [f32; 2]) {
    buf[TRANSLATE..TRANSLATE + 4].copy_from_slice(&at[0].to_le_bytes());
    buf[TRANSLATE + 4..TRANSLATE + 8].copy_from_slice(&at[1].to_le_bytes());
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
    let index = u32_at(tree.buf(panes[parent])?, END) as usize;
    for slot in [TEXTS, CAPTURES, LISTS] {
        ensure!(
            tree.dict(slot)?.is_empty(),
            "renumbering a layout's texts, captures or lists isn't supported"
        );
    }
    renumber_anims(tree, index)?;
    let parts: Vec<usize> = tree.dict(PARTS)?.iter().map(|n| n.obj).collect();
    for &part in &parts {
        let own = u32_at(tree.buf(part)?, OWN_PANE) as usize;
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

    let from_pane = tree.dict(PANES)?[find(tree, PANES, source)?].obj;
    let pane = tree.copy(from_pane);
    {
        let typed = u32_at(tree.buf(from_pane)?, TYPED) & 0xffff | (parts.len() as u32) << 16;
        let buf = tree.buf_mut(pane)?;
        set_u32(buf, PARENT, parent as u32);
        set_u32(buf, END, index as u32 + 1);
        set_u32(buf, TYPED, typed);
        place(buf, at);
    }

    // The panes after the insert move up, and so does every end that
    // spans it: the parent's and its ancestors'.
    for (i, &p) in panes.iter().enumerate() {
        let buf = tree.buf_mut(p)?;
        let end = u32_at(buf, END) as usize;
        if i >= index {
            let up = u32_at(buf, PARENT) as usize;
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

/// The pane a target's key names: 9 bits, from bit 3 of byte 1.
pub fn key_pane(k: &[u8]) -> usize {
    ((k[1] >> 3) & 15) as usize | ((k[2] & 31) as usize) << 4
}

fn set_key_pane(k: &mut [u8], pane: usize) -> Result<()> {
    ensure!(pane < 1 << 9, "pane {pane} doesn't fit an animation key");
    k[1] = k[1] & 7 | ((pane & 15) as u8) << 3;
    k[2] = k[2] & !31 | (pane >> 4) as u8;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_s_pane_moves_and_its_other_bits_stay() {
        // A shipped key naming pane 20 (bits 3..7 of byte 1, 0..4 of byte 2).
        let mut k = [0x7f, 0x27, 0x61, 0x02, 0, 0];
        assert_eq!(key_pane(&k), 20);
        set_key_pane(&mut k, 31).unwrap();
        assert_eq!(key_pane(&k), 31);
        set_key_pane(&mut k, 21).unwrap();
        assert_eq!(k, [0x7f, 0x2f, 0x61, 0x02, 0, 0]);
        assert!(set_key_pane(&mut k, 512).is_err());
    }
}
