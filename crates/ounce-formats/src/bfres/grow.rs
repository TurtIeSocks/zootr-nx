//! Bones of our own, hung under a model's first.

use anyhow::{Context, Result, ensure};

use super::mesh::{FILE_SIZE, POOL_ALIGN};
use super::names::name_at;
use super::relocate::{Listed, Pool, grow_blocks, pad, put, put_floats, relist, relocate, stretch};
use super::skeleton::{
    BONE_COUNT, BONE_NAME, BONE_PARENT, BONE_ROTATION, BONE_SCALE, BONE_SIZE, BONE_TRANSLATION,
    BONES, EULER_XYZ, FLAGS, NAMES, ROTATION_MODE, read, skeleton_at,
};
use crate::dic;
use crate::reader::Reader;

/// A bone to add. Nothing is skinned to it.
#[derive(Clone, Debug, PartialEq)]
pub struct NewBone {
    pub name: String,
    /// How far it's turned about X, then Y, then Z, in radians.
    pub turn: [f32; 3],
    pub at: [f32; 3],
}

/// A bone's own number (u16), and its matrices and flags as the game's
/// bones with no skin have them: seen, turned by Euler angles, and as big
/// as its parent.
const BONE_INDEX: usize = 0x20;
const UNSKINNED: [u8; 12] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 0x01, 0x10, 0, 0x03,
];
/// A name table: 8 bytes, then 16 a node, the last 8 of them the name's
/// place.
const NODES: usize = 8;
const NODE_SIZE: usize = 16;
const NODE_NAME: usize = 8;

/// `data` with `new` under its first bone, after its own. The skeleton's
/// bones and their name table move to the end of what comes before the
/// memory pool, where there's room to be longer.
pub fn add_bones(data: &[u8], new: &[NewBone]) -> Result<Vec<u8>> {
    let r = Reader(data);
    let at = skeleton_at(data)?;
    let count = read(data, at)?.names.len();
    ensure!(count > 0, "no bone to hang more under");
    ensure!(
        r.u32(at + FLAGS)? & ROTATION_MODE == EULER_XYZ,
        "a skeleton turned by quaternions"
    );
    let all = count + new.len();
    let total = u16::try_from(all).context("too many bones")?;
    let (bones, table) = (r.ptr(at + BONES)?, r.ptr(at + NAMES)?);
    let start = Pool::read(data)?.start;

    let own = data.get(bones..bones + BONE_SIZE * count);
    let mut added = own.context("bones past the end")?.to_vec();
    let own = data.get(table..table + NODES + NODE_SIZE * (count + 1));
    let mut nodes = own.context("a name table past the end")?.to_vec();
    nodes.resize(NODES + NODE_SIZE * (all + 1), 0);
    put(&mut nodes, 4, all)?;
    let mut words = Vec::new();
    let first_word = start + BONE_SIZE * all + nodes.len();
    for (i, bone) in (count..).zip(new) {
        let word = ((first_word + words.len()) as u64).to_le_bytes();
        let long = u16::try_from(bone.name.len()).context("a long name")?;
        words.extend(long.to_le_bytes());
        words.extend(bone.name.as_bytes());
        words.push(0);
        pad(&mut words, 2);
        let node = NODES + NODE_SIZE * (i + 1) + NODE_NAME;
        nodes[node..node + 8].copy_from_slice(&word);

        let mut raw = [0; BONE_SIZE];
        raw[BONE_NAME..BONE_NAME + 8].copy_from_slice(&word);
        raw[BONE_INDEX..BONE_INDEX + 2].copy_from_slice(&(i as u16).to_le_bytes());
        raw[BONE_PARENT..BONE_PARENT + 2].copy_from_slice(&0u16.to_le_bytes());
        raw[BONE_PARENT + 2..BONE_PARENT + 2 + UNSKINNED.len()].copy_from_slice(&UNSKINNED);
        put_floats(&mut raw, BONE_SCALE, &[1.0; 3]);
        let [x, y, z] = bone.turn;
        put_floats(&mut raw, BONE_ROTATION, &[x, y, z, 1.0]);
        put_floats(&mut raw, BONE_TRANSLATION, &bone.at);
        added.extend(raw);
    }
    let own = (0..count).map(|i| name_at(data, bones + BONE_SIZE * i + BONE_NAME));
    let names = own.chain(new.iter().map(|b| Some(b.name.as_bytes())));
    let names: Vec<&[u8]> = names.collect::<Option<_>>().context("no name")?;
    for (i, node) in dic::tree(&names)?.into_iter().enumerate() {
        let node_at = NODES + NODE_SIZE * i;
        nodes[node_at..node_at + 8].copy_from_slice(&node.to_bytes());
    }
    added.extend(nodes);
    added.extend(words);
    let end = start + added.len();
    pad(&mut added, POOL_ALIGN);

    let mut out = [&data[..start], &added, &data[start..]].concat();
    let len = out.len();
    put(&mut out, FILE_SIZE, len)?;
    relocate(&mut out, start, added.len().try_into()?)?;
    grow_blocks(&mut out, start, added.len().try_into()?)?;
    stretch(&mut out, at, end)?;
    let moved = start + BONE_SIZE * all;
    for (field, to) in [(BONES, start), (NAMES, moved)] {
        out[at + field..at + field + 8].copy_from_slice(&(to as u64).to_le_bytes());
    }
    out[at + BONE_COUNT..at + BONE_COUNT + 2].copy_from_slice(&total.to_le_bytes());
    // A bone starts with three pointers, and a node ends with one.
    let listed = Listed {
        at: start,
        structs: total,
        pointers: 3,
        gap: (BONE_SIZE / 8 - 3) as u8,
    };
    relist(&mut out, bones, listed)?;
    let listed = Listed {
        at: moved + NODES + NODE_NAME,
        structs: total + 1,
        pointers: 1,
        gap: 1,
    };
    relist(&mut out, table + NODES + NODE_NAME, listed)?;
    Ok(out)
}

/// `data` with the pointer at each of `slots` naming `name`, a string of its
/// own at the end of what comes before the memory pool.
pub(crate) fn name_slots(data: &[u8], slots: &[usize], name: &str) -> Result<Vec<u8>> {
    let start = Pool::read(data)?.start;
    ensure!(slots.iter().all(|s| s + 8 <= start), "a slot in the pool");
    let long = u16::try_from(name.len()).context("a long name")?;
    let mut word = [&long.to_le_bytes(), name.as_bytes(), &[0]].concat();
    let end = start + word.len();
    pad(&mut word, POOL_ALIGN);
    let mut out = [&data[..start], &word, &data[start..]].concat();
    let len = out.len();
    put(&mut out, FILE_SIZE, len)?;
    relocate(&mut out, start, word.len().try_into()?)?;
    grow_blocks(&mut out, start, word.len().try_into()?)?;
    for &slot in slots {
        stretch(&mut out, slot, end)?;
        out[slot..slot + 8].copy_from_slice(&(start as u64).to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfres::{pointers, skeleton};

    const SKELETON: usize = 0x100;
    const POOL: usize = 0x1000;

    /// A model of a bone named `Root`, a pool of 0x1000 bytes, and nothing
    /// to draw.
    fn model() -> Vec<u8> {
        let mut data = vec![0; 0x2100];
        let mut put = |at: usize, v: &[u8]| data[at..at + v.len()].copy_from_slice(v);
        let (info, bones, table, block, relocations) = (0xc0, 0x140, 0x198, 0x200, 0x2000);
        let (none, root) = (0x214, 0x218);
        put(0x16, &(block as u16).to_le_bytes());
        put(0x18, &(relocations as u32).to_le_bytes());
        put(FILE_SIZE, &0x2100u32.to_le_bytes());
        put(0xb0, &(info as u64).to_le_bytes());
        put(info + 4, &0x1000u32.to_le_bytes());
        put(info + 8, &(POOL as u64).to_le_bytes());
        put(SKELETON, b"FSKL");
        put(SKELETON + FLAGS, &EULER_XYZ.to_le_bytes());
        put(SKELETON + NAMES, &(table as u64).to_le_bytes());
        put(SKELETON + BONES, &(bones as u64).to_le_bytes());
        put(SKELETON + BONE_COUNT, &1u16.to_le_bytes());
        put(bones, &(root as u64).to_le_bytes());
        put(bones + BONE_PARENT, &[0xff; 8]);
        put(bones + BONE_SCALE, &1f32.to_le_bytes().repeat(3));
        put(table + 4, &1u32.to_le_bytes());
        put(table + 8, &(-1i32).to_le_bytes());
        put(table + 16, &(none as u64).to_le_bytes());
        put(table + 32, &(root as u64).to_le_bytes());
        put(block, b"_STR");
        put(block + 8, &((relocations - block) as u32).to_le_bytes());
        put(root, b"\x04\0Root\0");
        put(POOL, b"pool");
        // Two sections, what comes before the pool and the pool, then where
        // the pointers are.
        put(relocations, b"_RLT");
        put(relocations + 8, &2u32.to_le_bytes());
        let sections = [[0, 0x220, 0, 5], [POOL as u32, 0x1000, 5, 0]];
        for (i, section) in sections.into_iter().enumerate() {
            for (k, v) in section.into_iter().enumerate() {
                put(relocations + 0x18 + 0x18 * i + 4 * k, &v.to_le_bytes());
            }
        }
        let entries = [
            (0xb0, 1u16, [1, 0]),
            (info + 8, 1, [1, 0]),
            (SKELETON + NAMES, 1, [2, 0]),
            (bones, 1, [3, 0]),
            (table + 16, 2, [1, 1]),
        ];
        for (i, (at, structs, rest)) in entries.into_iter().enumerate() {
            let entry = relocations + 0x40 + 8 * i;
            put(entry, &(at as u32).to_le_bytes());
            put(entry + 4, &structs.to_le_bytes());
            put(entry + 6, &rest);
        }
        data
    }

    fn two() -> [NewBone; 2] {
        [("Lamp_000", 1.0), ("Lamp_001", 1.5)].map(|(name, x)| NewBone {
            name: name.into(),
            turn: [0.5, x, 0.0],
            at: [x, 3.0, -4.0],
        })
    }

    #[test]
    fn new_bones_hang_under_the_first_where_theyre_put() {
        let grown = skeleton(&add_bones(&model(), &two()).unwrap()).unwrap();
        assert_eq!(grown.names, ["Root", "Lamp_000", "Lamp_001"]);
        assert_eq!(grown.parents, [None, Some(0), Some(0)]);
        for (part, new) in grown.parts[1..].iter().zip(two()) {
            assert_eq!(part.translate, new.at);
            assert_eq!(part.scale, [1.0; 3]);
            let turned = super::super::angles(&part.turn);
            let near = |(a, b): (&f32, f32)| (a - b).abs() < 1e-5;
            assert!(turned.iter().zip(new.turn).all(near), "{turned:?}");
        }
    }

    #[test]
    fn a_grown_model_finds_each_bone_by_its_name() {
        let out = add_bones(&model(), &two()).unwrap();
        let r = Reader(&out);
        let table = r.ptr(SKELETON + NAMES).unwrap();
        assert_eq!(r.u32(table + 4).unwrap(), 3);
        let node = |i: usize| table + NODES + NODE_SIZE * i;
        let named = (1..=3).map(|i| name_at(&out, node(i) + NODE_NAME).unwrap());
        let named: Vec<_> = named.collect();
        assert_eq!(named, [&b"Root"[..], b"Lamp_000", b"Lamp_001"]);
        for (i, want) in dic::tree(&named).unwrap().into_iter().enumerate() {
            assert_eq!(out[node(i)..node(i) + 8], want.to_bytes());
        }
    }

    /// The game moves each pointer the table lists by where the file loads.
    #[test]
    fn a_grown_models_pointers_are_all_listed_and_the_pool_moves_whole() {
        let out = add_bones(&model(), &two()).unwrap();
        let r = Reader(&out);
        let listed: Vec<usize> = pointers(&out).unwrap().iter().map(|p| p.0).collect();
        let (bones, table) = (
            r.ptr(SKELETON + BONES).unwrap(),
            r.ptr(SKELETON + NAMES).unwrap(),
        );
        for i in 0..3 {
            assert!(listed.contains(&(bones + BONE_SIZE * i)), "bone {i}");
            let node = table + NODES + NODE_SIZE * (i + 1) + NODE_NAME;
            assert!(listed.contains(&node), "name {i}");
        }
        let pool = Pool::read(&out).unwrap();
        assert_eq!((pool.start, pool.size), (0x2000, 0x1000));
        assert_eq!(&out[pool.start..pool.start + 4], b"pool");
        assert_eq!(r.offset(FILE_SIZE).unwrap(), out.len());
        // The first section holds the bones, and stops short of the pool.
        let first = r.offset(0x18).unwrap() + 0x10;
        let held = r.offset(first + 8).unwrap()
            ..r.offset(first + 8).unwrap() + r.offset(first + 12).unwrap();
        assert!(
            held.contains(&(table + NODES)) && held.end <= pool.start,
            "{held:x?}"
        );
    }

    #[test]
    fn a_name_there_already_is_refused() {
        let mut bones = two();
        bones[1].name = "Root".into();
        assert!(add_bones(&model(), &bones).is_err());
    }
}
