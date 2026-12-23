//! Same-length string swaps inside a model or texture file, where every
//! offset must stay put: a copy of one under a new name.
//!
//! Both formats find names through dictionaries: patricia trees keyed on
//! bits counted from each name's end. A swap that changes a name's last
//! bytes would leave its lookups missing, so every dictionary is rebuilt
//! from its renamed keys, in its own order.

use std::ops::Range;

use anyhow::{Result, ensure};
use memchr::memmem::Finder;

use crate::dic;

/// `data` with every `from` replaced by `to`, which must be as long, and
/// its dictionaries rebuilt.
pub fn rename(data: &[u8], from: &str, to: &str) -> Result<Vec<u8>> {
    rename_keeping(data, from, to, &[])
}

/// [`rename`], leaving each whole name in `keep` (length-prefixed and
/// zero-ended, as both formats store names) as it is.
pub fn rename_keeping(data: &[u8], from: &str, to: &str, keep: &[&str]) -> Result<Vec<u8>> {
    let (from, to) = same_length(from, to)?;
    let kept: Vec<_> = (keep.iter())
        .flat_map(|k| whole(data, k.as_bytes()))
        .collect();
    let mut out = data.to_vec();
    let mut at = 0;
    let finder = Finder::new(from);
    while let Some(i) = finder.find(&out[at..]) {
        if !kept.iter().any(|k| k.contains(&(at + i))) {
            out[at + i..at + i + to.len()].copy_from_slice(to);
        }
        at += i + to.len();
    }
    rebuilt(out)
}

/// [`rename`] of each name that is `from` whole (length-prefixed and
/// zero-ended): one that only holds it, as `Fake_Root` holds `Root`, stays.
pub fn rename_whole(data: &[u8], from: &str, to: &str) -> Result<Vec<u8>> {
    let (from, to) = same_length(from, to)?;
    let mut out = data.to_vec();
    for name in whole(data, from) {
        out[name].copy_from_slice(to);
    }
    rebuilt(out)
}

/// Both names' bytes, which must be as many.
fn same_length<'a>(from: &'a str, to: &'a str) -> Result<(&'a [u8], &'a [u8])> {
    ensure!(
        from.len() == to.len() && !from.is_empty(),
        "a rename keeps the length"
    );
    Ok((from.as_bytes(), to.as_bytes()))
}

/// Where `data` holds `name` whole: length-prefixed and zero-ended.
fn whole<'a>(data: &'a [u8], name: &'a [u8]) -> impl Iterator<Item = Range<usize>> + 'a {
    everywhere(data, name)
        .map(|i| i..i + name.len())
        .filter(|at| at.start >= 2 && key(data, at.start - 2).as_ref() == Some(at))
}

/// `out` with every dictionary rebuilt from its keys as they now read.
fn rebuilt(mut out: Vec<u8>) -> Result<Vec<u8>> {
    for dict in dicts(&out) {
        let keys: Vec<&[u8]> = dict.keys.iter().map(|k| &out[k.clone()]).collect();
        for (i, node) in dic::tree(&keys)?.into_iter().enumerate() {
            let e = dict.at + 8 + 16 * i;
            out[e..e + 8].copy_from_slice(&node.to_bytes());
        }
    }
    Ok(out)
}

/// Every place `word` starts in `data`, ones that overlap too.
fn everywhere<'a>(data: &'a [u8], word: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    let finder = Finder::new(word);
    let mut from = 0;
    std::iter::from_fn(move || {
        let i = from + finder.find(data.get(from..)?)?;
        from = i + 1;
        Some(i)
    })
}

/// A dictionary at `at`, and where each key's bytes are, root left out.
struct Dict {
    at: usize,
    keys: Vec<Range<usize>>,
}

fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().expect("4 bytes"))
}

/// The bytes of the length-prefixed, zero-ended name at `at`.
fn key(data: &[u8], at: usize) -> Option<Range<usize>> {
    let rest = data.get(at..)?;
    let len = u16::from_le_bytes(rest.get(..2)?.try_into().ok()?) as usize;
    (rest.get(2 + len) == Some(&0)).then_some(at + 2..at + 2 + len)
}

/// Every dictionary: a magic (`_DIC`, or zero in newer models), a count,
/// then a root of bit -1 and an empty name, and an entry for each key.
fn dicts(data: &[u8]) -> Vec<Dict> {
    let mut found = Vec::new();
    for at in (0..data.len().saturating_sub(24)).step_by(4) {
        let magic = &data[at..at + 4];
        if (magic != b"_DIC" && magic != [0; 4]) || u32_at(data, at + 8) != u32::MAX {
            continue;
        }
        let count = u32_at(data, at + 4) as usize;
        let end = at + 8 + 16 * (count + 1);
        if !(1..4096).contains(&count) || end > data.len() {
            continue;
        }
        let name = |i: usize| {
            let e = at + 8 + 16 * i;
            u64::from_le_bytes(data[e + 8..e + 16].try_into().expect("8 bytes")) as usize
        };
        let root = name(0);
        if root != 0 && key(data, root).is_none_or(|k| !k.is_empty()) {
            continue;
        }
        let keys: Option<Vec<_>> = (1..=count)
            .map(|i| key(data, name(i)).filter(|k| !k.is_empty()))
            .collect();
        if let Some(keys) = keys {
            found.push(Dict { at, keys });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dic::Node;

    /// A file of one dictionary over `names`, zeroed nodes, names after.
    fn file(names: &[&str]) -> Vec<u8> {
        let mut data = b"_DIC".to_vec();
        data.extend((names.len() as u32).to_le_bytes());
        let strings = 8 + 16 * (names.len() + 1);
        let mut pool = Vec::new();
        for i in 0..=names.len() {
            let at = match i {
                0 => 0,
                _ => strings + pool.len(),
            };
            data.extend([0; 8]);
            data.extend((at as u64).to_le_bytes());
            if i > 0 {
                let n = names[i - 1];
                pool.extend((n.len() as u16).to_le_bytes());
                pool.extend(n.as_bytes());
                pool.extend([0, 0]);
            }
        }
        data[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        data.extend(pool);
        data
    }

    /// The nodes of `file`'s dictionary, as it now reads.
    fn nodes(data: &[u8]) -> Vec<Node> {
        let count = u32_at(data, 4) as usize;
        (0..=count)
            .map(|i| {
                let e = 8 + 16 * i;
                let side = |at| u16::from_le_bytes([data[at], data[at + 1]]);
                Node {
                    bit: u32_at(data, e) as i32,
                    left: side(e + 4),
                    right: side(e + 6),
                }
            })
            .collect()
    }

    /// The nodes of a dictionary of one name, split at `bit`.
    fn lone(bit: i32) -> [Node; 2] {
        [(-1, 1, 0), (bit, 0, 1)].map(|(bit, left, right)| Node { bit, left, right })
    }

    #[test]
    fn every_copy_is_renamed_in_place() {
        let out = rename(b"\x02Item_A.Item_A\0Mt_Item_A_Alb", "Item_A", "Item_B").unwrap();
        assert_eq!(out, b"\x02Item_B.Item_B\0Mt_Item_B_Alb");
    }

    #[test]
    fn a_word_is_found_where_it_overlaps_itself() {
        assert_eq!(everywhere(b"aaaab", b"aa").collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(everywhere(b"ab", b"abc").count(), 0);
    }

    #[test]
    fn a_kept_name_stays_whole() {
        let data = b"\x0d\0Mt_FakeItem_A\0\x11\0Mt_FakeItem_A_Mtl\0\x12\0Mt_FakeItem_A_Mtl2\0";
        let out = rename_keeping(data, "FakeItem_A", "FakeItem_B", &["Mt_FakeItem_A_Mtl"]).unwrap();
        assert_eq!(
            out,
            b"\x0d\0Mt_FakeItem_B\0\x11\0Mt_FakeItem_A_Mtl\0\x12\0Mt_FakeItem_B_Mtl2\0"
        );
    }

    #[test]
    fn a_whole_rename_leaves_names_that_only_hold_it() {
        let out = rename_whole(&file(&["Root", "Fake_Root"]), "Root", "Soul").unwrap();
        assert_eq!(
            out,
            rename(&file(&["Soul", "Fake_Root"]), "Soul", "Soul").unwrap()
        );
    }

    #[test]
    fn a_rename_that_changes_the_length_is_refused() {
        assert!(rename(b"Item_A", "Item_A", "Item_A_B").is_err());
    }

    #[test]
    fn a_lone_name_splits_at_the_lowest_set_bit_of_its_last_byte() {
        // 't' is 0b0111_0100 and '3' is 0b0011_0011, as in a real model.
        let forest = rename(&file(&["FakeTree_Forest"]), "Forest", "Forest").unwrap();
        assert_eq!(nodes(&forest), lone(2));
        let song = rename(&file(&["FakeTree_Forest"]), "Forest", "Song03").unwrap();
        assert_eq!(nodes(&song), lone(0));
    }

    #[test]
    fn every_name_is_found_by_walking_its_bits() {
        let names = [
            "Tt_FakeItem_Medal_Forest",
            "Tt_FakeMedal_Glaze",
            "Tt_FakeMedal_Glass",
            "B",
        ];
        let data = rename(&file(&names), "Forest", "Song07").unwrap();
        let tree = nodes(&data);
        let renamed = names.map(|n| n.replace("Forest", "Song07"));
        for (i, name) in (1..).zip(&renamed) {
            assert_eq!(dic::find(&tree, name), i, "{name}");
        }
    }

    #[test]
    fn a_name_offset_near_the_top_of_memory_is_no_key() {
        let data = [2, 0, b'a', b'b', 0];
        assert_eq!(key(&data, 0), Some(2..4));
        for at in [usize::MAX, usize::MAX - 1, 5] {
            assert_eq!(key(&data, at), None);
        }
    }
}
