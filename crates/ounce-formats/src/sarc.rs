//! SARC archives written back with one file replaced. Names, hashes and
//! order stay as they were, so the SFAT stays sorted, and every file keeps
//! the alignment its old offset had.

use std::ops::Range;

use anyhow::{Context, Result, ensure};

use crate::reader::Reader;

/// A file's SFAT node: where it sits, its data's start and end past the
/// data offset, and its name when it has one.
struct Node<'a> {
    at: usize,
    start: usize,
    end: usize,
    name: Option<&'a [u8]>,
}

/// The archive's data offset and its SFAT nodes, in SFAT order.
fn nodes(sarc: &[u8]) -> Result<(usize, Vec<Node<'_>>)> {
    let r = Reader(sarc);
    ensure!(r.bytes(0, 4)? == b"SARC", "not a SARC archive");
    ensure!(r.u16(6)? == 0xfeff, "big-endian SARC isn't supported");
    let base = r.u32(0x0c)? as usize;
    ensure!(base > 0, "SARC has no data offset");
    let sfat = r.u16(4)? as usize;
    ensure!(r.bytes(sfat, 4)? == b"SFAT", "SARC has no SFAT");
    let count = r.u16(sfat + 6)? as usize;
    let first = sfat + r.u16(sfat + 4)? as usize;
    let sfnt = first + count * 16;
    ensure!(r.bytes(sfnt, 4)? == b"SFNT", "SARC has no SFNT");
    let names = sfnt + r.u16(sfnt + 4)? as usize;
    let mut nodes = Vec::new();
    for at in (first..sfnt).step_by(16) {
        let attrs = r.u32(at + 4)? as usize;
        let name = match attrs >> 24 {
            0 => None,
            _ => Some(r.nul_terminated(names + (attrs & 0xff_ffff) * 4)?),
        };
        let (start, end) = (r.u32(at + 8)? as usize, r.u32(at + 12)? as usize);
        ensure!(
            start <= end && base + end <= sarc.len(),
            "a file outside the SARC"
        );
        nodes.push(Node {
            at,
            start,
            end,
            name,
        });
    }
    Ok((base, nodes))
}

/// Where each copy of the file at `name` lies in `sarc`. An archive may
/// store one name several times (the game's layout archives hold each
/// layout 4 times, byte for byte the same), and a same-size edit goes to
/// every copy.
pub fn copies(sarc: &[u8], name: &str) -> Result<Vec<Range<usize>>> {
    let out: Vec<_> = copies_where(sarc, |n| n == name)?
        .into_iter()
        .map(|(_, range)| range)
        .collect();
    ensure!(!out.is_empty(), "SARC has no {name}");
    Ok(out)
}

/// Each copy of every file whose name `keep` takes, with its name, in
/// SFAT order.
pub fn copies_where(
    sarc: &[u8],
    keep: impl Fn(&str) -> bool,
) -> Result<Vec<(String, Range<usize>)>> {
    let (base, nodes) = nodes(sarc)?;
    let mut out = Vec::new();
    for n in nodes {
        let Some(name) = n.name.and_then(|n| std::str::from_utf8(n).ok()) else {
            continue;
        };
        if keep(name) {
            out.push((name.to_owned(), base + n.start..base + n.end));
        }
    }
    Ok(out)
}

/// One SFAT node: its name hash, its name and its data's range.
pub struct Entry {
    pub hash: u32,
    pub name: Option<String>,
    pub range: Range<usize>,
}

/// Every SFAT node of `sarc`, in SFAT order.
pub fn table(sarc: &[u8]) -> Result<Vec<Entry>> {
    let r = Reader(sarc);
    let (base, nodes) = nodes(sarc)?;
    (nodes.into_iter())
        .map(|n| {
            Ok(Entry {
                hash: r.u32(n.at)?,
                name: n.name.map(|b| String::from_utf8_lossy(b).into_owned()),
                range: base + n.start..base + n.end,
            })
        })
        .collect()
}

/// `sarc` with the file at `name` holding `data`. Files stored after it
/// move by as much as keeps each on its old alignment. A name stored more
/// than once has its last copy replaced.
pub fn replace_file(sarc: &[u8], name: &str, data: &[u8]) -> Result<Vec<u8>> {
    replace(sarc, name, data, Which::Last)
}

/// [`replace_file`] for every copy of `name`: a layout archive's four
/// copies of a layout all change, as the game may read any of them.
pub fn replace_every(sarc: &[u8], name: &str, data: &[u8]) -> Result<Vec<u8>> {
    replace(sarc, name, data, Which::Every)
}

/// Which copies of a name to replace.
#[derive(Clone, Copy)]
enum Which {
    /// The last in SFAT order.
    Last,
    Every,
}

/// `sarc` with `which` copies of `name` holding `data`.
fn replace(sarc: &[u8], name: &str, data: &[u8], which: Which) -> Result<Vec<u8>> {
    let r = Reader(sarc);
    let (base, mut nodes) = nodes(sarc)?;
    let named: Vec<usize> = nodes
        .iter()
        .filter(|n| n.name == Some(name.as_bytes()))
        .map(|n| n.at)
        .collect();
    ensure!(!named.is_empty(), "SARC has no {name}");
    let targets = match which {
        Which::Last => &named[named.len() - 1..],
        Which::Every => &named[..],
    };
    nodes.sort_by_key(|n| n.start);
    let mut out = r.bytes(0, base)?.to_vec();
    let mut tail = 0;
    for n in nodes {
        let align = 1 << (base + n.start).trailing_zeros();
        out.resize(out.len().next_multiple_of(align), 0);
        let start = out.len() - base;
        match targets.contains(&n.at) {
            true => out.extend(data),
            false => out.extend(r.bytes(base + n.start, n.end - n.start)?),
        }
        let end = out.len() - base;
        out[n.at + 8..n.at + 12].copy_from_slice(&(start as u32).to_le_bytes());
        out[n.at + 12..n.at + 16].copy_from_slice(&(end as u32).to_le_bytes());
        tail = tail.max(n.end);
    }
    out.extend(sarc.get(base + tail..).context("SARC ends inside a file")?);
    let size = (out.len() as u32).to_le_bytes();
    out[8..12].copy_from_slice(&size);
    Ok(out)
}

/// How far an add may move the data block: a whole page, so every file
/// keeps any alignment up to it.
const PAGE: usize = 0x1000;
/// Where an added file's data starts, past the data offset.
const ADDED_ALIGN: usize = 0x40;

/// A name's SFAT hash.
fn name_hash(name: &str, mult: u32) -> u32 {
    (name.bytes()).fold(0, |h, b| h.wrapping_mul(mult).wrapping_add(b as i8 as u32))
}

/// `sarc` with `count` new copies of the file `name` holding `data`, each
/// a node of its own (with its own name and data, as the game's layout
/// archives store theirs) in hash order. The data block moves by whole
/// pages when the table grows past it.
pub fn add_file(sarc: &[u8], name: &str, data: &[u8], count: usize) -> Result<Vec<u8>> {
    let r = Reader(sarc);
    let (base, nodes) = nodes(sarc)?;
    ensure!(
        nodes.iter().all(|n| n.name != Some(name.as_bytes())),
        "SARC already has {name}"
    );
    let sfat = r.u16(4)? as usize;
    let mult = r.u32(sfat + 8)?;
    let first = sfat + r.u16(sfat + 4)? as usize;
    let sfnt = first + nodes.len() * 16;
    let names = sfnt + r.u16(sfnt + 4)? as usize;
    let used = (nodes.iter().filter_map(|n| n.name.map(|b| (n, b))))
        .map(|(n, b)| {
            let at = (r.u32(n.at + 4)? as usize & 0xff_ffff) * 4;
            Ok((at + b.len() + 1).next_multiple_of(4))
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .max()
        .unwrap_or(0);
    let hash = name_hash(name, mult);
    let at = nodes
        .iter()
        .position(|n| r.u32(n.at).is_ok_and(|h| h > hash));
    let at = at.unwrap_or(nodes.len());
    let tail = nodes.iter().map(|n| n.end).max().unwrap_or(0);

    let mut entries: Vec<[u8; 16]> = (nodes.iter())
        .map(|n| Ok(r.bytes(n.at, 16)?.try_into()?))
        .collect::<Result<_>>()?;
    let mut table = r.bytes(names, used)?.to_vec();
    let mut added = Vec::new();
    let mut end = tail;
    for i in 0..count {
        let start = end.next_multiple_of(ADDED_ALIGN);
        end = start + data.len();
        added.push((start, end));
        let mut e = [0; 16];
        e[..4].copy_from_slice(&hash.to_le_bytes());
        let attrs = (1 << 24) | (table.len() / 4) as u32;
        e[4..8].copy_from_slice(&attrs.to_le_bytes());
        e[8..12].copy_from_slice(&(start as u32).to_le_bytes());
        e[12..16].copy_from_slice(&(end as u32).to_le_bytes());
        entries.insert(at + i, e);
        table.extend(name.as_bytes());
        table.push(0);
        table.resize(table.len().next_multiple_of(4), 0);
    }

    let mut out = r.bytes(0, first)?.to_vec();
    entries.iter().for_each(|e| out.extend(e));
    out.extend(r.bytes(sfnt, names - sfnt)?);
    out.extend(&table);
    let new_base = match out.len() <= base {
        true => base,
        false => base + (out.len() - base).next_multiple_of(PAGE),
    };
    out.resize(new_base, 0);
    out.extend(
        sarc.get(base..base + tail)
            .context("SARC ends inside a file")?,
    );
    for (start, _) in &added {
        out.resize(new_base + start, 0);
        out.extend(data);
    }
    let count_at = sfat + 6;
    let total = u16::try_from(entries.len()).context("too many files for a SARC")?;
    out[count_at..count_at + 2].copy_from_slice(&total.to_le_bytes());
    out[0x0c..0x10].copy_from_slice(&(new_base as u32).to_le_bytes());
    let size = (out.len() as u32).to_le_bytes();
    out[8..12].copy_from_slice(&size);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use roead::sarc::{Sarc, SarcWriter};

    use super::*;

    /// Files with sizes that leave gaps, and one aligned wider than the rest.
    fn sample() -> Vec<u8> {
        SarcWriter::new(roead::Endian::Little)
            .with_min_alignment(8)
            .with_file("a.msbt", vec![1; 13])
            .with_file("b.bfres", vec![2; 7])
            .with_file("c.msbt", vec![3; 30])
            .to_binary()
    }

    #[test]
    fn an_added_file_lands_in_hash_order_with_every_copy() {
        let data = sample();
        let new = add_file(&data, "b2.msbt", &[7; 21], 3).unwrap();
        let sarc = Sarc::new(&new).unwrap();
        for f in ["a.msbt", "b.bfres", "c.msbt"] {
            let old = Sarc::new(&data).unwrap();
            assert_eq!(sarc.get_data(f), old.get_data(f), "{f}");
        }
        let copies = copies(&new, "b2.msbt").unwrap();
        assert_eq!(copies.len(), 3);
        for range in copies {
            assert_eq!(new[range], [7; 21]);
        }
        let hashes: Vec<u32> = table(&new).unwrap().iter().map(|e| e.hash).collect();
        assert!(hashes.is_sorted(), "{hashes:x?}");
        let ours = table(&new).unwrap();
        let ours = ours.iter().find(|e| e.name.as_deref() == Some("b2.msbt"));
        assert_eq!(ours.unwrap().hash, name_hash("b2.msbt", 0x65));
        assert!(add_file(&new, "b2.msbt", &[1], 1).is_err());
    }

    #[test]
    fn the_data_block_moves_by_whole_pages() {
        let data = sample();
        let long = "x".repeat(300);
        let new = add_file(&data, &long, &[5; 4], 4).unwrap();
        let base = |d: &[u8]| u32::from_le_bytes(d[0x0c..0x10].try_into().unwrap()) as usize;
        assert_eq!((base(&new) - base(&data)) % PAGE, 0);
        assert!(base(&new) > base(&data));
        assert_eq!(
            Sarc::new(&new).unwrap().get_data("c.msbt"),
            Some(&[3; 30][..])
        );
    }

    #[test]
    fn a_file_outside_the_archive_is_refused() {
        let good = sample();
        let patched = |at: usize, v: u32| {
            let mut bad = good.clone();
            bad[at..at + 4].copy_from_slice(&v.to_le_bytes());
            bad
        };
        // The first node follows the SARC and SFAT headers.
        let (start, end) = (0x20 + 8, 0x20 + 12);
        for bad in [patched(end, 0x1_0000), patched(start, 14)] {
            assert!(table(&bad).is_err());
            assert!(replace_file(&bad, "b.bfres", &[1]).is_err());
        }
        // No data offset at all.
        assert!(replace_file(&patched(0x0c, 0), "b.bfres", &[1]).is_err());
    }

    #[test]
    fn every_copy_of_a_name_is_replaced() {
        // Two nodes named a.msbt, as the game's layout archives repeat
        // names: rename b.bfres's name in the name table (same length).
        let mut data = sample();
        let at = data.windows(7).position(|w| w == b"b.bfres").unwrap();
        data[at..at + 7].copy_from_slice(b"a.msbt\0");
        let new = replace_every(&data, "a.msbt", &[9; 20]).unwrap();
        let copies = copies(&new, "a.msbt").unwrap();
        assert_eq!(copies.len(), 2);
        for range in copies {
            assert_eq!(new[range], [9; 20]);
        }
        let last = replace_file(&data, "a.msbt", &[9; 20]).unwrap();
        let changed = copies_where(&last, |n| n == "a.msbt").unwrap();
        assert_eq!(
            changed
                .iter()
                .filter(|(_, r)| last[r.clone()] == [9; 20])
                .count(),
            1
        );
    }

    /// Each file's name and offset in `data`.
    fn offsets(data: &[u8]) -> Vec<(String, usize)> {
        let sarc = Sarc::new(data).unwrap();
        let files = sarc.files().map(|f| {
            let at = f.data().as_ptr() as usize - data.as_ptr() as usize;
            (f.name().unwrap().to_owned(), at)
        });
        files.collect()
    }

    #[test]
    fn an_unchanged_file_writes_back_byte_for_byte() {
        let data = sample();
        let same = Sarc::new(&data)
            .unwrap()
            .get_data("a.msbt")
            .unwrap()
            .to_vec();
        assert_eq!(replace_file(&data, "a.msbt", &same).unwrap(), data);
    }

    #[test]
    fn later_files_move_and_keep_their_alignment() {
        let data = sample();
        let new = replace_file(&data, "a.msbt", &[9; 100]).unwrap();
        let sarc = Sarc::new(&new).unwrap();
        assert_eq!(sarc.get_data("a.msbt").unwrap(), [9; 100]);
        assert_eq!(sarc.get_data("b.bfres").unwrap(), [2; 7]);
        assert_eq!(sarc.get_data("c.msbt").unwrap(), [3; 30]);
        for ((name, old), (_, now)) in offsets(&data).into_iter().zip(offsets(&new)) {
            let align = 1usize << old.trailing_zeros();
            assert_eq!(now % align, 0, "{name} moved off its alignment");
        }
        assert!(replace_file(&data, "d.msbt", &[]).is_err());
    }
}
