//! An animation archive cut down to one of its clips. Link's hold hundreds,
//! and take 40 MB and more of the game's memory.

use anyhow::{Context, Result, ensure};

use super::mesh::FILE_SIZE;
use super::names::name_at;
use super::relocate::{RELOCATIONS, first_block, pointers, put, relocations};
use crate::dic;
use crate::fska;
use crate::reader::{self, Reader};

/// Where the header keeps where its own name is.
const FILE_NAME: usize = 0x10;
/// Where the header points at its clips and the dictionary of their names,
/// and at the files it embeds and theirs, then how many there are of each.
const CLIPS: usize = 0x58;
const CLIP_NAMES: usize = 0x60;
const FILES: usize = 0xb8;
const FILE_NAMES: usize = 0xc0;
const CLIP_COUNT: usize = 0xe2;
const FILE_COUNT: usize = 0xec;
/// An embedded file's size in the header's list of them.
const FILE: usize = 0x10;
/// A clip's header's size, and where it points at the first of the clip's
/// data: which bone each of its tracks moves.
const CLIP: usize = 0x50;
const BINDS: usize = 0x20;
/// A dictionary's magic and count, then a node for its root and each name.
const DICT_HEAD: usize = 0x08;
const DICT_NODE: usize = 0x10;

/// The archive `data` with only the clip named `clip` in it. The names of
/// the others stay: they're a few KB.
pub fn lone_clip(data: &[u8], clip: &str) -> Result<Vec<u8>> {
    let r = Reader(data);
    let (clips, names) = (r.ptr(CLIPS)?, r.ptr(CLIP_NAMES)?);
    let header = |i: usize| clips + CLIP * i;
    let count = usize::from(r.u16(CLIP_COUNT)?);
    let own = (0..count)
        .find(|&i| name_at(data, header(i) + fska::NAME) == Some(clip.as_bytes()))
        .with_context(|| format!("no clip {clip}"))?;
    let (blocks, table) = (first_block(data)?, r.offset(RELOCATIONS)?);
    // Its data runs up to the next clip's, the last one's to the names.
    let start = r.ptr(header(own) + BINDS)?;
    let mut end = blocks;
    for i in 0..count {
        let next = r.ptr(header(i) + BINDS)?;
        if next > start {
            end = end.min(next);
        }
    }
    let nodes = DICT_HEAD + DICT_NODE;
    let name = names + nodes + DICT_NODE * own;
    let mut parts = vec![
        (0, clips),
        (header(own), header(own) + CLIP),
        (names, names + nodes),
        (name, name + DICT_NODE),
        (start, end),
        (blocks, table),
    ];
    let files = r.offset(FILE_COUNT)?;
    if files > 0 {
        let (list, names) = (r.ptr(FILES)?, r.ptr(FILE_NAMES)?);
        parts.push((list, list + FILE * files));
        parts.push((names, names + nodes + DICT_NODE * files));
    }
    let (mut out, mut kept) = (Vec::new(), Vec::new());
    for (from, to) in parts {
        let len = to
            .checked_sub(from)
            .context("a part ends before it starts")?;
        ensure!(len % 8 == 0, "a part of {len:#x} bytes at {from:#x}");
        kept.push((from..to, out.len()));
        out.extend(r.bytes(from, len)?);
    }
    let placed = |at: usize| {
        let (from, to) = kept.iter().find(|(from, _)| from.contains(&at))?;
        Some(to + at - from.start)
    };
    let mut listed = Vec::new();
    for (at, to) in pointers(data)? {
        let Some(at) = placed(at) else { continue };
        // The list of clips starts with this one now.
        let to = if to == clips { header(own) } else { to };
        let to = placed(to).with_context(|| format!("{clip} needs what's cut, at {to:#x}"))?;
        reader::put(&mut out, at, &(to as u64).to_le_bytes());
        listed.push(at);
    }
    reader::put(&mut out, CLIP_COUNT, &1u16.to_le_bytes());
    let names = placed(names).context("no dictionary of clips")?;
    put(&mut out, names + 4, 1)?;
    for (i, node) in dic::tree(&[clip.as_bytes()])?.into_iter().enumerate() {
        reader::put(
            &mut out,
            names + DICT_HEAD + DICT_NODE * i,
            &node.to_bytes(),
        );
    }
    let name = placed(r.offset(FILE_NAME)?).context("the archive has no name")?;
    put(&mut out, FILE_NAME, name)?;
    relocations(&mut out, data, placed(blocks).context("no names")?, listed)?;
    let len = out.len();
    put(&mut out, FILE_SIZE, len)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 3] = ["Walk", "Jump", "Spin"];
    const DICT: usize = 0x1e0;
    const DATA: usize = 0x228;
    /// The bytes of data each clip has.
    const EACH: usize = 0x20;
    const BLOCK: usize = DATA + 3 * EACH;

    fn point(d: &mut [u8], at: usize, to: usize) {
        reader::put(d, at, &(to as u64).to_le_bytes());
    }

    /// An archive of three clips. Each one's data is where it binds its
    /// bones and where those are, then its number.
    fn file() -> Vec<u8> {
        let mut d = vec![0; BLOCK];
        let mut listed = vec![CLIPS, CLIP_NAMES, DICT + 0x10];
        point(&mut d, CLIPS, 0xf0);
        point(&mut d, CLIP_NAMES, DICT);
        d[CLIP_COUNT] = 3;
        d[DICT + 4] = 3;
        // The names, in a block of their own: the archive's, then the
        // dictionary's root's.
        d.extend(b"_STR\0\0\0\0");
        let mut strings = Vec::new();
        for name in ["Fake", ""].iter().chain(&NAMES) {
            strings.push(d.len());
            d.extend((name.len() as u16).to_le_bytes());
            d.extend(name.as_bytes());
            d.resize((d.len() + 1).next_multiple_of(8), 0);
        }
        put(&mut d, FILE_NAME, strings[0] + 2).unwrap();
        point(&mut d, DICT + 0x10, strings[1]);
        for (i, &name) in strings[2..].iter().enumerate() {
            let (header, data) = (0xf0 + CLIP * i, DATA + EACH * i);
            reader::put(&mut d, header, fska::MAGIC);
            d[data + 0x10] = i as u8 + 1;
            for (at, to) in [
                (header + fska::NAME, name),
                (header + BINDS, data),
                (header + fska::BONES, data + 0x10),
                (DICT + 0x20 + DICT_NODE * i, name),
            ] {
                point(&mut d, at, to);
                listed.push(at);
            }
        }
        // `relocations` grows the table from one of a section and no
        // entries.
        let mut like = d.clone();
        let at = d.len();
        put(&mut like, RELOCATIONS, at).unwrap();
        like.extend(b"_RLT\0\0\0\0");
        like.extend(1u64.to_le_bytes());
        like.extend([0; 24]);
        put(&mut like, at + 0x10 + 12, at).unwrap();
        relocations(&mut d, &like, BLOCK, listed).unwrap();
        d
    }

    #[test]
    fn a_lone_clip_keeps_its_data_and_nothing_of_the_others() {
        let d = file();
        for (i, name) in NAMES.iter().enumerate() {
            let out = lone_clip(&d, name).unwrap();
            assert_eq!(fska::names(&out), [*name]);
            let r = Reader(&out);
            assert_eq!(r.offset(FILE_SIZE).unwrap(), out.len());
            let bones = r.ptr(0xf0 + fska::BONES).unwrap();
            assert_eq!(usize::from(out[bones]), i + 1);
            let names = r.ptr(CLIP_NAMES).unwrap();
            assert_eq!((r.offset(names + 4).unwrap(), out[CLIP_COUNT]), (1, 1));
            assert_eq!(name_at(&out, names + 0x20), Some(name.as_bytes()));
            let listed = pointers(&out).unwrap();
            assert_eq!(listed.len(), 7);
            assert!(listed.iter().all(|&(_, to)| to < out.len()));
        }
        assert!(lone_clip(&d, "Swim").is_err());
    }

    #[test]
    fn a_clip_that_needs_another_s_data_is_refused() {
        let mut d = file();
        point(&mut d, 0xf0 + fska::BONES, DATA + EACH);
        assert!(lone_clip(&d, NAMES[0]).is_err());
        assert!(lone_clip(&d, NAMES[1]).is_ok());
    }
}
