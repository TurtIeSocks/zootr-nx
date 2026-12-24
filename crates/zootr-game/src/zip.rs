//! Zips. Reads the ones Archipelago and the music packs come in: stored or
//! deflated, found through the central directory, over 4 GB too. Writes the
//! bug report's with [`Builder`]: every file deflated, buffered whole, none
//! of it over 4 GB.

use std::collections::HashMap;
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::crc32;

const END: u32 = 0x0605_4b50;
const ENTRY: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;
/// The end record of a zip over 4 GB, and what says where it is.
const WIDE_END: u32 = 0x0606_4b50;
const LOCATOR: u32 = 0x0706_4b50;

fn u16_at(data: &[u8], at: usize) -> Result<usize> {
    let b = data.get(at..at + 2).context("the zip ends early")?;
    Ok(u16::from_le_bytes([b[0], b[1]]).into())
}

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    let b = data.get(at..at + 4).context("the zip ends early")?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn u64_at(data: &[u8], at: usize) -> Result<u64> {
    let b = data.get(at..at + 8).context("the zip ends early")?;
    Ok(u64::from_le_bytes(b.try_into()?))
}

/// Every file in the zip, by name.
pub fn files(data: &[u8]) -> Result<HashMap<String, Vec<u8>>> {
    let mut zip = Archive::open(Cursor::new(data))?;
    (zip.names.clone().into_iter())
        .map(|name| {
            let file = zip.read(&name)?;
            Ok((name, file))
        })
        .collect()
}

/// A zip open for reading: its directory at once, a file when it's asked for.
pub struct Archive<R> {
    from: R,
    /// How long the zip is.
    len: u64,
    /// Its files' names, in its own order.
    pub names: Vec<String>,
    entries: HashMap<String, Entry>,
}

/// A file as the zip's directory lists it.
struct Entry {
    flags: usize,
    method: usize,
    crc: u32,
    packed: u64,
    size: u64,
    /// Where its local header starts.
    local: u64,
}

impl<R: Read + Seek> Archive<R> {
    pub fn open(mut from: R) -> Result<Self> {
        let len = from.seek(SeekFrom::End(0))?;
        // The end record sits in the last 22 bytes, before a comment of up to
        // 64k. A zip over 4 GB has a locator in the 20 bytes ahead of it.
        let first = len.saturating_sub(20 + 22 + 0xffff);
        let tail = part(&mut from, len, first, len - first)?;
        let end = (0..=tail.len().saturating_sub(22))
            .rev()
            .find(|&at| u32_at(&tail, at).is_ok_and(|s| s == END))
            .context("not a zip")?;
        let mut count = u16_at(&tail, end + 10)? as u64;
        let mut directory = u64::from(u32_at(&tail, end + 16)?);
        let locator = end.checked_sub(20);
        if let Some(at) = locator.filter(|&at| u32_at(&tail, at).is_ok_and(|s| s == LOCATOR)) {
            let record = part(&mut from, len, u64_at(&tail, at + 8)?, 56)?;
            ensure!(u32_at(&record, 0)? == WIDE_END, "a broken zip directory");
            count = u64_at(&record, 32)?;
            directory = u64_at(&record, 48)?;
        }

        let end = first + end as u64;
        let listed = end.checked_sub(directory).context("the zip ends early")?;
        let listed = part(&mut from, len, directory, listed)?;
        let (mut names, mut entries, mut at) = (vec![], HashMap::new(), 0);
        for _ in 0..count {
            let (name, entry, next) = entry(&listed, at)?;
            if entries.insert(name.clone(), entry).is_none() {
                names.push(name);
            }
            at = next;
        }
        Ok(Self {
            from,
            len,
            names,
            entries,
        })
    }

    /// How large the file `name` is unpacked, by the directory.
    pub fn size(&self, name: &str) -> Option<u64> {
        self.entries.get(name).map(|e| e.size)
    }

    /// The file `name`, unpacked.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>> {
        let entry = (self.entries.get(name)).with_context(|| format!("no {name} in the zip"))?;
        ensure!(entry.flags & 1 == 0, "{name} is encrypted");
        let local = part(&mut self.from, self.len, entry.local, 30)?;
        ensure!(u32_at(&local, 0)? == LOCAL, "a broken zip entry for {name}");
        let start = entry.local + 30 + (u16_at(&local, 26)? + u16_at(&local, 28)?) as u64;
        within(self.len, start, entry.packed)?;
        self.from.seek(SeekFrom::Start(start))?;
        let raw = (&mut self.from).take(entry.packed);
        let file = match entry.method {
            0 => read_capped(raw, entry.size, entry.packed)?,
            // Deflate packs at most 1032 to one.
            8 => read_capped(
                flate2::read::DeflateDecoder::new(raw),
                entry.size,
                entry.packed.saturating_mul(1032),
            )?,
            m => bail!("{name} is packed with method {m}, which isn't read"),
        };
        ensure!(
            file.len() as u64 == entry.size,
            "{name} unpacked to the wrong size"
        );
        ensure!(crc32(&file) == entry.crc, "{name} is damaged");
        Ok(file)
    }
}

/// Fails unless `size` bytes from `start` lie within a zip `len` long.
fn within(len: u64, start: u64, size: u64) -> Result<()> {
    let ends = start.checked_add(size).is_some_and(|end| end <= len);
    ensure!(ends, "the zip ends early");
    Ok(())
}

/// The `size` bytes from `start` of the zip `from`, which is `len` long.
fn part(from: &mut (impl Read + Seek), len: u64, start: u64, size: u64) -> Result<Vec<u8>> {
    within(len, start, size)?;
    from.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![0; usize::try_from(size)?];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// The file listed at `at` in the zip's `directory`, by name, and where the
/// next one is.
fn entry(directory: &[u8], at: usize) -> Result<(String, Entry, usize)> {
    ensure!(u32_at(directory, at)? == ENTRY, "a broken zip directory");
    let long = |field: usize| u32_at(directory, at + field).map(u64::from);
    let name = at + 46;
    let extra = name + u16_at(directory, at + 28)?;
    let comment = extra + u16_at(directory, at + 30)?;
    let next = comment + u16_at(directory, at + 32)?;
    let mut entry = Entry {
        flags: u16_at(directory, at + 8)?,
        method: u16_at(directory, at + 10)?,
        crc: u32_at(directory, at + 16)?,
        packed: long(20)?,
        size: long(24)?,
        local: long(42)?,
    };
    // A zip over 4 GB fills the fields that are too short, and has the real
    // ones in this order in the extra field numbered 1.
    let extras = (directory.get(extra..comment)).context("the zip ends early")?;
    let mut wide = extra_field(extras, 1);
    for field in [&mut entry.size, &mut entry.packed, &mut entry.local] {
        if *field == u64::from(u32::MAX) {
            *field = u64_at(wide, 0)?;
            wide = &wide[8..];
        }
    }
    let name = (directory.get(name..extra)).context("the zip ends early")?;
    Ok((name_of(name), entry, next))
}

/// What the field numbered `id` holds among a file's `extras`, empty when
/// it isn't there.
fn extra_field(mut extras: &[u8], id: usize) -> &[u8] {
    while let (Ok(found), Ok(len)) = (u16_at(extras, 0), u16_at(extras, 2)) {
        let (field, rest) = extras[4..].split_at(len.min(extras.len() - 4));
        if found == id {
            return field;
        }
        extras = rest;
    }
    &[]
}

/// The characters DOS numbered 128 and up, which old zip programs still name
/// files in.
const DOS: &str = "\
    ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐\
    └┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// A file's name: UTF-8, or DOS's characters when it isn't that.
fn name_of(bytes: &[u8]) -> String {
    let dos = |&b: &u8| match b.checked_sub(128) {
        Some(high) => DOS.chars().nth(high.into()).unwrap_or_default(),
        None => b.into(),
    };
    (std::str::from_utf8(bytes)).map_or_else(|_| bytes.iter().map(dos).collect(), str::to_owned)
}

/// Read `from` up to one byte past `size`. The sizes come from the file,
/// so a lying one stops there, which is enough to call it wrong, instead
/// of filling memory. `most` bounds what's reserved up front.
fn read_capped(from: impl Read, size: u64, most: u64) -> Result<Vec<u8>> {
    let mut file = Vec::with_capacity(usize::try_from(size.min(most))?);
    from.take(size.saturating_add(1)).read_to_end(&mut file)?;
    Ok(file)
}

/// Builds a zip in memory: every file whole, all deflated when it is
/// written out. The bug report's zips are small — logs, saves, JSON — so
/// buffering costs nothing and keeps the writer to one pass with no data
/// descriptors.
#[derive(Default)]
pub struct Builder {
    entries: Vec<(String, Vec<u8>)>,
}

impl Builder {
    /// An empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `data` as the file `name`.
    pub fn add(&mut self, name: String, data: Vec<u8>) {
        self.entries.push((name, data));
    }

    /// Writes the zip to `out`: each file's local header and deflated
    /// data, then the central directory and the end record. The times are
    /// zero, so the same files give the same zip. No zip64: at most
    /// 65535 files, each under 4 GB.
    pub fn write(&self, mut out: impl Write) -> Result<()> {
        ensure!(
            self.entries.len() <= usize::from(u16::MAX),
            "more than 65535 files in a zip"
        );
        let mut directory = Vec::new();
        let mut offset = 0u32;
        for (name, data) in &self.entries {
            let packed = deflate(data)?;
            let crc = crc32(data);
            let name = name.as_bytes();
            let (packed_len, size) = (
                u32::try_from(packed.len()).context("a packed file is over 4 GB")?,
                u32::try_from(data.len()).context("a file is over 4 GB")?,
            );
            out.write_all(&LOCAL.to_le_bytes())?;
            out.write_all(&[20, 0])?; // version 2.0, for deflate
            out.write_all(&0x0800u16.to_le_bytes())?; // the name is UTF-8
            out.write_all(&8u16.to_le_bytes())?; // deflate
            out.write_all(&0u16.to_le_bytes())?; // time 00:00:00
            out.write_all(&0x0021u16.to_le_bytes())?; // date 1980-01-01
            out.write_all(&crc.to_le_bytes())?;
            out.write_all(&packed_len.to_le_bytes())?;
            out.write_all(&size.to_le_bytes())?;
            out.write_all(&(name.len() as u16).to_le_bytes())?;
            out.write_all(&0u16.to_le_bytes())?; // no extra field
            out.write_all(name)?;
            out.write_all(&packed)?;

            directory.extend_from_slice(&ENTRY.to_le_bytes());
            directory.extend_from_slice(&0x031Eu16.to_le_bytes()); // made by Unix, 3.0
            directory.extend_from_slice(&[20, 0]); // version 2.0
            directory.extend_from_slice(&0x0800u16.to_le_bytes()); // the name is UTF-8
            directory.extend_from_slice(&8u16.to_le_bytes()); // deflate
            directory.extend_from_slice(&0u16.to_le_bytes()); // time 00:00:00
            directory.extend_from_slice(&0x0021u16.to_le_bytes()); // date 1980-01-01
            directory.extend_from_slice(&crc.to_le_bytes());
            directory.extend_from_slice(&packed_len.to_le_bytes());
            directory.extend_from_slice(&size.to_le_bytes());
            directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
            directory.extend_from_slice(&[0; 6]); // extra, comment, disk number
            directory.extend_from_slice(&[0; 2]); // internal attributes
            directory.extend_from_slice(&(0o100_644u32 << 16).to_le_bytes()); // a regular file
            directory.extend_from_slice(&offset.to_le_bytes());
            directory.extend_from_slice(name);
            offset += 30 + name.len() as u32 + packed_len;
        }
        out.write_all(&directory)?;
        out.write_all(&END.to_le_bytes())?;
        out.write_all(&[0; 4])?; // both disks 0
        out.write_all(&(self.entries.len() as u16).to_le_bytes())?;
        out.write_all(&(self.entries.len() as u16).to_le_bytes())?;
        out.write_all(&(directory.len() as u32).to_le_bytes())?;
        out.write_all(&offset.to_le_bytes())?; // the directory starts here
        out.write_all(&0u16.to_le_bytes())?; // no comment
        Ok(())
    }
}

/// `data` raw-deflated, as zip's method 8 wants.
fn deflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut packed = Vec::new();
    let mut enc = flate2::write::DeflateEncoder::new(&mut packed, flate2::Compression::default());
    enc.write_all(data)?;
    enc.finish()?;
    Ok(packed)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A zip of one file named `a`, as `method` packs `packed`, claiming
    /// `size` bytes unpacked that sum to `crc`.
    fn one_file(method: u16, packed: &[u8], size: u32, crc: u32) -> Vec<u8> {
        let le16 = |v: u16| v.to_le_bytes();
        let le32 = |v: u32| v.to_le_bytes();
        let len = u32::try_from(packed.len()).unwrap();
        let mut zip = Vec::new();
        zip.extend(le32(LOCAL));
        zip.extend([0; 4]);
        zip.extend(le16(method));
        zip.extend([0; 8]);
        zip.extend(le32(len));
        zip.extend(le32(size));
        zip.extend(le16(1));
        zip.extend(le16(0));
        zip.push(b'a');
        zip.extend(packed);
        let directory = u32::try_from(zip.len()).unwrap();
        zip.extend(le32(ENTRY));
        zip.extend([0; 6]);
        zip.extend(le16(method));
        zip.extend([0; 4]);
        zip.extend(le32(crc));
        zip.extend(le32(len));
        zip.extend(le32(size));
        zip.extend(le16(1));
        zip.extend([0; 12]);
        zip.extend(le32(0));
        zip.push(b'a');
        let directory_len = u32::try_from(zip.len()).unwrap() - directory;
        zip.extend(le32(END));
        zip.extend([0; 4]);
        zip.extend(le16(1));
        zip.extend(le16(1));
        zip.extend(le32(directory_len));
        zip.extend(le32(directory));
        zip.extend(le16(0));
        zip
    }

    fn deflate(data: &[u8]) -> Vec<u8> {
        let mut enc =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(data).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn a_stored_and_a_deflated_file_read_back() {
        let stored = files(&one_file(0, b"hi", 2, crc32(b"hi"))).unwrap();
        assert_eq!(stored["a"], b"hi");
        let data = [7u8; 300];
        let deflated = files(&one_file(8, &deflate(&data), 300, crc32(&data))).unwrap();
        assert_eq!(deflated["a"], data);
    }

    #[test]
    fn a_zip_pointing_past_its_end_is_refused() {
        let zip = one_file(0, b"hi", 2, crc32(b"hi"));
        let directory = zip.len() - 22 - 47;
        let past = u32::try_from(zip.len()).unwrap().to_le_bytes();
        // The directory, a packed size and a local header, each past the end.
        for at in [zip.len() - 6, directory + 20, directory + 42] {
            let mut bad = zip.clone();
            bad[at..at + 4].copy_from_slice(&past);
            let message = format!("{:#}", files(&bad).unwrap_err());
            assert!(message.contains("ends early"), "field at {at}: {message}");
        }
        // Cut anywhere, the end record goes with it.
        for len in 0..zip.len() {
            assert!(files(&zip[..len]).is_err(), "cut at {len}");
        }
    }

    #[test]
    fn a_file_that_unpacks_past_its_size_is_refused() {
        let zip = one_file(8, &deflate(&[7u8; 4096]), 10, 0);
        let message = format!("{:#}", files(&zip).unwrap_err());
        assert!(message.contains("wrong size"), "{message}");
    }

    /// Endless sevens, failing once asked for more than `most`.
    struct Endless {
        given: usize,
        most: usize,
    }

    impl Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.given += buf.len();
            if self.given > self.most {
                return Err(std::io::Error::other("read past the cap"));
            }
            buf.fill(7);
            Ok(buf.len())
        }
    }

    #[test]
    fn a_read_stops_one_byte_past_its_size() {
        let file = read_capped(Endless { given: 0, most: 11 }, 10, u64::MAX).unwrap();
        assert_eq!(file.len(), 11);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let zip = one_file(0, b"ho", 2, crc32(b"hi"));
        let message = format!("{:#}", files(&zip).unwrap_err());
        assert_eq!(message, "a is damaged");
    }

    #[test]
    fn an_encrypted_file_is_refused() {
        let mut zip = one_file(0, b"hi", 2, crc32(b"hi"));
        let directory = zip.len() - 22 - 47;
        zip[directory + 8] = 1;
        let message = format!("{:#}", files(&zip).unwrap_err());
        assert_eq!(message, "a is encrypted");
    }

    /// A zip in memory that counts the bytes read from it.
    struct Counted<'a>(Cursor<&'a [u8]>, usize);

    impl Read for Counted<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.0.read(buf)?;
            self.1 += n;
            Ok(n)
        }
    }

    impl Seek for Counted<'_> {
        fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
            self.0.seek(to)
        }
    }

    #[test]
    fn a_file_is_read_without_the_others() {
        // Noise, which deflate leaves about as large.
        let noise = |seed: u32| -> Vec<u8> {
            let mut at = seed;
            let mut next = || {
                at = at.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (at >> 24) as u8
            };
            (0..1 << 20).map(|_| next()).collect()
        };
        let mut zip = Builder::new();
        zip.add("z".to_owned(), noise(1));
        zip.add("a".to_owned(), noise(2));
        zip.add("small".to_owned(), b"hi".to_vec());
        let mut bytes = Vec::new();
        zip.write(&mut bytes).unwrap();
        let mut zip = Archive::open(Counted(Cursor::new(&bytes), 0)).unwrap();
        assert_eq!(zip.names, ["z", "a", "small"]);
        assert_eq!(zip.size("a"), Some(1 << 20));
        assert_eq!(zip.size("gone"), None);
        assert_eq!(zip.read("small").unwrap(), b"hi");
        // The end of the zip is read for its directory, and nothing before it.
        assert!(zip.from.1 < 100_000, "{} bytes read", zip.from.1);
        assert_eq!(zip.read("z").unwrap(), noise(1));
        let message = format!("{:#}", zip.read("gone").unwrap_err());
        assert_eq!(message, "no gone in the zip");
    }

    /// [`one_file`] with every size and place in the wide fields a zip over
    /// 4 GB has, the short ones full.
    fn wide(data: &[u8]) -> Vec<u8> {
        let zip = one_file(0, data, data.len() as u32, crc32(data));
        let end = zip.len() - 22;
        let directory = end - 47;
        let le64 = |v: usize| (v as u64).to_le_bytes();
        let mut out = zip[..end].to_vec();
        out[directory + 20..directory + 28].fill(0xff);
        out[directory + 42..directory + 46].fill(0xff);
        // Another program's field first, then the wide one: size, packed, place.
        let extra = [
            &[9, 9, 2, 0, 7, 7][..],
            &[1, 0, 24, 0],
            &le64(data.len()),
            &le64(data.len()),
            &le64(0),
        ]
        .concat();
        out[directory + 30] = extra.len() as u8;
        out.extend(extra);
        let wide_end = out.len();
        out.extend(WIDE_END.to_le_bytes());
        out.extend(le64(44));
        out.extend([0; 12]);
        out.extend(le64(1));
        out.extend(le64(1));
        out.extend(le64(wide_end - directory));
        out.extend(le64(directory));
        out.extend(LOCATOR.to_le_bytes());
        out.extend([0; 4]);
        out.extend(le64(wide_end));
        out.extend([1, 0, 0, 0]);
        out.extend(END.to_le_bytes());
        out.extend([0; 4]);
        out.extend([0xff; 12]);
        out.extend([0; 2]);
        out
    }

    #[test]
    fn a_zip_with_wide_fields_reads_back() {
        let zip = wide(b"hi");
        assert_eq!(files(&zip).unwrap()["a"], b"hi");
        for len in 0..zip.len() {
            assert!(files(&zip[..len]).is_err(), "cut at {len}");
        }
    }

    #[test]
    fn a_wide_place_past_the_end_is_refused() {
        let zip = wide(b"hi");
        let locator = zip.len() - 22 - 20;
        let record = locator - 56;
        // The file's place, the directory's and the wide record's own.
        for at in [record - 8, record + 48, locator + 8] {
            let mut bad = zip.clone();
            bad[at..at + 8].fill(0xff);
            let message = format!("{:#}", files(&bad).unwrap_err());
            assert!(message.contains("ends early"), "field at {at}: {message}");
        }
    }

    #[test]
    fn a_name_that_isnt_utf8_is_read_as_dos_wrote_it() {
        assert_eq!(name_of("Chant é".as_bytes()), "Chant é");
        assert_eq!(name_of(b"Chant \x82"), "Chant é");
        assert_eq!(name_of(b"\x80\xe1\xff"), "Çß\u{a0}");
        assert_eq!(DOS.chars().count(), 128);
    }

    #[test]
    fn a_built_zip_reads_back() {
        let mut zip = Builder::new();
        zip.add("a".to_owned(), b"hi".to_vec());
        zip.add("empty".to_owned(), Vec::new());
        let data = [7u8; 300];
        zip.add("dir/b".to_owned(), data.to_vec());
        let mut bytes = Vec::new();
        zip.write(&mut bytes).unwrap();
        let files = files(&bytes).unwrap();
        assert_eq!(files["a"], b"hi");
        assert_eq!(files["empty"], Vec::<u8>::new());
        assert_eq!(files["dir/b"], data);
    }
}
