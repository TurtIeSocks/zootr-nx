//! Custom music: the player's own songs, from a folder of WAV, Ogg Vorbis
//! and FLAC files and Ship's `.o2r` and `.ootrs` music packs ([`pack`],
//! [`ootrs`]), whose N64 sequences render with the player's N64 ROM
//! ([`sequence`]), each made into a stream the game plays like its own
//! ([`stream`]). Each song picks its pools in the folder's `songs.toml`
//! and joins them as a donor beside the vanilla songs. We ship no audio:
//! a seed carries only the songs its folder holds. See
//! `superpowers/specs/2026-12-20-custom-music-design.md`.

mod decode;
pub mod level;
mod ootrs;
mod pack;
mod resample;
mod sequence;
mod stream;
mod write;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ounce_formats::crc32;
use sha2::{Digest, Sha256};

pub use decode::KINDS;
pub use sequence::N64;
pub use stream::{prepare, stream, wav};
pub use write::write;

use super::{Pool, TRACKS};

/// A custom song's donor id, as `{PREFIX}{id}`.
pub const PREFIX: &str = "custom:";
/// The song folder's list of each song's pools, by its path in the folder.
pub const LIST: &str = "songs.toml";
/// A song's stream, as `{NAME}{id}`, maybe with `_N` after when that
/// name's hash is a game stream's.
pub const NAME: &str = "BGM_Custom_";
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
    Sequence(sequence::Shared, crate::audio::n64::Sequence),
}

impl Song {
    /// Its id as a seed's music names it, `{PREFIX}{id}`.
    pub fn donor(&self) -> &str {
        &self.donor
    }

    /// Whether it loops: its pools are looping ones.
    pub fn looping(&self) -> bool {
        self.pools.iter().all(|p| loops(*p))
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

/// What a song folder holds.
#[derive(Debug, Default)]
pub struct Found {
    pub songs: Vec<Song>,
    /// The files left out, by path in the folder, each with why.
    pub left_out: Vec<(String, String)>,
}

/// The songs in `folder`, none without one, N64 sequences rendered with
/// the ROM at `rom`.
pub fn songs(folder: Option<&Path>, rom: Option<&Path>) -> Result<Vec<Song>> {
    match folder {
        Some(folder) => Ok(found(folder, rom)?.songs),
        None => Ok(vec![]),
    }
}

/// The songs `audio` plays from `folder`: read only when it plays one.
pub fn played(
    audio: &super::Audio,
    folder: Option<&Path>,
    rom: Option<&Path>,
) -> Result<Vec<Song>> {
    match audio.values().any(|d| d.starts_with(PREFIX)) {
        true => songs(
            Some(folder.context("the seed plays custom songs with no music folder")?),
            rom,
        ),
        false => Ok(vec![]),
    }
}

/// The songs in `folder` and its subfolders, with their pools from its
/// [`LIST`], or the default. N64 sequences render with the ROM at `rom`,
/// opened only if a pack holds one.
pub fn found(folder: &Path, rom: Option<&Path>) -> Result<Found> {
    found_with(folder, &N64::new(rom))
}

fn found_with(folder: &Path, n64: &N64) -> Result<Found> {
    let pools = list(folder)?;
    let mut found = Found::default();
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
            _ => {
                let song = song(&file, &path, pools.get(&path));
                found.add(path, song);
                continue;
            }
        };
        match tracks {
            Ok(tracks) => {
                for (name, track) in tracks {
                    let path = format!("{path}/{name}");
                    let song = track.and_then(|t| packed(&file, &path, t, pools.get(&path), n64));
                    found.add(path, song);
                }
            }
            Err(e) => found.add(path, Err(e)),
        }
    }
    Ok(found)
}

impl Found {
    /// `song` at `path`, or why it's left out: a song already found is.
    fn add(&mut self, path: String, song: Result<Song>) {
        match song {
            Ok(song) => match self.songs.iter().find(|s| s.id == song.id) {
                Some(same) => {
                    (self.left_out).push((path, format!("the same song as {}", same.path)))
                }
                None => self.songs.push(song),
            },
            Err(e) => self.left_out.push((path, format!("{e:#}"))),
        }
    }
}

/// Sets the song at `path` in `folder` to join `pools`, in the folder's
/// [`LIST`], the other songs' pools kept.
pub fn set_pools(folder: &Path, path: &str, pools: &[Pool]) -> Result<()> {
    let pools = checked(pools)?;
    let mut all = list(folder)?;
    all.insert(path.to_owned(), pools);
    let file = folder.join(LIST);
    std::fs::write(&file, toml::to_string(&all)?)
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
    let bytes = read(file)?;
    let info = decode::info(&bytes, &ext)?;
    let frames = match info.frames {
        Some(frames) => frames,
        None => decode::decode(&bytes, &ext, limit(&pools))?.channels[0].len() as u64,
    };
    let whole = frames as f32 / info.rate as f32;
    anyhow::ensure!(whole >= SHORTEST, "shorter than {SHORTEST} s");
    let id = id(&Sha256::digest(&bytes));
    Ok(Song {
        donor: format!("{PREFIX}{id}"),
        id,
        path: path.to_owned(),
        title,
        secs: whole.min(limit(&pools)),
        loop_start: info.looped.map(|l| l.start as f32 / info.rate as f32),
        pools,
        source: Source::File(file.to_owned()),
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
    let (secs, loop_start, source, digest) = match track.plays {
        pack::Plays::Streamed {
            secs,
            loop_start,
            parts,
            digest,
        } => (
            secs,
            loop_start,
            Source::Pack(file.to_owned(), parts),
            digest,
        ),
        pack::Plays::Sequence(seq) => {
            let rom = n64.get()?;
            let (secs, loop_start) = rom.measure(&seq, limit(&pools))?;
            let digest = rom.digest(&seq);
            (secs, loop_start, Source::Sequence(rom, seq), digest)
        }
    };
    anyhow::ensure!(secs >= SHORTEST, "shorter than {SHORTEST} s");
    let id = id(&digest);
    let pack = (file.file_stem()).map_or(String::new(), |s| s.to_string_lossy().into_owned());
    Ok(Song {
        donor: format!("{PREFIX}{id}"),
        id,
        path: path.to_owned(),
        title: format!("{pack}: {}", track.title),
        secs: secs.min(limit(&pools)),
        loop_start,
        pools,
        source,
    })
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
            pool.name()
        );
    }
    anyhow::ensure!(
        pools.iter().all(|p| loops(*p)) || pools.iter().all(|p| !loops(*p)),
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

/// The song files under `folder`, sorted.
fn files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut out = vec![];
    let mut dirs = vec![folder.to_owned()];
    while let Some(dir) = dirs.pop() {
        let entries =
            std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?;
        for entry in entries {
            let path = entry?.path();
            if path.is_dir() {
                dirs.push(path);
            } else if (KINDS.iter().chain(&[pack::KIND, pack::OLD, ootrs::KIND]))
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
        let found = found(&dir, None).unwrap();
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
        let left: Vec<_> = found.left_out.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(left, ["Both.wav", "Tick.wav"]);
        assert!((found.songs[1].secs - 2.0).abs() < 0.01);
        assert_eq!(found.songs[1].id.len(), 8);
        assert_eq!(
            found.songs[1].donor(),
            format!("custom:{}", found.songs[1].id)
        );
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
        let rom =
            crate::audio::n64::driver::tests::rom_with(crate::audio::n64::driver::tests::ONE_NOTE);
        let found = found_with(&dir, &N64::from(rom)).unwrap();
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
            .map(|(p, why)| (p.as_str(), why.as_str()))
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

    #[test]
    fn an_n64_sequence_without_a_rom_is_left_out_saying_where_to_pick_one() {
        let dir = with_packs("zootr-custom-packs-no-rom");
        let found = found(&dir, None).unwrap();
        let why = |path: &str| {
            (found.left_out.iter())
                .find(|(p, _)| p == path)
                .map(|(_, why)| why.clone())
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
            let found = found(&dir, None).unwrap();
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
