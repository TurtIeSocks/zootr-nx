//! Ship's `.o2r` music packs: zip files of resource descriptions (XML)
//! beside their audio. A streamed song is a sequence in [`MUSIC`] that
//! names its font by the CRC-64 of the font's path. The font's first
//! instrument is the song, or its left channel when the song is stereo
//! and the second is its right. Each instrument's sample names its audio
//! file, the file's kind and its loop. Any other sequence there is an N64
//! one: a description naming its data and its fonts by number, or Ship's
//! binary resource holding both. Read from Ship's resource loaders and the
//! packing tool's output, never from either one's code.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

use anyhow::{Context, Result, bail, ensure};
use roxmltree::{Document, Node};
use sha2::{Digest, Sha256};

use super::decode::{self, Loop, Pcm};
use super::sequence::{self, FONTS};
use super::{Kept, LARGEST, MOST_SONGS, kept};
use crate::audio::n64::Sequence;

/// A pack's extension.
pub const KIND: &str = "o2r";
/// The older packs' extension, an archive kind we don't read.
pub const OLD: &str = "otr";
/// Where a pack keeps its songs' sequences.
const MUSIC: &str = "custom/music/";
/// The rate a tuning of 1 plays a sample at: Ship's audio output rate.
const TUNED: f32 = 32_000.0;
/// A binary resource's header: its byte order (0 little, 1 big), three
/// bytes, then its kind and version.
const HEADER: usize = 0x40;
/// A binary sequence resource's kind, `OSEQ`, and the version read.
const SEQUENCE: u32 = 0x4F53_4551;
const VERSION: u32 = 2;
/// The largest description, sequence resource or .meta read, in bytes:
/// real ones are a few KiB, and a sequence resource holds one sequence.
pub(super) const DESCRIPTION: u64 = 1 << 20;

/// A song in a pack.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// Its sequence's file name in [`MUSIC`].
    pub name: String,
    /// The name's first `_` word, as Ship titles it.
    pub title: String,
    pub plays: Plays,
}

/// What a pack's song plays.
#[derive(Clone, Debug, PartialEq)]
pub enum Plays {
    Streamed {
        /// How long it plays, from its sequence.
        secs: f32,
        /// Where it loops back to, in seconds, when its sample says.
        loop_start: Option<f32>,
        /// Its sample, or its left and right samples.
        parts: Vec<Part>,
        /// The SHA-256 of every file it reads, in order.
        digest: Vec<u8>,
    },
    /// An N64 sequence: what plays is its data and fonts, whatever files
    /// held them.
    Sequence(Sequence),
}

/// A sample of a streamed song.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its audio file's path in the pack.
    audio: String,
    /// The audio's kind, as [`decode::decode`] takes it.
    ext: String,
    /// The frames a second it plays, as its instrument tunes it.
    rate: u32,
    looped: Option<Loop>,
}

/// The songs in the pack at `file`, each by its sequence's name, or why
/// it's left out.
pub fn tracks(file: &Path) -> Result<Vec<(String, Result<Track>)>> {
    type Read = Vec<(String, Result<Track, String>)>;
    static PACKS: Kept<Read> = LazyLock::new(Mutex::default);
    let read = kept(&PACKS, file, 0.0, || {
        let told = |(name, t): (String, Result<Track>)| (name, t.map_err(|e| format!("{e:#}")));
        Ok(read_tracks(file)?.into_iter().map(told).collect())
    })?;
    let back = |(name, t): (String, Result<Track, String>)| (name, t.map_err(anyhow::Error::msg));
    Ok(read.into_iter().map(back).collect())
}

/// [`tracks`], read from the file.
fn read_tracks(file: &Path) -> Result<Vec<(String, Result<Track>)>> {
    let mut pack = Pack::open(file)?;
    let by_crc: HashMap<u64, String> = (pack.names.iter())
        .map(|name| (crc64(name.as_bytes()), name.clone()))
        .collect();
    let songs: Vec<String> = (pack.names.iter())
        .filter_map(|name| name.strip_prefix(MUSIC))
        .filter(|name| !name.is_empty() && !name.contains('/'))
        .map(str::to_owned)
        .collect();
    ensure!(
        songs.len() <= MOST_SONGS,
        "over {MOST_SONGS} songs in one pack"
    );
    ensure!(!songs.is_empty(), "no songs in it, under {MUSIC}");
    Ok((songs.into_iter())
        .map(|name| {
            let track = track(&mut pack, &by_crc, &name);
            (name, track)
        })
        .collect())
}

/// A streamed song's `parts` from the pack at `file`, decoded up to `secs`
/// seconds as Ship plays it: its two samples as its two channels, each at
/// its tuned rate.
pub fn decode(file: &Path, parts: &[Part], secs: f32) -> Result<Pcm> {
    let mut pack = Pack::open(file)?;
    let mut pcms = vec![];
    for part in parts {
        let bytes = pack.read(&part.audio)?;
        let info = decode::info(&bytes, &part.ext)?;
        let secs = secs * info.rate as f32 / part.rate as f32;
        let pcm = decode::decode(&bytes, &part.ext, secs)?;
        pcms.push(Pcm {
            rate: part.rate,
            looped: part.looped,
            ..pcm
        });
    }
    let mut first = pcms.remove(0);
    if let Some(right) = pcms.pop() {
        let [left, _] = first.channels;
        let [right, _] = right.channels;
        let len = left.len().min(right.len());
        first.channels = [left[..len].to_vec(), right[..len].to_vec()];
    }
    Ok(first)
}

/// The song whose sequence is `name` in [`MUSIC`].
fn track(pack: &mut Pack, by_crc: &HashMap<u64, String>, name: &str) -> Result<Track> {
    let bytes = pack.read_most(&format!("{MUSIC}{name}"), DESCRIPTION)?;
    let plays = match bytes.first() {
        Some(b'<') => {
            let mut digest = Sha256::new();
            digest.update(&bytes);
            let text = String::from_utf8(bytes).context("its sequence isn't text")?;
            let doc = Document::parse(&text)?;
            let seq = root(&doc, "Sequence")?;
            match seq.attribute("Streamed") == Some("true") {
                true => streamed(pack, by_crc, seq, digest)?,
                false => Plays::Sequence(described(pack, seq)?),
            }
        }
        _ => Plays::Sequence(binary(&bytes)?),
    };
    Ok(Track {
        name: name.to_owned(),
        title: name.split('_').next().unwrap_or(name).trim().to_owned(),
        plays,
    })
}

/// The streamed audio sequence `seq` plays.
fn streamed(
    pack: &mut Pack,
    by_crc: &HashMap<u64, String>,
    seq: Node,
    mut digest: Sha256,
) -> Result<Plays> {
    let secs: f32 = number(seq, "Length")?;
    let stereo = seq.attribute("Stereo") == Some("true");
    let bytes = font_numbers(seq)?;
    let crc = u64::from_le_bytes(bytes.try_into().ok().context("not 8 font indices")?);
    let font = by_crc.get(&crc).context("its font isn't in the pack")?;
    let text = pack.xml(font, &mut digest)?;
    let font = Document::parse(&text)?;
    let sounds: Vec<Node> = (root(&font, "SoundFont")?.descendants())
        .filter(|n| n.has_tag_name("Instrument"))
        .filter_map(|n| n.children().find(|c| c.has_tag_name("NormalNotesSound")))
        .take(if stereo { 2 } else { 1 })
        .collect();
    ensure!(
        sounds.len() == if stereo { 2 } else { 1 },
        "its font lacks an instrument"
    );
    let mut parts = vec![];
    for sound in sounds {
        let at = sound
            .attribute("SampleRef")
            .context("a sound without a sample")?;
        parts.push(part(pack, at, number(sound, "Tuning")?, &mut digest)?);
    }
    ensure!(
        parts.iter().all(|p| p.rate == parts[0].rate),
        "its two channels play at two rates"
    );
    let loop_start = (parts[0].looped).map(|l| l.start as f32 / parts[0].rate as f32);
    Ok(Plays::Streamed {
        secs,
        loop_start,
        parts,
        digest: digest.finalize().to_vec(),
    })
}

/// The N64 sequence description `seq` names: its data's file, and its
/// fonts by number.
fn described(pack: &mut Pack, seq: Node) -> Result<Sequence> {
    let fonts = font_numbers(seq)?;
    let path = seq
        .attribute("Path")
        .context("an N64 sequence without its data")?;
    let data = pack.read_most(path, sequence::LARGEST)?;
    Ok(Sequence { data, fonts })
}

/// Each `FontIndex`'s `FontIdx` under `seq`, in order.
fn font_numbers(seq: Node) -> Result<Vec<u8>> {
    (seq.descendants())
        .filter(|n| n.has_tag_name("FontIndex"))
        .map(|n| number::<u8>(n, "FontIdx"))
        .collect()
}

/// An N64 sequence as Ship's binary resource: after the [`HEADER`], its
/// data's size and its data, three bytes, then its fonts' count and the
/// fonts, in the header's byte order.
fn binary(bytes: &[u8]) -> Result<Sequence> {
    let big = match bytes.first() {
        Some(0) => false,
        Some(1) => true,
        _ => bail!("neither a description nor a resource"),
    };
    let cut = || anyhow::anyhow!("a sequence resource cut short");
    let u32_at = |at: usize| -> Result<u32> {
        let b: [u8; 4] = bytes.get(at..at + 4).ok_or_else(cut)?.try_into()?;
        Ok(if big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        })
    };
    ensure!(u32_at(4)? == SEQUENCE, "a resource, not a sequence");
    let version = u32_at(8)?;
    ensure!(
        version == VERSION,
        "a sequence resource of version {version}: only {VERSION} is read"
    );
    let size = u32_at(HEADER)? as usize;
    ensure!(
        size as u64 <= sequence::LARGEST,
        "a sequence of {size} bytes, over {}",
        sequence::LARGEST
    );
    let start = HEADER + 4;
    let data = bytes.get(start..start + size).ok_or_else(cut)?.to_vec();
    let at = start + size + 3;
    let count = u32_at(at)? as usize;
    ensure!(
        count <= FONTS,
        "{count} fonts, where a sequence loads 1 to {FONTS}"
    );
    let fonts = bytes.get(at + 4..at + 4 + count).ok_or_else(cut)?.to_vec();
    Ok(Sequence { data, fonts })
}

/// The sample at `at`, its instrument tuned to `tuning`.
fn part(pack: &mut Pack, at: &str, tuning: f32, digest: &mut Sha256) -> Result<Part> {
    let text = pack.xml(at, digest)?;
    let sample = Document::parse(&text)?;
    let sample = root(&sample, "Sample")?;
    let audio = sample.attribute("Path").context("a sample without audio")?;
    let bytes = pack.read(audio)?;
    digest.update(&bytes);
    let ext = match sample.attribute("CustomFormat") {
        Some("ogg") if opus(&bytes) => "opus",
        Some(kind @ ("wav" | "mp3" | "ogg" | "flac")) => kind,
        Some(kind) => bail!("{audio} is {kind}, a kind Ship doesn't play"),
        None => bail!("{audio} is an N64 sample, not streamed audio: not read yet"),
    };
    let info = decode::info(&bytes, ext).with_context(|| format!("reading {audio}"))?;
    // Ship counts a loop in samples of every channel.
    let frames = |n: u64| n / info.channels as u64;
    let looped = match sample.children().find(|n| n.has_tag_name("ADPCMLoop")) {
        Some(l) if l.attribute("Count").is_some_and(|c| c != "0") => {
            Loop::of(frames(number(l, "Start")?), Some(frames(number(l, "End")?)))
        }
        _ => None,
    };
    let rate = match ext {
        // Ship tunes a WAV to its own rate, whatever its font says.
        "wav" => info.rate,
        // Held to a song's rates, as a file's own rate is: a tuning far off
        // would choke the resampler or decode for ever.
        _ => {
            let tuned = (tuning * TUNED / info.channels as f32).round() as u32;
            decode::rate(Some(tuned)).with_context(|| format!("{audio} tuned to {tuning}"))?
        }
    };
    Ok(Part {
        audio: audio.to_owned(),
        ext: ext.to_owned(),
        rate,
        looped,
    })
}

/// Whether Ogg `bytes` hold Opus: its first page is an Opus header.
fn opus(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(300)]
        .windows(8)
        .any(|w| w == b"OpusHead")
}

/// A pack open for reading.
pub(super) struct Pack {
    zip: zip::ZipArchive<File>,
    /// Its files' paths.
    pub names: Vec<String>,
}

impl Pack {
    pub fn open(file: &Path) -> Result<Self> {
        let zip = zip::ZipArchive::new(File::open(file)?).context("not a zip")?;
        let names = (zip.file_names())
            .map(|n| n.map(|n| n.into_owned()))
            .collect::<Result<_, _>>()?;
        Ok(Self { zip, names })
    }

    /// The file at `path`, when it's no larger than [`LARGEST`].
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        self.read_most(path, LARGEST)
    }

    /// The file at `path`, when it's no larger than `most` bytes.
    pub fn read_most(&mut self, path: &str, most: u64) -> Result<Vec<u8>> {
        let file = (self.zip.by_name(path)).with_context(|| format!("no {path} in the pack"))?;
        ensure!(file.size() <= most, "{path} is over {most} bytes");
        let mut bytes = Vec::with_capacity(file.size() as usize);
        file.take(most).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// The resource description at `path`, counted in `digest`.
    fn xml(&mut self, path: &str, digest: &mut Sha256) -> Result<String> {
        let bytes = self.read_most(path, DESCRIPTION)?;
        digest.update(&bytes);
        ensure!(bytes.first() == Some(&b'<'), "{path} isn't a description");
        String::from_utf8(bytes).with_context(|| format!("{path} isn't text"))
    }
}

/// `doc`'s root, which must be a `tag`.
fn root<'a>(doc: &'a Document, tag: &str) -> Result<Node<'a, 'a>> {
    let root = doc.root_element();
    ensure!(
        root.has_tag_name(tag),
        "a {}, not a {tag}",
        root.tag_name().name()
    );
    Ok(root)
}

/// `node`'s `attribute`, read as a number.
fn number<T: std::str::FromStr>(node: Node, attribute: &str) -> Result<T> {
    (node.attribute(attribute))
        .and_then(|v| v.trim().parse().ok())
        .with_context(|| format!("no {attribute} on its {}", node.tag_name().name()))
}

/// CRC-64/ECMA-182 as Ship's resource manager keys its files: from all
/// ones, not reflected, nothing out.
fn crc64(bytes: &[u8]) -> u64 {
    const POLY: u64 = 0x42f0_e1eb_a9ea_3693;
    (bytes.iter()).fold(u64::MAX, |crc, &b| {
        let mut x = crc ^ (u64::from(b) << 56);
        for _ in 0..8 {
            x = match x >> 63 {
                1 => (x << 1) ^ POLY,
                _ => x << 1,
            };
        }
        x
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use opus_pure::{Application, MAX_PACKET_BYTES, OggOpusWriter, OpusEncoder, OpusHead};

    use super::*;
    use crate::audio::custom::LONGEST_LOOP;
    use crate::audio::custom::decode::tests::wav;
    use crate::audio::n64::fixture::{ONE_NOTE, rom_with};

    /// A tone of `secs` at `rate`, `pitch` cycles a second.
    fn tone(rate: u32, secs: f32, pitch: f32) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize)
            .map(|i| (std::f32::consts::TAU * pitch * i as f32 / rate as f32).sin() * 0.25)
            .collect()
    }

    /// `pcm` as a mono Ogg Opus file at 48 kHz, as the packing tool makes one.
    fn opus_file(pcm: &[f32]) -> Vec<u8> {
        let mut encoder = OpusEncoder::new(48_000, 1, Application::Audio).unwrap();
        let head = OpusHead::for_encoder(&encoder, 48_000);
        let mut writer = OggOpusWriter::new(Vec::new(), head).unwrap();
        let mut packet = vec![0u8; MAX_PACKET_BYTES];
        for block in pcm.as_chunks::<960>().0 {
            let n = encoder.encode(block, 960, &mut packet).unwrap();
            writer.write_packet(&packet[..n]).unwrap();
        }
        writer.finish().unwrap()
    }

    fn sequence(font: &str, length: u32, looped: bool, stereo: bool) -> String {
        let indices: String = (crc64(font.as_bytes()).to_le_bytes().iter())
            .map(|b| format!("<FontIndex FontIdx=\"{b}\"/>"))
            .collect();
        format!(
            "<Sequence Index=\"0\" Medium=\"Cart\" CachePolicy=\"Temporary\" Size=\"0\" \
             Streamed=\"true\" Length=\"{length}\" Looped=\"{looped}\" \
             Stereo=\"{stereo}\"><FontIndicies>{indices}</FontIndicies></Sequence>"
        )
    }

    fn font(sounds: &[(&str, f32)]) -> String {
        let instruments: String = (sounds.iter())
            .map(|(sample, tuning)| {
                format!(
                    "<Instrument IsValid=\"true\" Loaded=\"false\" NormalRangeLo=\"0\" \
                     NormalRangeHi=\"127\" ReleaseRate=\"239\"><Envelopes>\
                     <Envelope Delay=\"1\" Arg=\"32000\"/></Envelopes>\
                     <NormalNotesSound SampleRef=\"{sample}\" Tuning=\"{tuning}\"/></Instrument>"
                )
            })
            .collect();
        format!(
            "<SoundFont Version=\"0\" Num=\"0\" Medium=\"Cart\" CachePolicy=\"Either\" \
             Data1=\"511\" Data2=\"3840\" Data3=\"0\"><Drums/>\
             <Instruments>{instruments}</Instruments></SoundFont>"
        )
    }

    fn sample(kind: &str, audio: &str, looped: Option<(u64, u64)>) -> String {
        let (start, end, count) = looped.map_or((0, 0, 0), |(s, e)| (s, e, -1));
        format!(
            "<Sample Version=\"0\" Codec=\"S16\" Medium=\"Cart\" bit26=\"0\" \
             CustomFormat=\"{kind}\" Size=\"0\" Path=\"{audio}\">\
             <ADPCMLoop Start=\"{start}\" End=\"{end}\" Count=\"{count}\"/></Sample>"
        )
    }

    /// An N64 sequence's description: its data at `path`, its `fonts`.
    fn described(fonts: &[u8], path: &str) -> String {
        let indices: String = (fonts.iter())
            .map(|b| format!("<FontIndex FontIdx=\"{b}\"/>"))
            .collect();
        format!(
            "<Sequence Index=\"0\" Medium=\"Cart\" CachePolicy=\"Temporary\" Size=\"0\" \
             Streamed=\"false\" Path=\"{path}\"><FontIndicies>{indices}</FontIndicies></Sequence>"
        )
    }

    /// `seq` as Ship's binary resource, in either byte order.
    pub(crate) fn resource(seq: &Sequence, big: bool) -> Vec<u8> {
        let u32 = |n: u32| {
            if big {
                n.to_be_bytes()
            } else {
                n.to_le_bytes()
            }
        };
        let mut bytes = vec![u8::from(big), 1, 0, 0];
        bytes.extend(u32(SEQUENCE));
        bytes.extend(u32(VERSION));
        bytes.resize(HEADER, 0);
        bytes.extend(u32(seq.data.len() as u32));
        bytes.extend(&seq.data);
        bytes.extend([0, 2, 2]);
        bytes.extend(u32(seq.fonts.len() as u32));
        bytes.extend(&seq.fonts);
        bytes
    }

    /// The N64 sequence the fake ROM plays as its first.
    pub(crate) fn n64_sequence() -> Sequence {
        rom_with(ONE_NOTE).song(0).unwrap()
    }

    /// A pack laid out as Ship's packing tool lays one out: `Town`, a mono
    /// WAV looping from 0.5 s; `Chest`, a stereo Opus fanfare; a song whose
    /// font is missing; and N64 sequences, described and binary, one with
    /// a font of its own.
    pub(crate) fn fixture() -> Vec<u8> {
        fixture_tuned([1.5; 2])
    }

    /// [`fixture`] with the sides of `Chest` tuned to `chest`.
    fn fixture_tuned(chest: [f32; 2]) -> Vec<u8> {
        let seq = n64_sequence();
        let town: Vec<i16> = (tone(32_000, 2.0, 440.0).iter())
            .map(|s| (s * 32767.0) as i16)
            .collect();
        let mut files: Vec<(String, Vec<u8>)> = vec![
            (
                "custom/music/Town_SEQ.xml".into(),
                sequence("custom/fonts/Town_FONT.xml", 2, true, false).into(),
            ),
            (
                "custom/fonts/Town_FONT.xml".into(),
                font(&[("custom/samples/Town_SAMPLE.xml", 0.5)]).into(),
            ),
            (
                "custom/samples/Town_SAMPLE.xml".into(),
                sample("wav", "custom/sampleData/Town", Some((16_000, 64_000))).into(),
            ),
            ("custom/sampleData/Town".into(), wav(&[town], 32_000, None)),
            (
                "custom/music/Chest_SEQ.xml_fanfare".into(),
                sequence("custom/fonts/Chest_FONT.xml", 1, false, true).into(),
            ),
            (
                "custom/fonts/Chest_FONT.xml".into(),
                font(&[
                    ("custom/samples/Chest_L_SAMPLE.xml", chest[0]),
                    ("custom/samples/Chest_R_SAMPLE.xml", chest[1]),
                ])
                .into(),
            ),
            (
                "custom/music/Lost_SEQ.xml".into(),
                sequence("custom/fonts/Gone_FONT.xml", 2, true, false).into(),
            ),
            (
                "custom/music/Old_SEQ.xml".into(),
                described(&seq.fonts, "custom/sequences/Old").into(),
            ),
            ("custom/sequences/Old".into(), seq.data.clone()),
            ("custom/music/Bin_SEQ".into(), resource(&seq, false)),
            (
                "custom/music/Own_SEQ.xml".into(),
                described(&[0x40], "custom/sequences/Old").into(),
            ),
        ];
        for (side, pitch) in [("L", 300.0), ("R", 600.0)] {
            files.push((
                format!("custom/samples/Chest_{side}_SAMPLE.xml"),
                sample("ogg", &format!("custom/sampleData/Chest_{side}"), None).into(),
            ));
            files.push((
                format!("custom/sampleData/Chest_{side}"),
                opus_file(&tone(48_000, 1.0, pitch)),
            ));
        }
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// [`fixture`] written to `Fake.o2r` in scratch folder `name`.
    fn written(name: &str) -> (scratch::Scratch, std::path::PathBuf) {
        packed(name, &fixture())
    }

    /// `bytes` as `Fake.o2r` in scratch folder `name`.
    fn packed(name: &str, bytes: &[u8]) -> (scratch::Scratch, std::path::PathBuf) {
        let dir = scratch::dir(name);
        std::fs::create_dir_all(&*dir).unwrap();
        let file = dir.join("Fake.o2r");
        std::fs::write(&file, bytes).unwrap();
        (dir, file)
    }

    #[test]
    fn crc64_is_the_ecma_check_without_its_final_xor() {
        assert_eq!(crc64(b"123456789"), !0x62ec_59e3_f1a4_f00a);
        assert_eq!(crc64(b""), u64::MAX);
    }

    /// A track's title and what it plays, or why it's left out.
    fn summary(track: &Result<Track>) -> String {
        match track {
            Ok(Track {
                title,
                plays: Plays::Streamed {
                    secs, loop_start, ..
                },
                ..
            }) => format!("{title} {secs} s, loops {loop_start:?}"),
            Ok(Track {
                title,
                plays: Plays::Sequence(seq),
                ..
            }) => format!(
                "{title} N64, {} bytes, fonts {:?}",
                seq.data.len(),
                seq.fonts
            ),
            Err(e) => format!("{e:#}"),
        }
    }

    /// A streamed track's parts.
    fn parts(track: Track) -> Vec<Part> {
        match track.plays {
            Plays::Streamed { parts, .. } => parts,
            Plays::Sequence(_) => panic!("an N64 sequence"),
        }
    }

    #[test]
    fn a_pack_reads_each_song_and_says_why_others_are_left_out() {
        let (_dir, file) = written("zootr-custom-pack");
        let read: Vec<_> = (tracks(&file).unwrap().iter())
            .map(|(name, t)| (name.clone(), summary(t)))
            .collect();
        let seq = n64_sequence();
        let n64 = |title| {
            format!(
                "{title} N64, {} bytes, fonts {:?}",
                seq.data.len(),
                seq.fonts
            )
        };
        let want = [
            ("Town_SEQ.xml", "Town 2 s, loops Some(0.5)".to_owned()),
            ("Chest_SEQ.xml_fanfare", "Chest 1 s, loops None".into()),
            ("Lost_SEQ.xml", "its font isn't in the pack".into()),
            ("Old_SEQ.xml", n64("Old")),
            ("Bin_SEQ", n64("Bin")),
            (
                "Own_SEQ.xml",
                format!("Own N64, {} bytes, fonts [64]", seq.data.len()),
            ),
        ];
        let want: Vec<_> = want.into_iter().map(|(n, s)| (n.to_owned(), s)).collect();
        assert_eq!(read, want);
    }

    #[test]
    fn a_binary_sequence_reads_in_either_byte_order_and_refuses_another_kind() {
        let seq = n64_sequence();
        for big in [false, true] {
            assert_eq!(binary(&resource(&seq, big)).unwrap(), seq, "big {big}");
        }
        let bytes = resource(&seq, false);
        let refused = |bytes: &[u8]| binary(bytes).unwrap_err().to_string();
        assert_eq!(
            refused(&bytes[..bytes.len() - 1]),
            "a sequence resource cut short"
        );
        let mut other = bytes.clone();
        other[4] ^= 1;
        assert_eq!(refused(&other), "a resource, not a sequence");
        let mut old = bytes.clone();
        old[8] = 1;
        assert_eq!(
            refused(&old),
            "a sequence resource of version 1: only 2 is read"
        );
        assert_eq!(refused(b"\x07"), "neither a description nor a resource");
    }

    #[test]
    fn a_mono_wav_plays_at_its_rate_and_a_stereo_opus_as_two_channels() {
        let (_dir, file) = written("zootr-custom-pack-decode");
        let mut tracks = tracks(&file).unwrap().into_iter();
        let town = parts(tracks.next().unwrap().1.unwrap());
        let pcm = decode(&file, &town, LONGEST_LOOP).unwrap();
        assert_eq!((pcm.rate, pcm.channels[0].len()), (32_000, 64_000));
        assert_eq!(pcm.channels[0], pcm.channels[1]);
        let looped = Some(Loop {
            start: 16_000,
            end: Some(64_000),
        });
        assert_eq!(pcm.looped, looped);

        let chest = parts(tracks.next().unwrap().1.unwrap());
        let pcm = decode(&file, &chest, LONGEST_LOOP).unwrap();
        assert_eq!(pcm.rate, 48_000);
        let [left, right] = &pcm.channels;
        assert!((left.len() as i64 - 48_000).abs() < 960, "{}", left.len());
        // Each side keeps its own pitch: count the rising zero crossings.
        let pitch = |c: &[f32]| c.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((pitch(left) as i64 - 300).abs() < 5, "{}", pitch(left));
        assert!((pitch(right) as i64 - 600).abs() < 5, "{}", pitch(right));
    }

    #[test]
    fn a_tuning_off_the_files_rate_plays_it_faster_within_a_songs_rates() {
        let chest = |tuned: [f32; 2]| {
            let (dir, file) = packed("zootr-custom-pack-tuning", &fixture_tuned(tuned));
            let track = tracks(&file).unwrap().swap_remove(1).1;
            (dir, file, track)
        };
        let (_dir, file, fast) = chest([3.0; 2]);
        let fast = parts(fast.unwrap());
        assert_eq!(decode(&file, &fast, 1.0).unwrap().rate, 96_000);
        // Left out as the pack is read: a seed would fail on it later.
        for tuned in [[1e5; 2], [1e-4; 2], [0.0; 2], [1.5, 3.0]] {
            let (_dir, _, track) = chest(tuned);
            assert!(track.is_err(), "{tuned:?}");
        }
    }

    #[test]
    fn a_pack_of_no_songs_says_so() {
        let bytes = crate::audio::custom::ootrs::tests::zip(&[("textures/Fake", b"x")]);
        let (_dir, file) = packed("zootr-custom-pack-empty", &bytes);
        let err = tracks(&file).unwrap_err().to_string();
        assert_eq!(err, "no songs in it, under custom/music/");
    }
}
