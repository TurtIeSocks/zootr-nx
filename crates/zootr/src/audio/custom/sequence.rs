//! Songs that are N64 sequences, from Ship's packs: note data, rendered
//! with the instruments of the player's own N64 ROM (`audio::n64`). See
//! `superpowers/specs/2026-12-20-n64-sequence-packs-design.md`.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use anyhow::{Context, Result, anyhow, ensure};
use sha2::{Digest, Sha256};

use super::decode::{Loop, Pcm};
use crate::audio::n64::driver::RATE;
use crate::audio::n64::{Rom, Sequence, synth};

/// Bumped when a render changes, so a song's cached stream is made again.
pub const RENDER: &str = "n64 render 1";
/// The most fonts a sequence loads, as Ship reads them.
pub const FONTS: usize = 16;
/// The largest N64 sequence read, in bytes: a sequence reaches its own
/// parts by 16-bit offsets, so nothing past this plays.
pub const LARGEST: u64 = 1 << 16;

/// The player's N64 ROM, opened when a song first needs it.
pub struct N64 {
    path: Option<PathBuf>,
    rom: OnceLock<Result<Shared, String>>,
}

impl N64 {
    /// The ROM at `path`, or none set.
    pub fn new(path: Option<&Path>) -> N64 {
        N64 {
            path: path.map(Path::to_owned),
            rom: OnceLock::new(),
        }
    }

    /// The ROM, opened.
    pub fn get(&self) -> Result<Shared> {
        let rom = self.rom.get_or_init(|| {
            let path = (self.path.as_deref())
                .ok_or("an N64 sequence: pick your N64 ROM in Settings, Audio, to play it")?;
            Rom::open(path)
                .map(|rom| Shared(Arc::new(rom)))
                .map_err(|e| format!("{e:#}"))
        });
        rom.clone().map_err(|e| anyhow!(e))
    }
}

#[cfg(test)]
impl From<Rom> for N64 {
    fn from(rom: Rom) -> N64 {
        N64 {
            path: None,
            rom: OnceLock::from(Ok(Shared(Arc::new(rom)))),
        }
    }
}

/// An opened ROM, shared by the songs that render with it.
#[derive(Clone)]
pub struct Shared(Arc<Rom>);

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "the {} ROM", self.0.build)
    }
}

impl PartialEq for Shared {
    fn eq(&self, other: &Shared) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Shared {
    /// What `seq` plays with this ROM, as a song's id takes it: its data,
    /// its fonts, the ROM's build and the render's version.
    pub fn digest(&self, seq: &Sequence) -> Vec<u8> {
        let mut digest = Sha256::new();
        for part in [
            &seq.data,
            &seq.fonts,
            self.0.build.as_bytes(),
            RENDER.as_bytes(),
        ] {
            digest.update((part.len() as u64).to_le_bytes());
            digest.update(part);
        }
        digest.finalize().to_vec()
    }

    /// The ROM's own sequence `i`, with its fonts.
    pub fn song(&self, i: usize) -> Result<Sequence> {
        self.0.song(i)
    }

    /// `seq` checked to play with this ROM's instruments: how long it
    /// plays up to `most` seconds, and where it loops back to.
    pub fn measure(&self, seq: &Sequence, most: f32) -> Result<(f32, Option<f32>)> {
        ensure!(
            (1..=FONTS).contains(&seq.fonts.len()),
            "{} fonts, where a sequence loads 1 to {FONTS}",
            seq.fonts.len()
        );
        ensure!(
            seq.fonts.iter().all(|&f| usize::from(f) < self.0.fonts()),
            "brings its own instruments, which aren't read yet"
        );
        // Kept for the process: the pane reads its folder again on every
        // change, and the N64 game's songs alone are some seventy.
        type Measured = HashMap<(Vec<u8>, u32), synth::Length>;
        static MEASURED: LazyLock<Mutex<Measured>> = LazyLock::new(Mutex::default);
        let key = (self.digest(seq), most.to_bits());
        let kept = MEASURED.lock().unwrap().get(&key).copied();
        let length = match kept {
            Some(length) => length,
            None => {
                let length = synth::measure(&self.0, seq.clone(), updates(most))?;
                MEASURED.lock().unwrap().insert(key, length);
                length
            }
        };
        let secs = |samples: usize| samples as f32 / RATE as f32;
        Ok((
            secs(length.samples).min(most),
            length.looped.map(|(start, _)| secs(start)),
        ))
    }

    /// `seq` rendered up to `secs` seconds, at 32 kHz with its loop.
    pub fn decode(&self, seq: &Sequence, secs: f32) -> Result<Pcm> {
        let render = synth::render(&self.0, seq.clone(), updates(secs))
            .context("rendering an N64 sequence")?;
        let most = (secs * RATE as f32) as usize;
        let channel = |s: Vec<i16>| -> Vec<f32> {
            s.iter()
                .take(most)
                .map(|&x| f32::from(x) / 32768.0)
                .collect()
        };
        let looped = (render.length.looped)
            .filter(|&(_, end)| end <= most)
            .map(|(start, end)| Loop {
                start: start as u64,
                end: Some(end as u64),
            });
        Ok(Pcm {
            channels: [channel(render.left), channel(render.right)],
            rate: RATE,
            looped,
        })
    }
}

/// The updates that cover `secs` seconds of the game's 16.7 ms frames.
fn updates(secs: f32) -> u32 {
    (secs * 6_000_000.0 / 100_278.0).ceil() as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::n64::driver::tests::{ONE_NOTE, rom_with};

    #[test]
    fn a_sequence_plays_with_the_roms_fonts_and_renders_at_32_khz() {
        let rom = rom_with(ONE_NOTE);
        let seq = rom.song(0).unwrap();
        let n64 = N64::from(rom);
        let shared = n64.get().unwrap();
        let (secs, loop_start) = shared.measure(&seq, 600.0).unwrap();
        assert!(secs > 0.5 && secs < 10.0, "{secs}");
        assert_eq!(loop_start, None);
        let pcm = shared.decode(&seq, 600.0).unwrap();
        assert_eq!(pcm.rate, 32_000);
        assert_eq!(pcm.channels[0].len(), (secs * 32_000.0).round() as usize);
        assert!(pcm.channels[0].iter().any(|&s| s != 0.0));

        let short = shared.decode(&seq, 0.25).unwrap();
        assert_eq!(short.channels[0].len(), 8_000);

        let custom = Sequence {
            fonts: vec![0x40],
            ..seq
        };
        let err = shared.measure(&custom, 600.0).unwrap_err();
        assert_eq!(
            err.to_string(),
            "brings its own instruments, which aren't read yet"
        );
    }

    #[test]
    fn a_sequence_without_a_rom_says_where_to_pick_one() {
        let err = N64::new(None).get().unwrap_err();
        assert!(err.to_string().contains("Settings, Audio"), "{err}");
        let err = N64::new(Some(Path::new("/no/such.z64"))).get().unwrap_err();
        assert!(err.to_string().contains("/no/such.z64"), "{err}");
    }
}
