//! The N64 game's audio, read from the player's own ROM: its fonts (the
//! instruments, their samples and envelopes) and its sequences (the note
//! data). Nothing from the ROM is shipped: a seed carries only what the
//! player's machine renders from it. See
//! `superpowers/specs/2026-12-20-n64-sequence-packs-design.md`.

mod bank;
pub mod driver;
pub mod synth;
mod tables;
mod vadpcm;
mod yaz0;

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use sha1::{Digest, Sha1};

pub use bank::{Drum, Envelope, Font, Instrument, Loop, Sample, Tuned};
pub use tables::Tables;
pub use vadpcm::{Book, Codec};

/// The ROM files a player may pick: big-endian, little-endian by word, and
/// byte-swapped.
pub const KINDS: [&str; 3] = ["z64", "n64", "v64"];

/// The largest ROM read: the game's carts are 32 MB.
const LARGEST: u64 = 64 << 20;

/// The audio files' places in the file table, the same in every build:
/// fonts, sequences, samples.
const FILES: [usize; 3] = [3, 4, 5];

/// A build of the game this reads, and where it keeps its audio tables.
struct Build {
    name: &'static str,
    sha1: &'static str,
    /// The file table's place in the ROM.
    files: usize,
    /// The `code` file's index in it, and its load address.
    code: usize,
    vram: u32,
    /// The tables' load addresses: fonts, each sequence's fonts,
    /// sequences, sample banks.
    fonts: u32,
    seq_fonts: u32,
    seqs: u32,
    banks: u32,
    /// The driver's tables and the rest `tables.rs` reads.
    places: tables::Places,
}

/// Every build read so far. Another joins once a dump of it is checked.
const BUILDS: &[Build] = &[Build {
    name: "NTSC 1.0",
    sha1: "ad69c91157f6705e8ab06c79fe08aad47bb57ba7",
    files: 0x7430,
    code: 27,
    vram: 0x8001_10A0,
    fonts: 0x8011_3740,
    seq_fonts: 0x8011_39B0,
    seqs: 0x8011_3B70,
    banks: 0x8011_4260,
    places: tables::Places {
        block: 0x800F_F3A0,
        args: 0x8010_1830,
        resample: 0x8011_43C0,
        specs: 0x8010_4778,
        noise: 0x800B_A5A0,
    },
}];

/// A table entry: where its data sits in the file and how big it is, plus
/// three numbers whose meaning is the table's. A size of 0 makes it
/// another entry's alias, `at` its index.
#[derive(Clone, Copy, Debug)]
struct Entry {
    at: u32,
    size: u32,
    data: [u16; 3],
}

/// A sequence to play: a vanilla one or a pack's.
#[derive(Clone, Debug, PartialEq)]
pub struct Sequence {
    pub data: Vec<u8>,
    /// The fonts it loads, the one it plays first last.
    pub fonts: Vec<u8>,
}

/// The audio in a ROM.
pub struct Rom {
    pub build: &'static str,
    fonts_file: Vec<u8>,
    seqs_file: Vec<u8>,
    samples_file: Vec<u8>,
    fonts: Vec<Entry>,
    seqs: Vec<Entry>,
    banks: Vec<Entry>,
    seq_fonts: Vec<Vec<u8>>,
    pub tables: Tables,
}

impl Rom {
    pub fn open(path: &Path) -> Result<Rom> {
        let size = std::fs::metadata(path)
            .with_context(|| format!("reading {}", path.display()))?
            .len();
        ensure!(
            size <= LARGEST,
            "{} is too big for an N64 ROM",
            path.display()
        );
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        Rom::read(bytes).with_context(|| path.display().to_string())
    }

    /// The audio in `bytes`, a ROM of a build this knows, in any byte order.
    pub fn read(bytes: Vec<u8>) -> Result<Rom> {
        let rom = big_endian(bytes)?;
        let sha: String = Sha1::digest(&rom)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let Some(build) = BUILDS.iter().find(|b| b.sha1 == sha) else {
            let known: Vec<_> = BUILDS.iter().map(|b| b.name).collect();
            bail!(
                "an N64 ROM this doesn't know (SHA-1 {sha}); it reads {}",
                known.join(", ")
            );
        };
        Rom::of(build, &rom)
    }

    fn of(build: &'static Build, rom: &[u8]) -> Result<Rom> {
        let read = |i| file(rom, build.files, i).with_context(|| format!("file {i}"));
        let [fonts_file, seqs_file, samples_file] = FILES.map(read);
        let code = read(build.code)?;
        let table = |addr| table(&code, build.vram, addr);
        let seqs = table(build.seqs)?;
        let seq_fonts = seq_fonts(&code, build.seq_fonts - build.vram, seqs.len())?;
        Ok(Rom {
            build: build.name,
            fonts_file: fonts_file?,
            seqs_file: seqs_file?,
            samples_file: samples_file?,
            fonts: table(build.fonts)?,
            seqs,
            banks: table(build.banks)?,
            seq_fonts,
            tables: Tables::read(&code, build.vram, build.places)?,
        })
    }

    pub fn fonts(&self) -> usize {
        self.fonts.len()
    }

    pub fn font(&self, i: usize) -> Result<Font> {
        let entry = real(&self.fonts, i).with_context(|| format!("font {i}"))?;
        let [banks, counts, effects] = entry.data;
        let shape = bank::Shape {
            instruments: usize::from(counts >> 8),
            drums: usize::from(counts & 0xFF),
            effects: usize::from(effects),
            banks: ((banks >> 8) as u8, banks as u8),
        };
        bank::read(slice(&self.fonts_file, entry)?, shape).with_context(|| format!("font {i}"))
    }

    /// The font `i` stands for: itself, or the one it's an alias of.
    pub fn real_font(&self, i: usize) -> Result<usize> {
        let entry = self
            .fonts
            .get(i)
            .with_context(|| format!("font {i} past its table"))?;
        Ok(if entry.size == 0 {
            entry.at as usize
        } else {
            i
        })
    }

    pub fn sequences(&self) -> usize {
        self.seqs.len()
    }

    pub fn sequence(&self, i: usize) -> Result<&[u8]> {
        let entry = real(&self.seqs, i).with_context(|| format!("sequence {i}"))?;
        slice(&self.seqs_file, entry).with_context(|| format!("sequence {i}"))
    }

    /// Sequence `i` as the game's slow load copies it: its size rounded up
    /// to 16 bytes, so a few of whatever follows it.
    pub fn sequence_aligned(&self, i: usize) -> Result<Vec<u8>> {
        let entry = real(&self.seqs, i).with_context(|| format!("sequence {i}"))?;
        let size = (entry.size as usize + 15) & !15;
        let mut bytes: Vec<u8> = (self.seqs_file.get(entry.at as usize..))
            .unwrap_or_default()
            .iter()
            .take(size)
            .copied()
            .collect();
        bytes.resize(size, 0);
        Ok(bytes)
    }

    /// Vanilla sequence `i` with its fonts, to play.
    pub fn song(&self, i: usize) -> Result<Sequence> {
        Ok(Sequence {
            data: self.sequence(i)?.to_vec(),
            fonts: self.sequence_fonts(i).to_vec(),
        })
    }

    /// The fonts sequence `i` loads, the one it plays first last.
    pub fn sequence_fonts(&self, i: usize) -> &[u8] {
        self.seq_fonts.get(i).map_or(&[], Vec::as_slice)
    }

    /// `sample` decoded, frame by frame to its end. Most samples end a byte
    /// into a frame, and their loop (or a one-shot's end) a sample or three
    /// into it: the game's driver reads whole frames, so that frame takes
    /// its other bytes from whatever follows in the bank, as here.
    pub fn decode(&self, sample: &Sample) -> Result<Vec<i16>> {
        let (bank, at) = self.sample_bank(sample)?;
        let size = sample.size as usize;
        let read = size.next_multiple_of(sample.codec.frame_bytes());
        let mut data = bank[at..bank.len().min(at + read)].to_vec();
        data.resize(read, 0);
        let tail = read != size;
        vadpcm::decode(sample.codec, &data, &sample.book, tail)
    }

    /// `sample`'s bank, from its start in the samples file (a 16-byte
    /// boundary in the ROM), and where the sample starts in it.
    pub fn sample_bank(&self, sample: &Sample) -> Result<(&[u8], usize)> {
        let bank = usize::from(sample.bank);
        let entry = real(&self.banks, bank).with_context(|| format!("sample bank {bank}"))?;
        let data = slice(&self.samples_file, entry)?;
        let (at, size) = (sample.at as usize, sample.size as usize);
        ensure!(
            at + size <= data.len(),
            "a sample at {at:#x} past its bank's {:#x} bytes",
            data.len()
        );
        ensure!(
            entry.at.is_multiple_of(16),
            "sample bank {bank} off a 16-byte boundary"
        );
        Ok((data, at))
    }
}

/// `rom` in big-endian order, as the console reads it.
fn big_endian(mut rom: Vec<u8>) -> Result<Vec<u8>> {
    ensure!(
        rom.len() >= 0x1000 && rom.len().is_multiple_of(4),
        "not an N64 ROM's size"
    );
    match rom[..4] {
        [0x80, 0x37, 0x12, 0x40] => {}
        [0x37, 0x80, 0x40, 0x12] => rom
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .for_each(|w| w.swap(0, 1)),
        [0x40, 0x12, 0x37, 0x80] => rom
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|w| w.reverse()),
        _ => bail!("not an N64 ROM"),
    }
    Ok(rom)
}

/// File `i` of the file table at `files`: four words a file, its place in
/// the game's address space, then in the ROM (an end of 0 when it's kept
/// whole, else Yaz0).
fn file(rom: &[u8], files: usize, i: usize) -> Result<Vec<u8>> {
    let word = |n: usize| -> Result<usize> {
        let at = files + 16 * i + 4 * n;
        let w = rom
            .get(at..at + 4)
            .context("the file table runs past the ROM")?;
        Ok(u32::from_be_bytes(w.try_into()?) as usize)
    };
    let (start, end, rom_start, rom_end) = (word(0)?, word(1)?, word(2)?, word(3)?);
    ensure!(start < end, "an empty file");
    let held = match rom_end {
        0 => rom_start + (end - start),
        n => n,
    };
    let data = rom.get(rom_start..held).context("a file past the ROM")?;
    match rom_end {
        0 => Ok(data.to_vec()),
        _ => yaz0::decompress(data),
    }
}

/// The audio table at `addr`: a count, then 16-byte entries after a
/// 16-byte head.
fn table(code: &[u8], vram: u32, addr: u32) -> Result<Vec<Entry>> {
    let at = addr.checked_sub(vram).context("a table before the code")? as usize;
    let half = |at: usize| -> Result<u16> {
        let w = code.get(at..at + 2).context("a table past the code")?;
        Ok(u16::from_be_bytes(w.try_into()?))
    };
    let word =
        |at: usize| Ok::<_, anyhow::Error>(u32::from(half(at)?) << 16 | u32::from(half(at + 2)?));
    let count = usize::from(half(at)?);
    (0..count)
        .map(|i| {
            let e = at + 16 + 16 * i;
            Ok(Entry {
                at: word(e)?,
                size: word(e + 4)?,
                data: [half(e + 10)?, half(e + 12)?, half(e + 14)?],
            })
        })
        .collect()
}

/// Each sequence's fonts: an offset a sequence from the table's start, to
/// a count and that many font numbers.
fn seq_fonts(code: &[u8], at: u32, seqs: usize) -> Result<Vec<Vec<u8>>> {
    let table = code
        .get(at as usize..)
        .context("sequence fonts past the code")?;
    (0..seqs)
        .map(|i| {
            let w = table
                .get(2 * i..2 * i + 2)
                .context("sequence fonts cut short")?;
            let at = usize::from(u16::from_be_bytes(w.try_into()?));
            let count = usize::from(*table.get(at).context("sequence fonts cut short")?);
            Ok(table
                .get(at + 1..at + 1 + count)
                .context("sequence fonts cut short")?
                .to_vec())
        })
        .collect()
}

/// Entry `i`, or the one it's an alias of.
fn real(entries: &[Entry], i: usize) -> Result<&Entry> {
    let entry = entries.get(i).context("past its table")?;
    if entry.size != 0 {
        return Ok(entry);
    }
    let real = entries
        .get(entry.at as usize)
        .context("an alias past its table")?;
    ensure!(real.size != 0, "an alias of an alias");
    Ok(real)
}

fn slice<'a>(file: &'a [u8], entry: &Entry) -> Result<&'a [u8]> {
    let (at, size) = (entry.at as usize, entry.size as usize);
    file.get(at..at + size).with_context(|| {
        format!(
            "{at:#x} and {size:#x} bytes past its file's {:#x}",
            file.len()
        )
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The dev's N64 ROM, beside the dump, if it has one.
    pub(crate) fn dump_rom() -> Option<Rom> {
        Some(Rom::open(&dump_rom_path()?).unwrap())
    }

    /// Where the dev's N64 ROM is, if it has one beside the dump: the
    /// first this reads, past another game's ROM kept there.
    pub(crate) fn dump_rom_path() -> Option<std::path::PathBuf> {
        let dir = Path::new(crate::game::DEV_DUMP).parent()?;
        let mut roms: Vec<_> = (std::fs::read_dir(dir).ok()?.flatten())
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| KINDS.contains(&e))
            })
            .collect();
        roms.sort();
        roms.into_iter().find(|p| Rom::open(p).is_ok())
    }

    pub(super) const FAKE: Build = Build {
        name: "Fake",
        sha1: "",
        files: 0x40,
        code: 6,
        vram: 0x8000_0000,
        fonts: 0x8000_0000,
        seq_fonts: 0x8000_0040,
        seqs: 0x8000_0050,
        banks: 0x8000_0080,
        places: tables::tests::FAKE,
    };

    /// A table of `rows` (at, size, data) as the code holds it.
    fn table_bytes(rows: &[(u32, u32, [u16; 3])]) -> Vec<u8> {
        let mut out = (rows.len() as u16).to_be_bytes().to_vec();
        out.resize(16, 0);
        for (at, size, data) in rows {
            out.extend(at.to_be_bytes());
            out.extend(size.to_be_bytes());
            out.extend([0, 0]);
            data.iter().for_each(|d| out.extend(d.to_be_bytes()));
        }
        out
    }

    /// A ROM with one font (the bank fixture's), two sequences (the second
    /// an alias of the first), two sample banks (the second an alias), and
    /// its code kept in Yaz0.
    pub(crate) fn fake_rom() -> Vec<u8> {
        let mut code = vec![0u8; tables::tests::FAKE_CODE];
        tables::tests::fake(&mut code);
        let mut put = |at: usize, v: Vec<u8>| code[at..at + v.len()].copy_from_slice(&v);
        put(0x00, table_bytes(&[(0, 0x100, [0x01FF, 0x0101, 1])]));
        put(0x40, vec![0, 4, 0, 4, 1, 0]);
        put(0x50, table_bytes(&[(0, 4, [0; 3]), (0, 0, [0; 3])]));
        put(0x80, table_bytes(&[(0x10, 0x60, [0; 3]), (0, 0, [0; 3])]));
        // Yaz0 of the code, all literals.
        let mut yaz = b"Yaz0".to_vec();
        yaz.extend((code.len() as u32).to_be_bytes());
        yaz.extend([0; 8]);
        for chunk in code.chunks(8) {
            yaz.push(0xFF);
            yaz.extend(chunk);
        }
        let font = bank::tests::fixture();
        let mut samples = vec![0u8; 0x80];
        samples[0x50] = 0x10; // The sample's first frame: scale 1.
        samples[0x51] = 0x70; // Its first residual 7, times 2.
        let files: [(&[u8], bool); 7] = [
            (&[], false),
            (&[], false),
            (&[], false),
            (&font, false),
            (&[0xD3, 0x60, 0xFF, 0x00], false),
            (&samples, false),
            (&yaz, true),
        ];
        let mut rom = vec![0u8; 0x4000];
        rom[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
        let mut at = 0x200;
        for (i, (data, packed)) in files.iter().enumerate() {
            if data.is_empty() {
                continue;
            }
            rom[at..at + data.len()].copy_from_slice(data);
            let unpacked = if *packed { code.len() } else { data.len() };
            let words = [
                at as u32,
                (at + unpacked) as u32,
                at as u32,
                if *packed { (at + data.len()) as u32 } else { 0 },
            ];
            for (n, w) in words.iter().enumerate() {
                rom[0x40 + 16 * i + 4 * n..][..4].copy_from_slice(&w.to_be_bytes());
            }
            at += data.len().next_multiple_of(16);
        }
        rom
    }

    #[test]
    fn a_rom_reads_its_tables_fonts_sequences_and_samples() {
        let rom = Rom::of(&FAKE, &fake_rom()).unwrap();
        assert_eq!((rom.fonts(), rom.sequences()), (1, 2));
        assert_eq!(rom.sequence(0).unwrap(), &[0xD3, 0x60, 0xFF, 0x00]);
        assert_eq!(rom.sequence(1).unwrap(), rom.sequence(0).unwrap());
        assert_eq!(rom.sequence_fonts(0), &[0]);
        assert_eq!(rom.sequence_fonts(1), &[0]);
        let font = rom.font(0).unwrap();
        let sample = &font.instruments[0].as_ref().unwrap().normal.sample;
        // Bank 1 is an alias of bank 0, which starts at 0x10: the sample's
        // 0x40 lands at 0x50.
        let pcm = rom.decode(sample).unwrap();
        assert_eq!(pcm.len(), 32);
        assert_eq!(pcm[0], 7 << 1);
    }

    #[test]
    fn every_byte_order_reads_the_same_and_others_are_refused() {
        let rom = fake_rom();
        let swapped: Vec<u8> = rom.chunks(2).flat_map(|w| [w[1], w[0]]).collect();
        let little: Vec<u8> = rom
            .chunks(4)
            .flat_map(|w| [w[3], w[2], w[1], w[0]])
            .collect();
        assert_eq!(big_endian(swapped).unwrap(), rom);
        assert_eq!(big_endian(little).unwrap(), rom);
        assert!(big_endian(vec![0; 0x1000]).is_err());
        let err = Rom::read(rom).err().unwrap();
        assert!(format!("{err:#}").contains("SHA-1"), "{err:#}");
    }

    /// The font that names the wrong sample bank.
    const WRONG_BANK: usize = 37;

    #[test]
    fn the_dumps_rom_reads_every_font_and_decodes_every_sample() {
        let Some(rom) = dump_rom() else {
            return;
        };
        assert_eq!(
            (rom.fonts(), rom.sequences(), rom.banks.len()),
            (38, 110, 7)
        );
        let (mut samples, mut looping) = (0, 0);
        for i in 0..rom.fonts() {
            if i == WRONG_BANK {
                continue;
            }
            let font = rom.font(i).unwrap();
            let tuned = (font.instruments.iter().flatten())
                .flat_map(|i| [i.low.as_ref(), Some(&i.normal), i.high.as_ref()])
                .flatten()
                .chain(font.drums.iter().flatten().map(|d| &d.tuned))
                .chain(font.effects.iter().flatten());
            for t in tuned {
                let pcm = rom.decode(&t.sample).unwrap();
                let looped = &t.sample.looped;
                let end = looped.end as usize;
                assert!(
                    end <= pcm.len(),
                    "font {i}: a loop ending at {end} of {}",
                    pcm.len()
                );
                // Nintendo's encoder kept the decoder's output for the frame
                // the loop starts in: ours must match it to the sample.
                if let Some(state) = looped.state {
                    let frame = looped.start as usize / 16 * 16;
                    assert_eq!(pcm[frame..frame + 16], state, "font {i}: at {frame}");
                    looping += 1;
                }
                samples += 1;
            }
        }
        assert!(
            samples > 500 && looping > 250,
            "{samples} samples, {looping} looping"
        );
        for i in 0..rom.sequences() {
            assert!(!rom.sequence(i).unwrap().is_empty());
            let fonts = rom.sequence_fonts(i);
            assert!(!fonts.is_empty(), "sequence {i}");
            assert!(
                !fonts.contains(&(WRONG_BANK as u8)),
                "sequence {i} plays font 37"
            );
        }
        // Font 37 names sample bank 0 for samples kept in bank 2, so its
        // instrument decodes to noise, frames naming predictors its book
        // lacks. No sequence plays it.
        let font = rom.font(WRONG_BANK).unwrap();
        let sample = &font
            .instruments
            .iter()
            .flatten()
            .next()
            .unwrap()
            .normal
            .sample;
        assert_eq!(sample.bank, 0);
        let err = rom.decode(sample).unwrap_err();
        assert!(format!("{err:#}").contains("predictor"), "{err:#}");
    }
}
