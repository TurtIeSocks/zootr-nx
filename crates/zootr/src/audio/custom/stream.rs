//! A song made into a stream the game plays: brought to 48 kHz and to its
//! pools' loudness, cut to its limit with a fade, encoded to DSP-ADPCM, and kept in the cache so each
//! song is encoded once.

use anyhow::{Context, Result};

use super::decode::{self, Pcm};
use super::level::{self, Loudness};
use super::resample::{RATE, resample};
use super::{Song, extension, limit, read};

/// Bumped when a change to the making changes the streams made, so the
/// cache makes them again.
const VERSION: u32 = 2;
/// How long a cut song fades out, in seconds.
const FADE: f32 = 1.0;

/// `song`'s stream, from the cache or made now.
pub fn stream(song: &Song) -> Result<Vec<u8>> {
    let file = cached(song)?;
    let limit = limit(&song.pools);
    if let Ok(made) = std::fs::read(&file) {
        return Ok(made);
    }
    let bytes = read(&song.file)?;
    // Past the limit, so the cut sees the song goes on and fades it.
    let pcm = decode::decode(&bytes, &extension(&song.file), limit + FADE)
        .with_context(|| format!("decoding {}", song.path))?;
    let made = make(pcm, song.looping(), limit, level::target(&song.pools))?;
    std::fs::create_dir_all(file.parent().context("a cache folder")?)?;
    // Written whole, then renamed: a seed racing the encode never reads half.
    let part = file.with_extension("part");
    std::fs::write(&part, &made)?;
    std::fs::rename(&part, &file)?;
    Ok(made)
}

/// Where the cache keeps `song`'s stream.
fn cached(song: &Song) -> Result<std::path::PathBuf> {
    let kind = if song.looping() { "loop" } else { "once" };
    let limit = limit(&song.pools);
    let name = format!(
        "{}-{kind}-{}-v{VERSION}.bwav",
        song.id,
        (limit * 1000.0) as u32
    );
    Ok(crate::game::cache()?.join("custom-music").join(name))
}

/// Makes the streams of `songs` the cache lacks, telling `say` which one
/// it makes as it goes: a seed's build then finds each made.
pub fn prepare(songs: &[&Song], say: impl Fn(String)) -> Result<()> {
    let due: Vec<_> = (songs.iter())
        .filter_map(|s| match cached(s) {
            Ok(file) if file.exists() => None,
            other => Some(other.map(|_| *s)),
        })
        .collect::<Result<_>>()?;
    for (i, song) in due.iter().enumerate() {
        say(format!(
            "encoding {} ({} of {})",
            song.title,
            i + 1,
            due.len()
        ));
        stream(song)?;
    }
    Ok(())
}

/// `song` as the game will play it, as a WAV file: its stream, decoded.
pub fn wav(song: &Song) -> Result<Vec<u8>> {
    let stream = stream(song)?;
    let rate = ounce_formats::bwav::header(&stream)?.rate;
    Ok(ounce_formats::bwav::wav(
        &ounce_formats::bwav::decode(&stream)?,
        rate,
    ))
}

/// `pcm` as a stream, looping from its loop start (or the start) when
/// `looping`, no longer than `limit` seconds, and levelled to `to`.
fn make(pcm: Pcm, looping: bool, limit: f32, to: Loudness) -> Result<Vec<u8>> {
    let at_rate = |n: u64| (n as f64 * f64::from(RATE) / f64::from(pcm.rate)).round() as usize;
    let [mut left, mut right] = pcm.channels.map(|c| resample(&c, pcm.rate));
    let len = left.len().min(right.len());
    let (start, end) = match (looping, pcm.looped) {
        (false, _) => (None, len),
        (true, None) => (Some(0), len),
        (true, Some(l)) => (Some(at_rate(l.start)), l.end.map_or(len, at_rate).min(len)),
    };
    let cut = end.min((limit * RATE as f32) as usize);
    // A loop that starts past the cut loops the whole song.
    let start = start.map(|s| if s < cut { s } else { 0 });
    left.truncate(cut);
    right.truncate(cut);
    let kept = [left, right];
    let lift = level::gain(level::measure(&kept), to);
    let fade = match cut < end {
        true => (FADE * RATE as f32) as usize,
        false => 0,
    };
    let channels: Vec<Vec<i16>> = kept
        .iter()
        .map(|c| {
            (c.iter().enumerate())
                .map(|(i, s)| {
                    let left = cut - i;
                    let gain = match left < fade {
                        true => left as f32 / fade as f32,
                        false => 1.0,
                    };
                    (s * lift * gain * 32767.0).clamp(-32768.0, 32767.0) as i16
                })
                .collect()
        })
        .collect();
    let start = start.map(u32::try_from).transpose()?;
    ounce_formats::bwav::encode(&channels, RATE, start)
}

#[cfg(test)]
mod tests {
    use super::super::decode::Loop;
    use super::*;

    /// A target that leaves the test tone as it is: its own loudness.
    const LOUD: Loudness = Loudness {
        rms: -9.03,
        peak: -6.02,
    };

    fn tone(rate: u32, secs: f32) -> [Vec<f32>; 2] {
        let n = (rate as f32 * secs) as usize;
        let one: Vec<f32> = (0..n).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        [one.clone(), one]
    }

    fn read(stream: &[u8]) -> ounce_formats::bwav::Header {
        ounce_formats::bwav::header(stream).unwrap()
    }

    #[test]
    fn a_tagged_loop_ends_its_stream_and_moves_to_48_khz() {
        let pcm = Pcm {
            channels: tone(24_000, 3.0),
            rate: 24_000,
            looped: Some(Loop {
                start: 12_000,
                end: Some(48_000),
            }),
        };
        let header = read(&make(pcm, true, 600.0, LOUD).unwrap());
        assert_eq!(header.rate, RATE);
        assert_eq!(header.samples, 96_000);
        assert_eq!(header.loop_start, Some(24_000));
    }

    #[test]
    fn a_one_shot_is_cut_and_fades_and_never_loops() {
        let pcm = Pcm {
            channels: tone(RATE, 4.0),
            rate: RATE,
            looped: Some(Loop {
                start: 0,
                end: None,
            }),
        };
        let stream = make(pcm, false, 2.5, LOUD).unwrap();
        let header = read(&stream);
        assert_eq!((header.samples, header.loop_start), (120_000, None));
        let decoded = ounce_formats::bwav::decode(&stream).unwrap();
        let tail = decoded[0][119_900..].iter().map(|s| s.unsigned_abs()).max();
        assert!(tail.unwrap() < 500, "{tail:?}");
    }

    #[test]
    fn a_loop_past_the_cut_loops_the_whole_song() {
        let pcm = Pcm {
            channels: tone(RATE, 3.0),
            rate: RATE,
            looped: Some(Loop {
                start: 120_000,
                end: None,
            }),
        };
        let header = read(&make(pcm, true, 2.0, LOUD).unwrap());
        assert_eq!((header.samples, header.loop_start), (96_000, Some(0)));
    }

    #[test]
    fn a_loud_song_is_brought_to_its_target() {
        let pcm = Pcm {
            channels: tone(RATE, 1.0),
            rate: RATE,
            looped: None,
        };
        let to = Loudness {
            rms: -30.0,
            peak: -10.0,
        };
        let decoded = ounce_formats::bwav::decode(&make(pcm, true, 600.0, to).unwrap()).unwrap();
        let channels: Vec<Vec<f32>> = (decoded.iter())
            .map(|c| c.iter().map(|&s| f32::from(s) / 32768.0).collect())
            .collect();
        let got = level::measure(&channels);
        assert!((got.rms - to.rms).abs() < 0.5, "{got:?}");
        assert!(got.peak <= to.peak + 0.1, "{got:?}");
    }
}
