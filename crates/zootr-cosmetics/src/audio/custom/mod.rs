//! Custom music: the player's own songs, from folders of WAV, Ogg Vorbis
//! and FLAC files and Ship's `.o2r` and `.ootrs` music packs ([`pack`],
//! [`ootrs`]), whose N64 sequences render with the player's N64 ROM
//! ([`sequence`]), each made into a stream the game plays like its own
//! ([`stream`]). Each song picks its pools in its folder's `songs.toml`
//! and joins them as a donor beside the vanilla songs. We ship no audio:
//! a seed carries only the songs its folders hold. See
//! `superpowers/specs/2026-12-20-custom-music-design.md` and
//! `2026-12-20-custom-music-folders-design.md`.

mod decode;
pub mod level;
mod ootrs;
mod pack;
mod resample;
mod sequence;
mod stream;
mod vanilla;
mod write;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use anyhow::{Context, Result};
use ounce_formats::crc32;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use zootr_game::durable;

pub use decode::KINDS;
pub use sequence::N64;
pub use stream::{prepare, stream, wav};
pub use write::write;

use super::{Pool, TRACKS, n64};

/// A custom song's donor id, as `{PREFIX}{id}`.
pub const PREFIX: &str = "custom:";
/// The song folder's list of each song's pools, by its path in the folder.
pub const LIST: &str = "songs.toml";
/// A song's stream, as `{NAME}{id}`, maybe with `_N` after when that
/// name's hash is a game stream's.
pub const NAME: &str = "BGM_Custom_";
/// Audio kinds a song folder doesn't read, by extension: left out with a
/// word, where any other file is no song.
const UNREAD: [&str; 7] = ["mp3", "opus", "m4a", "aac", "aif", "aiff", "wma"];
/// A song shorter than this is left out.
const SHORTEST: f32 = 0.25;
/// A loop longer than this is cut to it.
const LONGEST_LOOP: f32 = 600.0;
/// The largest song file read, in bytes: ten minutes of 24-bit stereo at
/// 192 kHz fit, and a file past it is a mistake.
const LARGEST: u64 = 1 << 30;
/// The most songs one pack holds. A pack past it is left out whole: no
/// real one comes near, and each N64 song is kept in memory.
const MOST_SONGS: usize = 1024;

/// A song in the folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    /// Eight hex digits from its bytes: the same file is the same song on
    /// any machine.
    pub id: String,
    /// Its path in the folder, `/` between folders: its key in [`LIST`].
    pub path: String,
    /// Its file's name without the extension.
    pub title: String,
    /// The pools it joins: looping ones or one-shot ones, never both.
    pub pools: Vec<Pool>,
    /// How long it plays, once cut.
    pub secs: f32,
    /// Where its file says it loops back to, in seconds.
    pub loop_start: Option<f32>,
    /// The music folder it was found in, or none for one of the N64
    /// game's own songs ([`vanilla`]).
    pub folder: Option<PathBuf>,
    source: Source,
    donor: String,
}

/// Where a song's audio is.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    File(PathBuf),
    /// A streamed song's parts in the pack at that path.
    Pack(PathBuf, Vec<pack::Part>),
    /// An N64 sequence, rendered with that ROM.
    Sequence(sequence::Shared, n64::Sequence),
}

impl Song {
    /// Its id as a seed's music names it, `{PREFIX}{id}`.
    pub fn donor(&self) -> &str {
        &self.donor
    }

    /// One of the N64 game's own songs, not a folder's.
    pub fn n64(&self) -> bool {
        self.folder.is_none()
    }

    /// Whether it loops: its pools are looping ones.
    pub fn looping(&self) -> bool {
        looping(&self.pools)
    }

    /// Its length band in `pool`, as a vanilla song's.
    pub fn band(&self, pool: Pool) -> usize {
        pool.band(self.secs, self.looping())
    }

    /// Its audio, decoded up to `secs` seconds.
    fn pcm(&self, secs: f32) -> Result<decode::Pcm> {
        match &self.source {
            Source::File(file) => decode::decode(&read(file)?, &extension(file), secs),
            Source::Pack(file, parts) => pack::decode(file, parts, secs),
            Source::Sequence(rom, seq) => rom.decode(seq, secs),
        }
        .with_context(|| format!("decoding {}", self.path))
    }
}

/// Where the custom songs come from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sources {
    /// The music folders, read in turn: a song in two is the first's.
    pub folders: Vec<PathBuf>,
    /// The N64 ROM whose instruments play the N64 sequences.
    pub rom: Option<PathBuf>,
    /// The pools the player set for the N64 game's songs, by path
    /// (`N64/<title>`), kept in the audio draft as no folder holds them.
    pub n64_pools: BTreeMap<String, Vec<Pool>>,
}

#[cfg(test)]
impl Sources {
    /// `folder` alone, without a ROM.
    pub fn of(folder: &Path) -> Self {
        Self {
            folders: vec![folder.to_owned()],
            ..Self::default()
        }
    }
}

/// The music folders as saved: a list, or the one folder or none that
/// `music` held before several were read.
pub fn saved_folders<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<PathBuf>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Many(Vec<PathBuf>),
        One(Option<PathBuf>),
    }
    Ok(match Saved::deserialize(d)? {
        Saved::Many(folders) => folders,
        Saved::One(folder) => folder.into_iter().collect(),
    })
}

/// What the music folders hold.
#[derive(Debug, Default)]
pub struct Found {
    pub songs: Vec<Song>,
    pub left_out: Vec<LeftOut>,
}

/// A file left out, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOut {
    /// Its music folder, or none for the N64 game's songs.
    pub folder: Option<PathBuf>,
    /// Its path in the folder, empty for the whole folder.
    pub path: String,
    pub why: String,
}

/// The songs in `sources`' folders, then the N64 game's when `n64_music`
/// asks or a custom donor in `named` isn't the folders' (a seed rebuilt
/// from the songs it dealt).
pub fn songs<'a>(
    sources: &Sources,
    n64_music: bool,
    named: impl IntoIterator<Item = &'a String>,
) -> Vec<Song> {
    let songs = found(sources, n64_music).songs;
    let lacks = |d: &String| d.starts_with(PREFIX) && !songs.iter().any(|s| s.donor == *d);
    match !n64_music && sources.rom.is_some() && named.into_iter().any(lacks) {
        true => found(sources, true).songs,
        false => songs,
    }
}

/// The songs `audio` plays: read only when it plays one.
pub fn played(audio: &super::Audio, sources: &Sources) -> Vec<Song> {
    match audio.values().any(|d| d.starts_with(PREFIX)) {
        true => songs(sources, false, audio.values()),
        false => vec![],
    }
}

/// The songs in each of `sources`' folders and their subfolders, then the
/// N64 game's with `n64_music`, each with its pools from its folder's
/// [`LIST`] (an N64 song's from `sources`), or the default. N64 sequences
/// render with `sources`' ROM, opened only if a song needs it. A folder
/// that can't be read is left out whole, with why.
pub fn found(sources: &Sources, n64_music: bool) -> Found {
    found_with(sources, &N64::new(sources.rom.as_deref()), n64_music)
}

fn found_with(sources: &Sources, n64: &N64, n64_music: bool) -> Found {
    let mut found = Found::default();
    for folder in &sources.folders {
        if let Err(e) = found.folder(folder, n64) {
            let why = format!("{e:#}");
            found.left_out.push(LeftOut {
                folder: Some(folder.clone()),
                path: String::new(),
                why,
            });
        }
    }
    if n64_music {
        match vanilla::songs(n64, &sources.n64_pools) {
            Ok(songs) => songs
                .into_iter()
                .for_each(|(path, s)| found.add(None, path, s)),
            Err(e) => found.add(None, vanilla::FOLDER.to_owned(), Err(e)),
        }
    }
    found
}

impl Found {
    /// Each song in `folder`, with its pools from the folder's list.
    fn folder(&mut self, folder: &Path, n64: &N64) -> Result<()> {
        let pools = list(folder)?;
        let at = Some(folder);
        for file in files(folder)? {
            let path = (file.strip_prefix(folder)?.components())
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let tracks = match extension(&file).as_str() {
                pack::KIND => pack::tracks(&file),
                ootrs::KIND => ootrs::tracks(&file),
                pack::OLD => Err(anyhow::anyhow!(
                    "an .otr pack, Ship's older kind: only .o2r packs are read"
                )),
                ext if UNREAD.contains(&ext) => Err(anyhow::anyhow!(
                    "an .{ext} file: only .wav, .ogg and .flac songs are read"
                )),
                _ => {
                    let song = song(&file, &path, pools.get(&path));
                    self.add(at, path, song);
                    continue;
                }
            };
            match tracks {
                Ok(tracks) => {
                    for (name, track) in tracks {
                        let path = format!("{path}/{name}");
                        let song =
                            track.and_then(|t| packed(&file, &path, t, pools.get(&path), n64));
                        self.add(at, path, song);
                    }
                }
                Err(e) => self.add(at, path, Err(e)),
            }
        }
        Ok(())
    }

    /// `song` at `path` in `folder`, or why it's left out: a song already
    /// found is.
    fn add(&mut self, folder: Option<&Path>, path: String, song: Result<Song>) {
        let folder = folder.map(Path::to_owned);
        let why = match song {
            Ok(song) => match self.songs.iter().find(|s| s.id == song.id) {
                Some(same) => match &same.folder {
                    Some(other) if same.folder != folder => {
                        format!("the same song as {} in {}", same.path, other.display())
                    }
                    _ => format!("the same song as {}", same.path),
                },
                None => return self.songs.push(Song { folder, ..song }),
            },
            Err(e) => format!("{e:#}"),
        };
        self.left_out.push(LeftOut { folder, path, why });
    }
}

/// Sets the song at `path` in `folder` to join `pools`, in the folder's
/// [`LIST`], the other songs' pools kept.
pub fn set_pools(folder: &Path, path: &str, pools: &[Pool]) -> Result<()> {
    zootr_game::doors::writes(folder)?;
    let pools = checked(pools)?;
    let mut all = list(folder)?;
    all.insert(path.to_owned(), pools);
    let file = folder.join(LIST);
    durable::replace(&file, toml::to_string(&all)?)
        .with_context(|| format!("writing {}", file.display()))
}

/// Each song's pools as `folder`'s [`LIST`] names them.
fn list(folder: &Path) -> Result<BTreeMap<String, Vec<Pool>>> {
    let list = folder.join(LIST);
    match list.exists() {
        true => toml::from_str(&std::fs::read_to_string(&list)?)
            .with_context(|| format!("{} isn't a list of pools", list.display())),
        false => Ok(BTreeMap::new()),
    }
}

/// The song in `file`, at `path` in its folder, joining `pools`.
fn song(file: &Path, path: &str, pools: Option<&Vec<Pool>>) -> Result<Song> {
    let ext = extension(file);
    let title = (file.file_stem()).map_or(String::new(), |s| s.to_string_lossy().into_owned());
    let pools = match pools {
        Some(pools) => checked(pools)?,
        None => default_pools(&title),
    };
    static SONGS: Kept<Heard> = LazyLock::new(Mutex::default);
    let most = limit(&pools);
    let heard = kept(&SONGS, file, most, || {
        let bytes = read(file)?;
        let info = decode::info(&bytes, &ext)?;
        let frames = match info.frames {
            Some(frames) => frames,
            None => decode::decode(&bytes, &ext, most)?.channels[0].len() as u64,
        };
        Ok(Heard {
            secs: frames as f32 / info.rate as f32,
            loop_start: info.looped.map(|l| l.start as f32 / info.rate as f32),
            source: Source::File(file.to_owned()),
            digest: Sha256::digest(&bytes).to_vec(),
        })
    })?;
    made(heard, path, title, pools)
}

/// What reading files gave, by each one's path, size and time of change,
/// and the longest it was read for.
type Kept<T> = LazyLock<Mutex<HashMap<(PathBuf, u64, SystemTime, u32), T>>>;

/// What `read` gives of `file`, read up to `most` seconds: kept for the
/// process while the file's size and time hold, as the pane scans its
/// folders again on every change.
fn kept<T: Clone>(
    seen: &Kept<T>,
    file: &Path,
    most: f32,
    read: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let meta = std::fs::metadata(file)?;
    let key = (
        file.to_owned(),
        meta.len(),
        meta.modified()?,
        most.to_bits(),
    );
    if let Some(kept) = seen.lock().unwrap().get(&key) {
        return Ok(kept.clone());
    }
    let given = read()?;
    seen.lock().unwrap().insert(key, given.clone());
    Ok(given)
}

/// What a song plays: its length and loop, where its audio is, and the
/// digest its id comes from.
#[derive(Clone)]
struct Heard {
    secs: f32,
    loop_start: Option<f32>,
    source: Source,
    digest: Vec<u8>,
}

/// The song `heard` makes, at `path`, titled `title`, joining `pools`: cut
/// to their longest, or left out when it's too short to hear.
fn made(heard: Heard, path: &str, title: String, pools: Vec<Pool>) -> Result<Song> {
    anyhow::ensure!(heard.secs >= SHORTEST, "shorter than {SHORTEST} s");
    let id = id(&heard.digest);
    Ok(Song {
        donor: format!("{PREFIX}{id}"),
        id,
        path: path.to_owned(),
        title,
        secs: heard.secs.min(limit(&pools)),
        loop_start: heard.loop_start,
        pools,
        folder: None,
        source: heard.source,
    })
}

/// N64 sequence `seq` as `rom` plays it, measured up to `most` seconds.
fn sequence_heard(rom: sequence::Shared, seq: n64::Sequence, most: f32) -> Result<Heard> {
    let (secs, loop_start) = rom.measure(&seq, most)?;
    Ok(Heard {
        secs,
        loop_start,
        digest: rom.digest(&seq),
        source: Source::Sequence(rom, seq),
    })
}

/// The song `track` in the pack at `file`, at `path` in its folder,
/// joining `pools`. Its title is `pack: title`. An N64 sequence renders
/// with `n64`'s ROM, whose build joins its id.
fn packed(
    file: &Path,
    path: &str,
    track: pack::Track,
    pools: Option<&Vec<Pool>>,
    n64: &N64,
) -> Result<Song> {
    let pools = match pools {
        Some(pools) => checked(pools)?,
        None => default_pools(&track.name),
    };
    let heard = match track.plays {
        pack::Plays::Streamed {
            secs,
            loop_start,
            parts,
            digest,
        } => Heard {
            secs,
            loop_start,
            source: Source::Pack(file.to_owned(), parts),
            digest,
        },
        pack::Plays::Sequence(seq) => sequence_heard(n64.get()?, seq, limit(&pools))?,
    };
    let pack = (file.file_stem()).map_or(String::new(), |s| s.to_string_lossy().into_owned());
    made(heard, path, format!("{pack}: {}", track.title), pools)
}

/// The bytes of song file `file`, when it's no larger than [`LARGEST`].
fn read(file: &Path) -> Result<Vec<u8>> {
    let size = std::fs::metadata(file)?.len();
    anyhow::ensure!(size <= LARGEST, "{size} bytes, over {LARGEST}");
    Ok(std::fs::read(file)?)
}

/// The id of a song whose bytes have the SHA-256 `digest`: its crc32.
fn id(digest: &[u8]) -> String {
    format!("{:08x}", crc32(digest))
}

/// `pools` as a song may take them: some, each music, all of one kind.
fn checked(pools: &[Pool]) -> Result<Vec<Pool>> {
    anyhow::ensure!(!pools.is_empty(), "it takes no pools");
    for pool in pools {
        anyhow::ensure!(
            matches!(
                pool,
                Pool::Area | Pool::Battle | Pool::Fanfare | Pool::Event
            ),
            "a song can't take {}",
            pool.word()
        );
    }
    anyhow::ensure!(
        looping(pools) || pools.iter().all(|p| !loops(*p)),
        "it takes looping pools and one-shot pools: pick one kind"
    );
    Ok(pools.to_vec())
}

/// Fanfare when the title's last `_` word is `fanfare`, else area.
fn default_pools(title: &str) -> Vec<Pool> {
    match title.rsplit('_').next() {
        Some(word) if word.eq_ignore_ascii_case("fanfare") => vec![Pool::Fanfare],
        _ => vec![Pool::Area],
    }
}

/// Whether a song in `pools` loops: they're looping ones.
fn looping(pools: &[Pool]) -> bool {
    pools.iter().all(|&p| loops(p))
}

/// Whether a song in `pool` loops.
fn loops(pool: Pool) -> bool {
    matches!(pool, Pool::Area | Pool::Battle)
}

/// The longest a song in `pools` plays: a loop ten minutes, a one-shot
/// no longer than any vanilla one-shot of each of its pools.
fn limit(pools: &[Pool]) -> f32 {
    (pools.iter())
        .map(|&pool| match loops(pool) {
            true => LONGEST_LOOP,
            false => (TRACKS.iter())
                .filter(|t| t.pool == pool && !t.looping)
                .map(|t| t.secs)
                .fold(0.0, f32::max),
        })
        .fold(f32::INFINITY, f32::min)
}

fn extension(file: &Path) -> String {
    (file.extension()).map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase())
}

/// The song files under `folder`, sorted, each folder read once however
/// many links lead to it.
fn files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut out = vec![];
    let mut dirs = vec![folder.to_owned()];
    let mut read = HashSet::new();
    while let Some(dir) = dirs.pop() {
        let real = (dir.canonicalize()).with_context(|| format!("reading {}", dir.display()))?;
        if !read.insert(real) {
            continue;
        }
        let entries =
            std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?;
        for entry in entries {
            let path = entry?.path();
            if path.is_dir() {
                dirs.push(path);
            } else if (KINDS.iter().chain(&UNREAD))
                .chain(&[pack::KIND, pack::OLD, ootrs::KIND])
                .any(|k| *k == extension(&path))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A folder of `songs` (path, seconds of a 440 Hz tone at 44.1 kHz)
    /// and `list` as its [`LIST`].
    pub(crate) fn folder(name: &str, songs: &[(&str, f32)], list: &str) -> scratch::Scratch {
        let dir = scratch::dir(name);
        for (i, (path, secs)) in songs.iter().enumerate() {
            let n = (secs * 44_100.0) as usize;
            let tone: Vec<i16> = (0..n)
                .map(|t| {
                    let x = 2.0 * std::f32::consts::PI * (440.0 + i as f32) * t as f32 / 44_100.0;
                    (x.sin() * 8000.0) as i16
                })
                .collect();
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, decode::tests::wav(&[tone], 44_100, None)).unwrap();
        }
        if !list.is_empty() {
            std::fs::write(dir.join(LIST), list).unwrap();
        }
        dir
    }

    #[test]
    fn a_folder_reads_each_song_with_its_pools() {
        let dir = folder(
            "zootr-custom-found",
            &[
                ("Town.wav", 2.0),
                ("Chest_fanfare.wav", 1.0),
                ("boss/Big.wav", 1.5),
                ("Tick.wav", 0.1),
                ("Both.wav", 1.0),
            ],
            "\"boss/Big.wav\" = [\"battle\"]\n\"Both.wav\" = [\"area\", \"fanfare\"]\n",
        );
        std::fs::write(dir.join("notes.txt"), "not a song").unwrap();
        std::fs::write(dir.join("Other.mp3"), "not read").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&*dir, dir.join("boss/again")).unwrap();
        let found = found(&Sources::of(&dir), false);
        let songs: Vec<_> = (found.songs.iter())
            .map(|s| (s.path.as_str(), s.pools.clone(), s.looping()))
            .collect();
        assert_eq!(
            songs,
            [
                ("Chest_fanfare.wav", vec![Pool::Fanfare], false),
                ("Town.wav", vec![Pool::Area], true),
                ("boss/Big.wav", vec![Pool::Battle], true),
            ]
        );
        let left: Vec<_> = found.left_out.iter().map(|l| l.path.as_str()).collect();
        assert_eq!(left, ["Both.wav", "Other.mp3", "Tick.wav"]);
        assert!((found.songs[1].secs - 2.0).abs() < 0.01);
        assert_eq!(found.songs[1].id.len(), 8);
        assert_eq!(
            found.songs[1].donor(),
            format!("custom:{}", found.songs[1].id)
        );
    }

    #[test]
    fn a_song_that_changed_is_read_again() {
        let dir = folder("zootr-custom-changed", &[("Town.wav", 1.0)], "");
        let secs = || found(&Sources::of(&dir), false).songs[0].secs;
        assert!((secs() - 1.0).abs() < 0.01);
        let tone = vec![100; 2 * 44_100];
        let wav = decode::tests::wav(&[tone], 44_100, None);
        std::fs::write(dir.join("Town.wav"), wav).unwrap();
        assert!((secs() - 2.0).abs() < 0.01);
    }

    /// [`folder`] with `Town.wav`, the pack fixture in `packs/`, an
    /// `.ootrs` of the fake ROM's sequence, and an `.otr`.
    fn with_packs(name: &str) -> scratch::Scratch {
        let dir = folder(
            name,
            &[("Town.wav", 1.0)],
            "\"packs/Fake.o2r/Town_SEQ.xml\" = [\"battle\"]\n",
        );
        std::fs::create_dir_all(dir.join("packs")).unwrap();
        std::fs::write(dir.join("packs/Fake.o2r"), pack::tests::fixture()).unwrap();
        let seq = pack::tests::n64_sequence();
        let meta = format!("Fake_Song\n{:x}\nfanfare\n", seq.fonts[0]);
        let ootrs = ootrs::tests::zip(&[("song.seq", &seq.data), ("song.meta", meta.as_bytes())]);
        std::fs::write(dir.join("Fake.ootrs"), ootrs).unwrap();
        std::fs::write(dir.join("Older.otr"), b"MPQ").unwrap();
        dir
    }

    #[test]
    fn a_packs_songs_join_the_folder_by_title_and_an_otr_is_left_out() {
        let dir = with_packs("zootr-custom-packs");
        let rom = n64::fixture::rom_with(n64::fixture::ONE_NOTE);
        let found = found_with(&Sources::of(&dir), &N64::from(rom), false);
        let songs: Vec<_> = (found.songs.iter())
            .map(|s| (s.path.as_str(), s.title.as_str(), s.pools.clone()))
            .collect();
        assert_eq!(
            songs,
            [
                (
                    "Fake.ootrs/Fake Song_fanfare",
                    "Fake: Fake Song",
                    vec![Pool::Fanfare]
                ),
                ("Town.wav", "Town", vec![Pool::Area]),
                (
                    "packs/Fake.o2r/Town_SEQ.xml",
                    "Fake: Town",
                    vec![Pool::Battle]
                ),
                (
                    "packs/Fake.o2r/Chest_SEQ.xml_fanfare",
                    "Fake: Chest",
                    vec![Pool::Fanfare]
                ),
            ]
        );
        let left: Vec<_> = (found.left_out.iter())
            .map(|l| (l.path.as_str(), l.why.as_str()))
            .collect();
        let otr = "an .otr pack, Ship's older kind: only .o2r packs are read";
        let own = "brings its own instruments, which aren't read yet";
        // The same notes on the same fonts are one song, whichever file holds them.
        let same = "the same song as Fake.ootrs/Fake Song_fanfare";
        assert_eq!(
            left,
            [
                ("Older.otr", otr),
                ("packs/Fake.o2r/Lost_SEQ.xml", "its font isn't in the pack"),
                ("packs/Fake.o2r/Old_SEQ.xml", same),
                ("packs/Fake.o2r/Bin_SEQ", same),
                ("packs/Fake.o2r/Own_SEQ.xml", own),
            ]
        );
        let pcm = found.songs[3].pcm(LONGEST_LOOP).unwrap();
        assert_eq!(pcm.rate, 48_000);
        assert_ne!(pcm.channels[0], pcm.channels[1]);
        let n64 = &found.songs[0];
        let pcm = n64.pcm(LONGEST_LOOP).unwrap();
        assert_eq!(pcm.rate, 32_000);
        assert_eq!(
            pcm.channels[0].len(),
            (n64.secs * 32_000.0).round() as usize
        );
    }

    /// Each folder's songs join with their own list's pools and know their
    /// folder, a song found in an earlier folder is left out naming it,
    /// and a folder that can't be read is left out whole.
    #[test]
    fn each_folder_reads_its_own_songs_and_a_song_in_two_is_the_firsts() {
        let one = folder("zootr-folders-one", &[("Woods.wav", 1.0)], "");
        let two = folder(
            "zootr-folders-two",
            &[("Same.wav", 1.0), ("Other.wav", 1.5)],
            "\"Other.wav\" = [\"battle\"]\n",
        );
        let gone = one.join("gone");
        let sources = Sources {
            folders: vec![one.to_path_buf(), two.to_path_buf(), gone.clone()],
            ..Sources::default()
        };
        let found = found(&sources, false);
        let at: Vec<_> = (found.songs.iter())
            .map(|s| (s.path.as_str(), s.folder.as_deref(), s.pools.clone()))
            .collect();
        assert_eq!(
            at,
            [
                ("Woods.wav", Some(&*one), vec![Pool::Area]),
                ("Other.wav", Some(&*two), vec![Pool::Battle]),
            ]
        );
        assert!(found.songs.iter().all(|s| !s.n64()));
        let left: Vec<_> = (found.left_out.iter())
            .map(|l| (l.folder.as_deref(), l.path.as_str()))
            .collect();
        assert_eq!(left, [(Some(&*two), "Same.wav"), (Some(&*gone), "")]);
        let same = format!("the same song as Woods.wav in {}", one.display());
        assert_eq!(found.left_out[0].why, same);
    }

    #[test]
    fn the_n64_songs_without_a_rom_are_left_out_once() {
        let found = found(&Sources::default(), true);
        assert!(found.songs.is_empty());
        let pick = "an N64 sequence: pick your N64 ROM in Settings, Audio, to play it";
        let left = LeftOut {
            folder: None,
            path: "N64".to_owned(),
            why: pick.to_owned(),
        };
        assert_eq!(found.left_out, [left]);
    }

    #[test]
    fn an_n64_sequence_without_a_rom_is_left_out_saying_where_to_pick_one() {
        let dir = with_packs("zootr-custom-packs-no-rom");
        let found = found(&Sources::of(&dir), false);
        let why = |path: &str| {
            (found.left_out.iter())
                .find(|l| l.path == path)
                .map(|l| l.why.clone())
        };
        let pick = "an N64 sequence: pick your N64 ROM in Settings, Audio, to play it";
        assert_eq!(why("packs/Fake.o2r/Old_SEQ.xml").as_deref(), Some(pick));
        assert_eq!(why("Fake.ootrs/Fake Song_fanfare").as_deref(), Some(pick));
        assert_eq!(
            found.songs.len(),
            3,
            "the streamed songs and the loose file"
        );
    }

    #[test]
    fn a_songs_pools_are_written_beside_the_others() {
        let dir = folder(
            "zootr-custom-set-pools",
            &[("Town.wav", 1.0), ("boss/Big.wav", 1.0)],
            "\"Town.wav\" = [\"battle\"]\n",
        );
        set_pools(&dir, "boss/Big.wav", &[Pool::Fanfare, Pool::Event]).unwrap();
        let pools = |path: &str| {
            let found = found(&Sources::of(&dir), false);
            found
                .songs
                .into_iter()
                .find(|s| s.path == path)
                .unwrap()
                .pools
        };
        assert_eq!(pools("Town.wav"), [Pool::Battle]);
        assert_eq!(pools("boss/Big.wav"), [Pool::Fanfare, Pool::Event]);
        let refused = set_pools(&dir, "Town.wav", &[Pool::Area, Pool::Fanfare]);
        assert!(refused.is_err(), "a loop and a one-shot pool together");
        assert_eq!(
            pools("Town.wav"),
            [Pool::Battle],
            "a refused set writes nothing"
        );
    }

    #[test]
    fn a_one_shot_is_cut_to_its_pools_longest() {
        let longest = limit(&[Pool::Fanfare]);
        assert!(longest > 12.0 && longest < 20.0, "{longest}");
        assert_eq!(limit(&[Pool::Area]), LONGEST_LOOP);
        assert_eq!(limit(&[Pool::Fanfare, Pool::Event]), longest);
    }
}
