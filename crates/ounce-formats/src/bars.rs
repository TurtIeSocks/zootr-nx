//! BARS sound banks: a file count at 0x0C, the crc32 of each file's name
//! (sorted), then each file's AMTA and BWAV offsets, the BWAV's -1 for a
//! file with no audio here. The AMTAs follow in that order, then the BWAVs,
//! each at a multiple of 64. An AMTA ends with its file's name, at 0x24
//! plus the offset there: the name of the stream the file plays, when its
//! BWAV is only a prefetch (flag 1 at 0x0C).
//!
//! The music bank also holds a second sorted hash list (a count, then
//! hashes: 95 of its 347 files) between the table and the first AMTA. What
//! it marks isn't known: it's kept as it is, and a file [`add`] adds stays
//! out of it. An AMTA holds its name's crc32 at 0x28.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};

use crate::crc32::crc32;
use crate::reader::{Reader, until_nul};

const MAGIC: &[u8; 4] = b"BARS";
const HASHES: usize = 0x10;

/// One file of a bank: its name's crc32, its AMTA's offset and its BWAV's
/// (`None` when its audio isn't here).
struct File {
    hash: u32,
    amta: usize,
    wav: Option<usize>,
}

struct Bank<'a> {
    data: &'a [u8],
    files: Vec<File>,
    /// Where every AMTA and BWAV starts, and the bank's end, in order.
    starts: Vec<usize>,
}

impl<'a> Bank<'a> {
    fn new(data: &'a [u8]) -> Result<Self> {
        ensure!(data.starts_with(MAGIC), "not a BARS");
        let r = Reader(data);
        let count = r.offset(0x0C)?;
        let table = HASHES + 4 * count;
        let files = (0..count)
            .map(|i| {
                let wav = r.u32(table + 8 * i + 4)?;
                Ok(File {
                    hash: r.u32(HASHES + 4 * i)?,
                    amta: r.offset(table + 8 * i)?,
                    wav: (wav != u32::MAX).then_some(wav as usize),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut starts: Vec<usize> = files.iter().map(|f| f.amta).collect();
        starts.extend(files.iter().filter_map(|f| f.wav));
        starts.push(data.len());
        starts.sort();
        Ok(Self {
            data,
            files,
            starts,
        })
    }

    /// The bytes from `at` to the next file's start.
    fn blob(&self, at: usize) -> Result<&'a [u8]> {
        let end = self.starts.get(self.starts.partition_point(|&s| s <= at));
        (end.and_then(|&end| self.data.get(at..end)))
            .ok_or_else(|| anyhow::anyhow!("BARS cut short at {at:#x}"))
    }

    /// A file's AMTA, by the size it gives at 0x08.
    fn amta(&self, file: &File) -> Result<&'a [u8]> {
        let size = Reader(self.data).offset(file.amta + 8)?;
        (self.blob(file.amta)?.get(..size)).ok_or_else(|| anyhow::anyhow!("AMTA cut short"))
    }

    /// `file` as it is, to lay out again.
    fn kept(&self, file: &File) -> Result<Laid<'a>> {
        Ok(Laid {
            hash: file.hash,
            amta: self.amta(file)?.to_vec(),
            wav: self.wav(file)?,
        })
    }

    fn wav(&self, file: &File) -> Result<Option<&'a [u8]>> {
        let Some(at) = file.wav else {
            return Ok(None);
        };
        let data = self.blob(at)?;
        ensure!(data.starts_with(b"BWAV"), "no BWAV at {at:#x}");
        Ok(Some(data))
    }
}

/// The BWAV the bank holds for `name`, to the next file (a BWAV's offsets
/// are its own). None when the bank has no audio by that name.
pub fn bwav<'a>(bank: &'a [u8], name: &str) -> Result<Option<&'a [u8]>> {
    let bank = Bank::new(bank)?;
    match (bank.files).binary_search_by_key(&crc32(name.as_bytes()), |f| f.hash) {
        Ok(i) => bank.wav(&bank.files[i]),
        Err(_) => Ok(None),
    }
}

/// `name`'s [`crate::amta`].
pub fn amta<'a>(bank: &'a [u8], name: &str) -> Result<&'a [u8]> {
    let bank = Bank::new(bank)?;
    let hash = crc32(name.as_bytes());
    let file = (bank.files.iter()).find(|f| f.hash == hash);
    bank.amta(file.with_context(|| format!("the bank has no {name}"))?)
}

/// The bank with `new` AMTAs, each by its file's name, their audio as it was.
pub fn with_amtas(bank: &[u8], new: &HashMap<&str, Vec<u8>>) -> Result<Vec<u8>> {
    let parsed = Bank::new(bank)?;
    let mut new: HashMap<u32, &Vec<u8>> = (new.iter())
        .map(|(name, amta)| (crc32(name.as_bytes()), amta))
        .collect();
    let files = (parsed.files.iter())
        .map(|file| {
            let mut kept = parsed.kept(file)?;
            if let Some(amta) = new.remove(&file.hash) {
                kept.amta = amta.clone();
            }
            Ok(kept)
        })
        .collect::<Result<_>>()?;
    ensure!(new.is_empty(), "an AMTA for a file the bank lacks");
    lay(&parsed, files)
}

/// Every file's name, from its AMTA, in the bank's order.
pub fn names(bank: &[u8]) -> Result<Vec<String>> {
    let bank = Bank::new(bank)?;
    (bank.files.iter())
        .map(|f| {
            let amta = bank.blob(f.amta)?;
            let at = 0x24 + Reader(amta).offset(0x24)?;
            let name = amta.get(at..).filter(|n| !n.is_empty());
            let name = name.context("a name past its AMTA")?;
            Ok(String::from_utf8_lossy(until_nul(name)).into_owned())
        })
        .collect()
}

/// A file's new audio: another file's BWAV, and that file's name, so a
/// prefetch streams the rest of its own clip.
#[derive(Clone, Copy)]
pub struct Swap<'a> {
    pub wav: &'a [u8],
    pub name: &'a str,
}

/// The bank with some files' audio swapped: `new` gives a file, by its
/// name's crc32, a [`Swap`], or None to keep its own. Each file keeps its
/// place and its hash, which the game looks it up by.
pub fn rebuild<'a>(bank: &'a [u8], new: impl Fn(u32) -> Option<Swap<'a>>) -> Result<Vec<u8>> {
    let parsed = Bank::new(bank)?;
    let mut files = vec![];
    for file in &parsed.files {
        files.push(match new(file.hash) {
            None => parsed.kept(file)?,
            Some(swap) => Laid {
                hash: file.hash,
                amta: named(parsed.amta(file)?, swap.name, None)?,
                wav: parsed.wav(file)?.map(|_| swap.wav),
            },
        });
    }
    lay(&parsed, files)
}

/// A file [`add`] adds: its name, the AMTA of a file of the same kind in
/// the bank (`like`, a name) to give it, and its head ([`crate::bwav::head`]).
pub struct New<'a> {
    pub name: &'a str,
    pub like: &'a str,
    pub head: &'a [u8],
}

/// The bank with `new` files added, each in its hash's sorted place, with
/// `like`'s AMTA renamed to it. The files already there stay as they were.
pub fn add(bank: &[u8], new: &[New]) -> Result<Vec<u8>> {
    let parsed = Bank::new(bank)?;
    let kept = parsed.files.iter().map(|file| parsed.kept(file));
    let mut files = kept.collect::<Result<Vec<_>>>()?;
    for n in new {
        let hash = crc32(n.name.as_bytes());
        ensure!(
            files.iter().all(|f| f.hash != hash),
            "the bank already has a file hashed as {}",
            n.name
        );
        let like_hash = crc32(n.like.as_bytes());
        let like = (parsed.files.iter())
            .find(|f| f.hash == like_hash)
            .ok_or_else(|| anyhow::anyhow!("the bank has no {}", n.like))?;
        let amta = named(parsed.amta(like)?, n.name, Some(hash))?;
        files.push(Laid {
            hash,
            amta,
            wav: Some(n.head),
        });
    }
    files.sort_by_key(|f| f.hash);
    lay(&parsed, files)
}

/// `amta` naming `name` at its end, its size fixed, and its name's hash at
/// 0x28 set to `hash` when one is given.
fn named(amta: &[u8], name: &str, hash: Option<u32>) -> Result<Vec<u8>> {
    let own = 0x24 + Reader(amta).offset(0x24)?;
    ensure!((0x2C..=amta.len()).contains(&own), "AMTA cut short");
    let mut out = amta[..own].to_vec();
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    out.resize(out.len().next_multiple_of(4), 0);
    let size = out.len() as u32;
    out[8..12].copy_from_slice(&size.to_le_bytes());
    if let Some(hash) = hash {
        out[0x28..0x2C].copy_from_slice(&hash.to_le_bytes());
    }
    Ok(out)
}

/// One file as [`lay`] writes it.
struct Laid<'a> {
    hash: u32,
    amta: Vec<u8>,
    wav: Option<&'a [u8]>,
}

/// `files`, sorted by hash, laid out as the game's banks are: `bank`'s
/// header and what sits between its table and its first AMTA, then the
/// hashes and table, the AMTAs, and the BWAVs each on a 64-byte line.
fn lay(bank: &Bank, files: Vec<Laid>) -> Result<Vec<u8>> {
    let old_table = HASHES + 12 * bank.files.len();
    let first = (bank.files.iter().map(|f| f.amta).min()).unwrap_or(old_table);
    let n = files.len();
    let table = HASHES + 4 * n;
    let mut out = bank.data[..HASHES].to_vec();
    out[0x0C..0x10].copy_from_slice(&(n as u32).to_le_bytes());
    out.extend(files.iter().flat_map(|f| f.hash.to_le_bytes()));
    out.resize(table + 8 * n, 0);
    let between = (bank.data.get(old_table..first))
        .ok_or_else(|| anyhow::anyhow!("an AMTA at {first:#x}, inside the BARS table"))?;
    out.extend_from_slice(between);
    let mut amtas = vec![];
    for file in &files {
        amtas.push(out.len() as u32);
        out.extend_from_slice(&file.amta);
    }
    // Files that share one BWAV in `bank` (the game's shops share a song)
    // keep sharing it: the same bytes, by where they sit, are laid once.
    let (mut wavs, mut laid) = (vec![], HashMap::new());
    for file in &files {
        let Some(wav) = file.wav else {
            wavs.push(u32::MAX);
            continue;
        };
        let at = *laid.entry((wav.as_ptr(), wav.len())).or_insert_with(|| {
            out.resize(out.len().next_multiple_of(64), 0);
            let at = out.len() as u32;
            out.extend_from_slice(wav);
            at
        });
        wavs.push(at);
    }
    for (i, (amta, wav)) in amtas.into_iter().zip(wavs).enumerate() {
        out[table + 8 * i..][..4].copy_from_slice(&amta.to_le_bytes());
        out[table + 8 * i + 4..][..4].copy_from_slice(&wav.to_le_bytes());
    }
    let size = out.len() as u32;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_finds_its_bwav_and_a_streamed_one_finds_none() {
        let (a, b) = (crc32(b"Fake_A"), crc32(b"Fake_B"));
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        let mut bank = b"BARS\0\0\0\0\xff\xfe\x02\x01".to_vec();
        bank.extend(2u32.to_le_bytes());
        bank.extend([lo, hi].iter().flat_map(|h| h.to_le_bytes()));
        let wav = 0x10 + 8 + 16;
        let (lo_at, hi_at) = if a < b {
            (wav, u32::MAX)
        } else {
            (u32::MAX, wav)
        };
        for at in [lo_at, hi_at] {
            bank.extend(0u32.to_le_bytes());
            bank.extend(at.to_le_bytes());
        }
        bank.extend(b"BWAV rest");
        assert_eq!(bwav(&bank, "Fake_A").unwrap(), Some(&b"BWAV rest"[..]));
        assert_eq!(bwav(&bank, "Fake_B").unwrap(), None);
        assert_eq!(bwav(&bank, "Fake_C").unwrap(), None);
    }

    /// A bank of `files` (name, BWAV), each AMTA ending with its name,
    /// laid out as the game's are.
    fn fake_bank(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut files: Vec<_> = (files.iter())
            .map(|(n, w)| (crc32(n.as_bytes()), *n, *w))
            .collect();
        files.sort();
        let n = files.len();
        let mut bank = b"BARS\0\0\0\0\xff\xfe\x02\x01".to_vec();
        bank.extend((n as u32).to_le_bytes());
        bank.extend(files.iter().flat_map(|(h, ..)| h.to_le_bytes()));
        let table = bank.len();
        bank.resize(table + 8 * n, 0);
        for (i, (_, name, _)) in files.iter().enumerate() {
            let at = bank.len();
            bank[table + 8 * i..][..4].copy_from_slice(&(at as u32).to_le_bytes());
            bank.extend(b"AMTA\xff\xfe\0\x05");
            bank.resize(at + 0x24, 0);
            // The name 0x38 past 0x24, as the game's are: the fields
            // between hold its hash (0x28) and loudness.
            bank.extend(0x38u32.to_le_bytes());
            bank.resize(at + 0x24 + 0x38, 0);
            bank.extend(name.as_bytes());
            bank.push(0);
            bank.resize(bank.len().next_multiple_of(4), 0);
            let size = (bank.len() - at) as u32;
            bank[at + 8..][..4].copy_from_slice(&size.to_le_bytes());
        }
        for (i, (.., wav)) in files.iter().enumerate() {
            bank.resize(bank.len().next_multiple_of(64), 0);
            let here = bank.len() as u32;
            bank[table + 8 * i + 4..][..4].copy_from_slice(&here.to_le_bytes());
            bank.extend_from_slice(wav);
        }
        let size = bank.len() as u32;
        bank[4..8].copy_from_slice(&size.to_le_bytes());
        bank
    }

    #[test]
    fn a_swap_gives_one_file_new_audio_and_a_name_and_the_rest_stay() {
        let bank = fake_bank(&[("Fake_A", b"BWAV short"), ("Fake_B", b"BWAV b")]);
        let long = b"BWAV a much longer take than before".to_vec();
        let a = crc32(b"Fake_A");
        let swap = Swap {
            wav: &long,
            name: "Fake_Donor_With_A_Long_Name",
        };
        let out = rebuild(&bank, |h| (h == a).then_some(swap)).unwrap();
        // A blob runs to the next one, its padding with it.
        assert!(bwav(&out, "Fake_A").unwrap().unwrap().starts_with(&long));
        assert!(
            bwav(&out, "Fake_B")
                .unwrap()
                .unwrap()
                .starts_with(b"BWAV b")
        );
        let mut names = names(&out).unwrap();
        names.sort();
        assert_eq!(names, ["Fake_B", "Fake_Donor_With_A_Long_Name"]);
        assert_eq!(Reader(&out).offset(4).unwrap(), out.len());
        let unchanged = rebuild(&bank, |_| None).unwrap();
        let added = add(&unchanged, &[]).unwrap();
        assert_eq!(added, bank, "adding nothing changes nothing");
        assert_eq!(
            unchanged, bank,
            "a bank given nothing new comes back as it was"
        );
    }

    #[test]
    fn an_added_file_takes_its_sorted_place_and_a_renamed_amta() {
        let bank = fake_bank(&[("Fake_A", b"BWAV a"), ("Fake_B", b"BWAV b")]);
        let head = b"BWAV new head".to_vec();
        let new = New {
            name: "Fake_Custom_Song",
            like: "Fake_B",
            head: &head,
        };
        let out = add(&bank, &[new]).unwrap();
        assert_eq!(Reader(&out).u32(0x0C).unwrap(), 3);
        let hashes: Vec<u32> = (0..3)
            .map(|i| Reader(&out).u32(HASHES + 4 * i).unwrap())
            .collect();
        assert!(hashes.is_sorted(), "{hashes:x?}");
        assert!(
            bwav(&out, "Fake_Custom_Song")
                .unwrap()
                .unwrap()
                .starts_with(&head)
        );
        assert!(
            bwav(&out, "Fake_A")
                .unwrap()
                .unwrap()
                .starts_with(b"BWAV a")
        );
        let mut names = names(&out).unwrap();
        names.sort();
        assert_eq!(names, ["Fake_A", "Fake_B", "Fake_Custom_Song"]);
        let parsed = Bank::new(&out).unwrap();
        let file = (parsed.files.iter())
            .find(|f| f.hash == crc32(b"Fake_Custom_Song"))
            .unwrap();
        let amta = parsed.amta(file).unwrap();
        assert_eq!(Reader(amta).u32(0x28).unwrap(), crc32(b"Fake_Custom_Song"));
        assert_eq!(Reader(&out).offset(4).unwrap(), out.len());
        let twice = New {
            name: "Fake_A",
            like: "Fake_B",
            head: &head,
        };
        assert!(
            add(&bank, &[twice]).is_err(),
            "a name the bank has is refused"
        );
    }

    #[test]
    fn a_bank_cut_short_is_refused() {
        let good = fake_bank(&[("Fake_A", b"BWAV a")]);
        assert_eq!(names(&good).unwrap(), ["Fake_A"]);
        // The first AMTA said to sit past the end.
        let table = HASHES + 4;
        let mut far = good.clone();
        far[table..table + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(names(&far).is_err());
        assert!(rebuild(&far, |_| None).is_err());
        // Its name said to sit past its own end.
        let at = Reader(&good).offset(table).unwrap();
        let mut nameless = good.clone();
        nameless[at + 0x24..at + 0x28].copy_from_slice(&0xffffu32.to_le_bytes());
        let swap = Swap {
            wav: b"BWAV b",
            name: "Fake_B",
        };
        assert!(rebuild(&nameless, |_| Some(swap)).is_err());
        assert!(names(&nameless).is_err());
        // Or right at it.
        let bank = Bank::new(&good).unwrap();
        let end = bank.blob(bank.files[0].amta).unwrap().len() as u32 - 0x24;
        nameless[at + 0x24..at + 0x28].copy_from_slice(&end.to_le_bytes());
        assert!(names(&nameless).is_err());
        // And before the table it should follow.
        let mut early = good;
        early[table..table + 4].copy_from_slice(&0u32.to_le_bytes());
        assert!(rebuild(&early, |_| None).is_err());
    }
}
