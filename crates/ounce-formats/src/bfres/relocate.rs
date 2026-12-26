//! The memory pool and what moves when it grows: the relocation table, the
//! blocks' sizes and links, and the pointers into the pool's far side.

use anyhow::{Context, Result, bail, ensure};

use crate::reader::Reader;

/// Where the header keeps its first block (u16) and the relocation table
/// (u32).
const FIRST_BLOCK: usize = 0x16;
pub(super) const RELOCATIONS: usize = 0x18;
/// Where the header points at the memory pool's info: its size, then
/// where its buffers start.
const POOL_INFO: usize = 0xb0;

/// The memory pool: where its info header is, and where the pool starts
/// and how big it is.
pub(super) struct Pool {
    pub info: usize,
    pub start: usize,
    pub size: usize,
}

impl Pool {
    pub(super) fn read(data: &[u8]) -> Result<Self> {
        let r = Reader(data);
        let info = r.ptr(POOL_INFO)?;
        let (start, size) = (r.ptr(info + 8)?, r.offset(info + 4)?);
        ensure!(
            start.checked_add(size).is_some_and(|end| end <= data.len()),
            "the memory pool runs past the file"
        );
        Ok(Self { info, start, size })
    }
}

/// Every pointer the relocation table lists: where it is, and where it
/// points.
pub fn pointers(data: &[u8]) -> Result<Vec<(usize, usize)>> {
    let r = Reader(data);
    let table = Table::find(data)?;
    let mut out = Vec::new();
    for e in 0..table.entries {
        let entry = table.entry(e);
        let structs = r.u16(entry + 4)?;
        let (count, padding) = (r.u8(entry + 6)?, r.u8(entry + 7)? as usize);
        let mut p = r.offset(entry)?;
        for _ in 0..structs {
            for _ in 0..count {
                out.push((p, r.ptr(p)?));
                p += 8;
            }
            p += 8 * padding;
        }
    }
    Ok(out)
}

/// The relocation table: where it is, how many sections and entries.
struct Table {
    at: usize,
    sections: usize,
    entries: usize,
}

impl Table {
    fn find(data: &[u8]) -> Result<Self> {
        let r = Reader(data);
        let at = r.offset(RELOCATIONS)?;
        ensure!(data.get(at..at + 4) == Some(b"_RLT"), "no relocation table");
        let sections = r.offset(at + 8)?;
        let mut entries = 0;
        for s in 0..sections {
            let section = at + 0x10 + 0x18 * s;
            entries = entries.max(r.offset(section + 16)? + r.offset(section + 20)?);
        }
        Ok(Self {
            at,
            sections,
            entries,
        })
    }

    fn section(&self, s: usize) -> usize {
        self.at + 0x10 + 0x18 * s
    }

    fn entry(&self, e: usize) -> usize {
        self.at + 0x10 + 0x18 * self.sections + 8 * e
    }
}

/// `at`, `growth` bytes further on, or back where that's negative.
fn moved(at: usize, growth: isize) -> Result<usize> {
    at.checked_add_signed(growth).context("before the start")
}

/// Moves the relocation table's sections, entries and pointers for
/// `growth` bytes inserted at `at`, or taken out before it where that's
/// negative. The table follows the pool, so it has moved too: the header
/// learns where.
pub(super) fn relocate(out: &mut [u8], at: usize, growth: isize) -> Result<()> {
    let old = Reader(out).offset(RELOCATIONS)?;
    ensure!(old >= at, "the relocation table is before the pool's end");
    put(out, RELOCATIONS, moved(old, growth)?)?;
    let table = Table::find(out)?;
    put(out, table.at + 4, table.at)?;
    for s in 0..table.sections {
        let section = table.section(s);
        let r = Reader(out);
        let (offset, size) = (r.offset(section + 8)?, r.offset(section + 12)?);
        if offset >= at {
            put(out, section + 8, moved(offset, growth)?)?;
        } else if offset + size >= at {
            put(out, section + 12, moved(size, growth)?)?;
        }
    }
    for e in 0..table.entries {
        let location = Reader(out).offset(table.entry(e))?;
        if location >= at {
            put(out, table.entry(e), moved(location, growth)?)?;
        }
    }
    for (p, to) in pointers(out)? {
        if to >= at {
            out[p..p + 8].copy_from_slice(&(moved(to, growth)? as u64).to_le_bytes());
        }
    }
    Ok(())
}

/// Pointers the relocation table lists: `structs` structs from `at`, each
/// starting with `pointers` of them and `gap` more words that aren't.
pub(super) struct Listed {
    pub at: usize,
    pub structs: u16,
    pub pointers: u8,
    pub gap: u8,
}

/// Ends `out`, a part of `data` whose first block is now at `blocks`, with a
/// relocation table of its own for the pointers `listed` in it.
pub(super) fn relocations(
    out: &mut Vec<u8>,
    data: &[u8],
    blocks: usize,
    mut listed: Vec<usize>,
) -> Result<()> {
    listed.sort_unstable();
    let old = Table::find(data)?;
    let at = out.len();
    out.extend(Reader(data).bytes(old.at, old.entry(0) - old.at)?);
    put(out, RELOCATIONS, at)?;
    put(out, at + 4, at)?;
    out[FIRST_BLOCK..FIRST_BLOCK + 2].copy_from_slice(&(blocks as u16).to_le_bytes());
    let runs: Vec<_> = (listed.chunk_by(|a, b| b - a == 8))
        .flat_map(|run| run.chunks(u8::MAX.into()))
        .collect();
    // The first section is all there is: with no memory pool, the rest are
    // empty and start where it ends.
    for s in 0..old.sections {
        let r = Reader(data);
        let (from, section) = (old.section(s), at + old.section(s) - old.at);
        let (start, size) = (r.offset(from + 8)?, r.offset(from + 12)?);
        ensure!(if s == 0 { start == 0 } else { size == 0 }, "a memory pool");
        let (field, value) = if s == 0 { (12, size) } else { (8, start) };
        let short = old
            .at
            .checked_sub(value)
            .context("a section past the table")?;
        put(out, section + field, at - short)?;
        put(out, section + if s == 0 { 20 } else { 16 }, runs.len())?;
    }
    for run in runs {
        out.extend(u32::try_from(run[0])?.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend([run.len() as u8, 0]);
    }
    Ok(())
}

/// The entry that starts at `from` listing `to` instead.
pub(super) fn relist(out: &mut [u8], from: usize, to: Listed) -> Result<()> {
    let table = Table::find(out)?;
    let r = Reader(out);
    let entry = (0..table.entries)
        .map(|e| table.entry(e))
        .find(|&e| r.offset(e).is_ok_and(|at| at == from))
        .with_context(|| format!("no pointers listed from {from:#x}"))?;
    put(out, entry, to.at)?;
    out[entry + 4..entry + 6].copy_from_slice(&to.structs.to_le_bytes());
    out[entry + 6..entry + 8].copy_from_slice(&[to.pointers, to.gap]);
    Ok(())
}

/// The relocation table's section that holds `at` ending at `end`.
pub(super) fn stretch(out: &mut [u8], at: usize, end: usize) -> Result<()> {
    let table = Table::find(out)?;
    for s in 0..table.sections {
        let section = table.section(s);
        let r = Reader(out);
        let (offset, size) = (r.offset(section + 8)?, r.offset(section + 12)?);
        if (offset..offset + size).contains(&at) {
            return put(out, section + 12, end - offset);
        }
    }
    bail!("no section holds {at:#x}")
}

/// The relocation table's two sections of the pool, its indices' and its
/// vertices', parted `indices` bytes into it.
pub(super) fn part(out: &mut [u8], pool: &Pool, indices: usize) -> Result<()> {
    let table = Table::find(out)?;
    let r = Reader(out);
    let held = |s: &usize| -> Result<bool> {
        let at = r.offset(table.section(*s) + 8)?;
        Ok((pool.start..pool.start + pool.size).contains(&at))
    };
    let mut inside = Vec::new();
    for s in 0..table.sections {
        if held(&s)? {
            inside.push(table.section(s));
        }
    }
    let [faces, vertices] = inside[..] else {
        bail!("{} sections of the pool, not 2", inside.len());
    };
    for (section, at, size) in [
        (faces, pool.start, indices),
        (vertices, pool.start + indices, pool.size - indices),
    ] {
        put(out, section + 8, at)?;
        put(out, section + 12, size)?;
    }
    Ok(())
}

/// Each block whose span holds `at` grown by `growth`, as [`relocate()`]
/// has it, and each link to a block past it made as much longer.
pub(super) fn grow_blocks(out: &mut [u8], at: usize, growth: isize) -> Result<()> {
    // Where each block was, before what's past `at` moved.
    let mut was = first_block(out)?;
    while was != 0 {
        let past = was >= at;
        let block = if past { moved(was, growth)? } else { was };
        let r = Reader(out);
        let (next, size) = (r.offset(block + 4)?, r.offset(block + 8)?);
        if !past && was + size >= at {
            put(out, block + 8, moved(size, growth)?)?;
        }
        if next == 0 {
            break;
        }
        if !past && was + next >= at {
            put(out, block + 4, moved(next, growth)?)?;
        }
        was += next;
    }
    Ok(())
}

/// Where the first block starts. The header keeps only its offset's low 16
/// bits, so past 64 KiB it's the first offset with those bits that holds a
/// block's magic (`_STR`).
pub(super) fn first_block(data: &[u8]) -> Result<usize> {
    let low = Reader(data).u16(FIRST_BLOCK)? as usize;
    if low == 0 {
        return Ok(0);
    }
    (low..data.len())
        .step_by(0x1_0000)
        .find(|&at| {
            data.get(at..at + 4)
                .is_some_and(|m| m[0] == b'_' && m[1..].iter().all(u8::is_ascii_uppercase))
        })
        .with_context(|| format!("no block at the header's first block offset {low:#x}"))
}

/// `out` padded with zeros to a multiple of `align`.
pub(super) fn pad(out: &mut Vec<u8>, align: usize) {
    out.resize(out.len().next_multiple_of(align), 0);
}

/// `values` written one after the other at `at`.
pub(crate) fn put_floats(out: &mut [u8], at: usize, values: &[f32]) {
    for (i, f) in values.iter().enumerate() {
        out[at + 4 * i..at + 4 * i + 4].copy_from_slice(&f.to_le_bytes());
    }
}

/// `value` written as a u32 at `at`.
pub(super) fn put(out: &mut [u8], at: usize, value: usize) -> Result<()> {
    let value = u32::try_from(value).context("past u32")?;
    out.get_mut(at..at + 4)
        .context("past the end")?
        .copy_from_slice(&value.to_le_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_block_past_64_kib_grows_with_the_pool() {
        // The header keeps the block's offset in 16 bits: 0x10100 reads as
        // 0x100, where the file holds something else entirely.
        let block = 0x10100;
        let mut out = vec![0u8; 0x10200];
        out[FIRST_BLOCK..FIRST_BLOCK + 2].copy_from_slice(&0x100u16.to_le_bytes());
        out[0x100..0x10c].copy_from_slice(&[0x7f; 12]);
        out[block..block + 4].copy_from_slice(b"_STR");
        put(&mut out, block + 8, 0x80).unwrap();
        grow_blocks(&mut out, block + 0x40, 0x20).unwrap();
        assert_eq!(Reader(&out).offset(block + 8).unwrap(), 0xa0);
    }
}
