//! A material animation (`FMAA`) of our own, in a file of its own: one frame
//! that holds a model's materials to other textures and colors, so an actor
//! can look other than its model does without a copy of it.
//!
//! A file here holds only what it needs: the header, the animation, the
//! names and the relocation table.

use anyhow::{Result, ensure};

use crate::dic;

/// What one material is held to: the texture each sampler (`_a0`) reads,
/// and four floats for each parameter, by its name's hash.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    pub material: String,
    pub textures: Vec<(String, String)>,
    pub params: Vec<(u64, [f32; 4])>,
}

/// The header and the animation's own.
const HEADER: usize = 0xf0;
const ANIM: usize = 0x70;
/// The header's byte for parameters named by hash. Of the game's files, the
/// ones with parameters hold 2 here, and the rest 0.
const HASHED_NAMES: usize = 0xee;
const VERSION: u32 = 0x000a_0400;
/// The bytes of a material's entry, a parameter's, a sampler's and a
/// constant's.
const MATERIAL: usize = 0x40;
const PARAM: usize = 0x18;
const SAMPLER: usize = 0x10;
const CONSTANT: usize = 0x08;
/// The relocation table's sections: only the first holds anything here.
const SECTIONS: usize = 6;

/// The file, its named pointers and its other ones, filled in at the end.
#[derive(Default)]
struct Writer {
    out: Vec<u8>,
    /// Where a pointer to a name goes, and the name.
    names: Vec<(usize, String)>,
    pointers: Vec<usize>,
}

impl Writer {
    /// `size` zeros on an 8-byte boundary, and where they start.
    fn room(&mut self, size: usize) -> usize {
        let at = self.out.len().next_multiple_of(8);
        self.out.resize(at + size, 0);
        at
    }

    fn put(&mut self, at: usize, bytes: &[u8]) {
        self.out[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn u16(&mut self, at: usize, v: usize) -> Result<()> {
        self.put(at, &u16::try_from(v)?.to_le_bytes());
        Ok(())
    }

    fn u32(&mut self, at: usize, v: usize) -> Result<()> {
        self.put(at, &u32::try_from(v)?.to_le_bytes());
        Ok(())
    }

    fn point(&mut self, at: usize, to: usize) {
        self.put(at, &(to as u64).to_le_bytes());
        self.pointers.push(at);
    }

    fn name(&mut self, at: usize, name: &str) {
        self.names.push((at, name.to_owned()));
    }

    /// The names' block, each pointer to one filled in: where it starts,
    /// where its empty name is, and where each name of `whole` is.
    fn strings(&mut self, whole: &[&str]) -> Result<(usize, usize, Vec<usize>)> {
        let names = std::mem::take(&mut self.names);
        let mut all: Vec<&str> = names.iter().map(|(_, n)| n.as_str()).collect();
        all.extend(whole);
        all.sort_unstable();
        all.dedup();
        all.retain(|n| !n.is_empty());
        let start = self.room(0x14);
        self.put(start, b"_STR");
        self.u32(start + 0x10, all.len())?;
        let empty = self.out.len();
        self.out.extend([0; 4]);
        let mut at = vec![];
        for name in &all {
            at.push(self.out.len());
            self.out.extend(u16::try_from(name.len())?.to_le_bytes());
            self.out.extend(name.as_bytes());
            self.out.push(0);
            self.out.resize(self.out.len().next_multiple_of(2), 0);
        }
        let size = self.out.len().next_multiple_of(8) - start;
        self.u32(start + 8, size)?;
        let find = |n: &str| all.binary_search(&n).map_or(empty, |i| at[i]);
        for (from, name) in &names {
            self.point(*from, find(name));
        }
        Ok((start, empty, whole.iter().map(|n| find(n)).collect()))
    }

    /// The relocation table, an entry for each pointer. Where it starts.
    fn relocations(&mut self) -> Result<usize> {
        let size = self.out.len();
        let at = self.room(0x10 + SECTIONS * 0x18);
        self.put(at, b"_RLT");
        self.u32(at + 4, at)?;
        self.u32(at + 8, SECTIONS)?;
        self.pointers.sort_unstable();
        let pointers = std::mem::take(&mut self.pointers);
        for s in 0..SECTIONS {
            let section = at + 0x10 + s * 0x18;
            let (start, len, first, count) = match s {
                0 => (0, size, 0, pointers.len()),
                _ => (size, 0, pointers.len(), 0),
            };
            for (k, v) in [start, len, first, count].into_iter().enumerate() {
                self.u32(section + 8 + 4 * k, v)?;
            }
        }
        for p in pointers {
            self.out.extend(u32::try_from(p)?.to_le_bytes());
            // One struct of one pointer, and no padding.
            self.out.extend([1, 0, 1, 0]);
        }
        Ok(at)
    }
}

/// A file named `file` holding one animation, `anim`, that holds each of
/// `paints` for its one frame. A material the model doesn't have is passed
/// over by the game.
pub fn paint(file: &str, anim: &str, paints: &[Paint]) -> Result<Vec<u8>> {
    ensure!(!paints.is_empty(), "{anim} paints nothing");
    let mut textures: Vec<&str> = (paints.iter())
        .flat_map(|p| p.textures.iter().map(|(_, t)| t.as_str()))
        .collect();
    textures.sort_unstable();
    textures.dedup();
    let samplers: usize = paints.iter().map(|p| p.textures.len()).sum();
    let floats: usize = paints.iter().map(|p| p.params.len() * 4).sum();

    let mut w = Writer::default();
    w.room(HEADER);
    let at = w.room(ANIM);
    w.put(at, b"FMAA");
    w.name(at + 0x08, anim);
    w.name(at + 0x10, "");
    // The header's list of animations by name: this one.
    let dict = w.room(8);
    w.u32(dict + 4, 1)?;
    for (node, name) in dic::tree(&[anim.as_bytes()])?.into_iter().zip(["", anim]) {
        let n = w.room(16);
        w.put(n, &node.to_bytes());
        w.name(n + 8, name);
    }
    // Which of the model's materials each entry is, for the game to fill in.
    let bound = w.room(2 * paints.len().next_multiple_of(4));
    w.out[bound..].fill(0xff);
    let entries = w.room(paints.len() * MATERIAL);
    if !textures.is_empty() {
        // Each texture's slot and view, for the game to fill in.
        let slots = w.room(8 * textures.len());
        w.out[slots..].fill(0xff);
        let views = w.room(8 * textures.len());
        let list = w.room(8 * textures.len());
        for (k, t) in textures.iter().enumerate() {
            w.name(list + 8 * k, t);
        }
        for (field, to) in [(0x30, views), (0x38, list), (0x50, slots)] {
            w.point(at + field, to);
        }
    }
    w.point(at + 0x20, bound);
    w.point(at + 0x28, entries);
    w.u16(at + 0x62, paints.len())?;
    w.u16(at + 0x66, floats)?;
    w.u16(at + 0x68, samplers)?;
    w.u16(at + 0x6c, textures.len())?;

    for (m, p) in paints.iter().enumerate() {
        let entry = entries + m * MATERIAL;
        w.name(entry, &p.material);
        // No curves, so where they'd start: none, or 0 of none.
        w.put(entry + 0x28, &[0xff; 10]);
        if !p.params.is_empty() {
            w.u16(entry + 0x28, 0)?;
            let params = w.room(p.params.len() * PARAM);
            w.point(entry + 0x08, params);
            for (k, (hash, _)) in p.params.iter().enumerate() {
                let param = params + k * PARAM;
                w.put(param, &hash.to_le_bytes());
                w.u16(param + 0x0e, 4 * k)?;
                w.u16(param + 0x10, 4)?;
                w.u16(param + 0x12, 0xffff)?;
            }
        }
        let first = 4 * p.params.len();
        if !p.textures.is_empty() {
            w.u16(entry + 0x2a, 0)?;
            let samplers = w.room(p.textures.len() * SAMPLER);
            w.point(entry + 0x10, samplers);
            for (k, (sampler, _)) in p.textures.iter().enumerate() {
                let s = samplers + k * SAMPLER;
                w.name(s, sampler);
                w.u16(s + 0x08, 0xffff)?;
                w.u16(s + 0x0a, first + k)?;
                w.put(s + 0x0c, &[0xff]);
            }
        }
        let count = first + p.textures.len();
        ensure!(count > 0, "{} is held to nothing", p.material);
        let constants = w.room(count * CONSTANT);
        w.point(entry + 0x20, constants);
        for (k, v) in p.params.iter().flat_map(|(_, v)| v).enumerate() {
            w.u32(constants + k * CONSTANT, 4 * (k % 4))?;
            w.put(constants + k * CONSTANT + 4, &v.to_le_bytes());
        }
        for (k, (_, texture)) in p.textures.iter().enumerate() {
            let which = textures.binary_search(&texture.as_str());
            let constant = constants + (first + k) * CONSTANT;
            w.u32(constant + 4, which.expect("every texture is listed"))?;
        }
        w.u16(entry + 0x32, p.params.len())?;
        w.u16(entry + 0x34, p.textures.len())?;
        w.u16(entry + 0x36, count)?;
    }

    w.name(0x20, file);
    w.point(0x68, at);
    w.point(0x70, dict);
    let (strings, empty, whole) = w.strings(&[file])?;
    w.point(0xd0, empty);
    w.u32(0xd8, w.out.len() - strings)?;
    w.u16(0xe4, 1)?;
    // Its parameters are named by hash, for the game to swap for their
    // names. Without this it reads the hash as a pointer and crashes.
    if paints.iter().any(|p| !p.params.is_empty()) {
        w.put(HASHED_NAMES, &[2]);
    }
    let table = w.relocations()?;
    w.put(0, b"FRES    ");
    w.put(8, &VERSION.to_le_bytes());
    // Little endian, on 8-byte boundaries.
    w.put(0x0c, &[0xff, 0xfe, 3, 0]);
    // The file's name again, past its length.
    w.u32(0x10, whole[0] + 2)?;
    w.u16(0x16, strings)?;
    w.u32(0x18, table)?;
    w.u32(0x1c, w.out.len())?;
    Ok(w.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfres::{material_anim, name_at, pointers};
    use crate::reader::Reader;

    const TINT: u64 = 0x1234_5678_9abc_def0;

    fn made() -> Vec<u8> {
        let paint = |material: &str, textures: &[(&str, &str)], params: &[(u64, [f32; 4])]| Paint {
            material: material.into(),
            textures: (textures.iter())
                .map(|(s, t)| ((*s).into(), (*t).into()))
                .collect(),
            params: params.to_vec(),
        };
        super::paint(
            "Fake.anim",
            "Fake_Color",
            &[
                paint(
                    "Mt_Fake",
                    &[("_a0", "Fake_Alb"), ("_n0", "Fake_Nrm")],
                    &[(TINT, [0.25, 0.5, 0.75, 1.0])],
                ),
                paint("Mt_FakePlain", &[("_a0", "Fake_Alb")], &[]),
            ],
        )
        .unwrap()
    }

    #[test]
    fn a_painted_parameter_reads_back() {
        let held = material_anim(&made(), "Fake_Color", 0.0).unwrap();
        assert_eq!(held.len(), 1);
        assert_eq!(
            (held[0].material.as_str(), held[0].param),
            ("Mt_Fake", TINT)
        );
        assert_eq!(held[0].values, [0.25, 0.5, 0.75, 1.0].map(Some));
    }

    /// The texture each material's samplers read, through the same
    /// pointers the game follows.
    #[test]
    fn each_sampler_reads_its_texture() {
        let data = made();
        let r = Reader(&data);
        let at = r.ptr(0x68).unwrap();
        let entries = r.ptr(at + 0x28).unwrap();
        let list = r.ptr(at + 0x38).unwrap();
        let mut read = vec![];
        for m in 0..2 {
            let entry = entries + m * MATERIAL;
            for s in 0..usize::from(r.u16(entry + 0x34).unwrap()) {
                let sampler = r.ptr(entry + 0x10).unwrap() + s * SAMPLER;
                let k = usize::from(r.u16(sampler + 0x0a).unwrap());
                let which = r.offset(r.ptr(entry + 0x20).unwrap() + k * CONSTANT + 4);
                let text = |at| String::from_utf8(name_at(&data, at).unwrap().to_vec()).unwrap();
                read.push((text(entry), text(sampler), text(list + 8 * which.unwrap())));
            }
        }
        let want = [
            ("Mt_Fake", "_a0", "Fake_Alb"),
            ("Mt_Fake", "_n0", "Fake_Nrm"),
            ("Mt_FakePlain", "_a0", "Fake_Alb"),
        ];
        assert_eq!(read, want.map(|(a, b, c)| (a.into(), b.into(), c.into())));
    }

    /// As every vanilla file does.
    #[test]
    fn hashed_names_are_flagged_only_where_there_are_some() {
        assert_eq!(made()[HASHED_NAMES], 2);
        let textures = vec![("_a0".into(), "Fake_Alb".into())];
        let only = Paint {
            material: "Mt_Fake".into(),
            textures,
            params: vec![],
        };
        let plain = paint("Fake.anim", "Fake_Color", &[only]).unwrap();
        assert_eq!(plain[HASHED_NAMES], 0);
    }

    #[test]
    fn the_relocation_table_lists_every_pointer() {
        let data = made();
        let listed = pointers(&data).unwrap();
        assert!(listed.is_sorted());
        assert!(listed.iter().all(|&(_, to)| to < data.len()));
        assert_eq!(Reader(&data).offset(0x1c).unwrap(), data.len());
    }
}
