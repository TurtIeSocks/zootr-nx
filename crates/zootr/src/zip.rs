//! Zips. Reads the ones Archipelago writes: stored or deflated, no
//! zip64, found through the central directory. Writes the bug report's
//! with [`Builder`]: every file deflated, buffered whole, no zip64.

use std::collections::HashMap;
use std::io::{Read, Write};

use anyhow::{Context, Result, bail, ensure};

const END: u32 = 0x0605_4b50;
const ENTRY: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;

fn u16_at(data: &[u8], at: usize) -> Result<usize> {
    let b = data.get(at..at + 2).context("the zip ends early")?;
    Ok(u16::from_le_bytes([b[0], b[1]]).into())
}

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    let b = data.get(at..at + 4).context("the zip ends early")?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Every file in the zip, by name.
pub fn files(data: &[u8]) -> Result<HashMap<String, Vec<u8>>> {
    // The end record sits in the last 22 bytes, before a comment of up to 64k.
    let first = data.len().saturating_sub(22 + 0xffff);
    let end = (first..=data.len().saturating_sub(22))
        .rev()
        .find(|&at| u32_at(data, at).is_ok_and(|s| s == END))
        .context("not a zip")?;
    let count = u16_at(data, end + 10)?;
    let mut at = u32_at(data, end + 16)? as usize;
    let mut out = HashMap::new();
    for _ in 0..count {
        ensure!(u32_at(data, at)? == ENTRY, "a broken zip directory");
        let method = u16_at(data, at + 10)?;
        let packed = u32_at(data, at + 20)? as usize;
        let size = u32_at(data, at + 24)? as usize;
        let (name_len, extra, comment) = (
            u16_at(data, at + 28)?,
            u16_at(data, at + 30)?,
            u16_at(data, at + 32)?,
        );
        let local = u32_at(data, at + 42)? as usize;
        let name = data
            .get(at + 46..at + 46 + name_len)
            .context("the zip ends early")?;
        let name = String::from_utf8(name.to_vec()).context("a zip file name isn't UTF-8")?;
        at += 46 + name_len + extra + comment;

        ensure!(
            u32_at(data, local)? == LOCAL,
            "a broken zip entry for {name}"
        );
        let start = local + 30 + u16_at(data, local + 26)? + u16_at(data, local + 28)?;
        let raw = data
            .get(start..start + packed)
            .context("the zip ends early")?;
        let file = match method {
            0 => raw.to_vec(),
            // Deflate packs at most 1032 to one.
            8 => read_capped(
                flate2::read::DeflateDecoder::new(raw),
                size,
                raw.len().saturating_mul(1032),
            )?,
            m => bail!("{name} is packed with method {m}, which isn't read"),
        };
        ensure!(file.len() == size, "{name} unpacked to the wrong size");
        out.insert(name, file);
    }
    Ok(out)
}

/// Read `from` up to one byte past `size`. The sizes come from the file,
/// so a lying one stops there, which is enough to call it wrong, instead
/// of filling memory. `most` bounds what's reserved up front.
fn read_capped(from: impl Read, size: usize, most: usize) -> Result<Vec<u8>> {
    let mut file = Vec::with_capacity(size.min(most));
    from.take(size as u64 + 1).read_to_end(&mut file)?;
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

/// The CRC-32 zip wants of `data`: polynomial 0xEDB88320 reflected,
/// initialized and finalized with ones.
fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut crc = 0xffff_ffff;
    for &byte in data {
        crc = table[((crc ^ byte as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A zip of one file named `a`, as `method` packs `packed`, claiming
    /// `size` bytes unpacked.
    fn one_file(method: u16, packed: &[u8], size: u32) -> Vec<u8> {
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
        zip.extend([0; 8]);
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
        let stored = files(&one_file(0, b"hi", 2)).unwrap();
        assert_eq!(stored["a"], b"hi");
        let data = [7u8; 300];
        let deflated = files(&one_file(8, &deflate(&data), 300)).unwrap();
        assert_eq!(deflated["a"], data);
    }

    #[test]
    fn a_zip_pointing_past_its_end_is_refused() {
        let zip = one_file(0, b"hi", 2);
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
        let zip = one_file(8, &deflate(&[7u8; 4096]), 10);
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
        let file = read_capped(Endless { given: 0, most: 11 }, 10, usize::MAX).unwrap();
        assert_eq!(file.len(), 11);
    }

    #[test]
    fn crc32_matches_its_check_value() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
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
