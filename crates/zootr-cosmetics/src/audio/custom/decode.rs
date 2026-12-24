//! A song file decoded: WAV, Ogg Vorbis or FLAC, read by symphonia, and
//! where it loops. Two channels always: mono doubled, past two dropped.
//! A pack's audio may also be MP3, or Ogg Opus as kind `opus`.

use std::io::Cursor;
use std::ops::RangeInclusive;

use anyhow::{Context, Result, bail, ensure};
use opus_pure::{MAX_PACKET_SAMPLES, OggOpusReader, Trim};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, RawValue};

/// The file kinds a song folder reads, by extension.
pub const KINDS: [&str; 3] = ["wav", "ogg", "flac"];
/// The rate Opus decodes at.
const OPUS_RATE: u32 = 48_000;
/// The sample rates a song may have. Outside them, a file is a mistake or
/// made to choke the resampler (its filter widens with the rate).
const RATES: RangeInclusive<u32> = 8_000..=192_000;

/// A song's samples, at its own rate.
pub struct Pcm {
    /// Two channels of samples in -1..1.
    pub channels: [Vec<f32>; 2],
    pub rate: u32,
    /// Where it loops, if the file says.
    pub looped: Option<Loop>,
}

/// A loop, in samples at the file's rate: from `start` to `end`, or to
/// the song's end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub start: u64,
    pub end: Option<u64>,
}

impl Loop {
    /// The loop from `start` to `end`. None when nothing lies between them:
    /// some tools write a loop of zeros for a song that has none.
    pub fn of(start: u64, end: Option<u64>) -> Option<Self> {
        let holds = end.is_none_or(|end| end > start.saturating_add(1));
        holds.then_some(Self { start, end })
    }
}

/// What a song's header says, without decoding it.
pub struct Info {
    pub rate: u32,
    /// How many channels it holds, before [`decode`] makes them two.
    pub channels: usize,
    /// Its length in samples, when the header gives it.
    pub frames: Option<u64>,
    pub looped: Option<Loop>,
}

/// The header of `bytes`, a file of kind `ext`.
pub fn info(bytes: &[u8], ext: &str) -> Result<Info> {
    if ext == "opus" {
        let reader = OggOpusReader::new(Cursor::new(bytes))?;
        return Ok(Info {
            rate: OPUS_RATE,
            channels: usize::from(reader.head().channel_count),
            frames: None,
            looped: None,
        });
    }
    let mut format = open(bytes, ext)?;
    let track = format
        .default_track(TrackType::Audio)
        .context("no audio in it")?;
    let params = (track.codec_params.as_ref().and_then(|p| p.audio())).context("no audio in it")?;
    Ok(Info {
        rate: rate(params.sample_rate)?,
        channels: params.channels.as_ref().map_or(1, |c| c.count().max(1)),
        frames: track.num_frames,
        looped: looped(bytes, ext, &mut *format),
    })
}

/// `bytes`, a file of kind `ext`, decoded up to `secs` seconds: no more is
/// ever played, and a small file can hold hours.
pub fn decode(bytes: &[u8], ext: &str, secs: f32) -> Result<Pcm> {
    if ext == "opus" {
        return opus(bytes, secs);
    }
    let mut format = open(bytes, ext)?;
    let track = format
        .default_track(TrackType::Audio)
        .context("no audio in it")?;
    let id = track.id;
    let params = (track.codec_params.as_ref().and_then(|p| p.audio())).context("no audio in it")?;
    let rate = rate(params.sample_rate)?;
    let most = (secs * rate as f32).ceil() as usize;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())?;
    let looped = looped(bytes, ext, &mut *format);
    let (mut planes, mut scratch) = (Vec::<Vec<f32>>::new(), Vec::<Vec<f32>>::new());
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id != id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => decoded.copy_to_vecs_planar(&mut scratch),
            Err(Error::DecodeError(_) | Error::IoError(_)) => continue,
            Err(e) => return Err(e.into()),
        }
        planes.resize_with(scratch.len(), Vec::new);
        for (plane, more) in planes.iter_mut().zip(&scratch) {
            let room = most.saturating_sub(plane.len());
            plane.extend_from_slice(&more[..more.len().min(room)]);
        }
        if planes.first().is_some_and(|p| p.len() >= most) {
            break;
        }
    }
    Ok(Pcm {
        channels: two(planes)?,
        rate,
        looped,
    })
}

/// An Ogg Opus file decoded up to `secs` seconds, its encoder's delay and
/// padding trimmed off.
fn opus(bytes: &[u8], secs: f32) -> Result<Pcm> {
    let mut reader = OggOpusReader::new(Cursor::new(bytes))?;
    let count = usize::from(reader.head().channel_count);
    let mut decoder = reader.head().decoder(OPUS_RATE as i32)?;
    let mut trim = Trim::new(reader.head(), OPUS_RATE as i32, count)?;
    let most = (secs * OPUS_RATE as f32).ceil() as usize * count;
    let mut block = vec![0.0; MAX_PACKET_SAMPLES * count];
    let mut pcm = Vec::new();
    for packet in reader.packets() {
        let packet = packet?;
        let n = decoder.decode(&packet.data, MAX_PACKET_SAMPLES, &mut block)?;
        pcm.extend_from_slice(trim.keep(&packet, &block[..n * count]));
        if pcm.len() >= most {
            pcm.truncate(most);
            break;
        }
    }
    let planes = (0..count)
        .map(|c| pcm.iter().skip(c).step_by(count).copied().collect())
        .collect();
    Ok(Pcm {
        channels: two(planes)?,
        rate: OPUS_RATE,
        looped: None,
    })
}

/// `planes` as two channels: one doubled, past two dropped.
fn two(mut planes: Vec<Vec<f32>>) -> Result<[Vec<f32>; 2]> {
    Ok(match planes.len() {
        0 => bail!("no samples in it"),
        1 => [planes[0].clone(), planes.swap_remove(0)],
        _ => {
            planes.truncate(2);
            let right = planes.pop().context("two channels")?;
            [planes.pop().context("two channels")?, right]
        }
    })
}

/// A header's sample rate, when it's one a song may have.
pub(super) fn rate(rate: Option<u32>) -> Result<u32> {
    let rate = rate.context("no sample rate")?;
    ensure!(
        RATES.contains(&rate),
        "a sample rate of {rate} Hz, outside {RATES:?}"
    );
    Ok(rate)
}

fn open<'a>(bytes: &'a [u8], ext: &str) -> Result<Box<dyn FormatReader + 'a>> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(ext);
    Ok(symphonia::default::get_probe().probe(
        &hint,
        source,
        FormatOptions::default(),
        MetadataOptions::default(),
    )?)
}

/// The loop a file names: `LOOPSTART` with `LOOPLENGTH` or `LOOPEND` in
/// its tags, or a WAV's `smpl` chunk's first loop.
fn looped(bytes: &[u8], ext: &str, format: &mut dyn FormatReader) -> Option<Loop> {
    if ext.eq_ignore_ascii_case("wav") {
        return smpl(bytes);
    }
    let mut metadata = format.metadata();
    let revision = metadata.skip_to_latest()?;
    let tags = (revision.media.tags.iter())
        .chain(revision.per_track.iter().flat_map(|t| &t.metadata.tags));
    let (mut start, mut length, mut end) = (None, None, None);
    for tag in tags {
        let value = match &tag.raw.value {
            RawValue::String(s) => s.trim().parse::<u64>().ok(),
            RawValue::UnsignedInt(n) => Some(*n),
            _ => None,
        };
        match tag.raw.key.to_ascii_uppercase().as_str() {
            "LOOPSTART" => start = value,
            "LOOPLENGTH" => length = value,
            "LOOPEND" => end = value,
            _ => {}
        }
    }
    let start = start?;
    Loop::of(start, end.or(length.map(|l| start.saturating_add(l))))
}

/// A WAV's first `smpl` loop: its start, and its end, which the chunk
/// gives as the loop's last sample.
fn smpl(bytes: &[u8]) -> Option<Loop> {
    let u32_at = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32_at(at + 4)? as usize;
        if &bytes[at..at + 4] == b"smpl" {
            let data = at + 8;
            if u32_at(data + 28)? == 0 {
                return None;
            }
            let first = data + 36;
            let last = u64::from(u32_at(first + 12)?);
            return Loop::of(u32_at(first + 8)?.into(), Some(last + 1));
        }
        at += 8 + size + (size & 1);
    }
    None
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::audio::custom::LONGEST_LOOP;

    /// A 16-bit WAV of `channels`, with a `smpl` loop when given one.
    pub(crate) fn wav(channels: &[Vec<i16>], rate: u32, looped: Option<(u32, u32)>) -> Vec<u8> {
        let n = channels[0].len();
        let mut data = Vec::new();
        for i in 0..n {
            for c in channels {
                data.extend_from_slice(&c[i].to_le_bytes());
            }
        }
        let count = channels.len() as u16;
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&count.to_le_bytes());
        fmt.extend_from_slice(&rate.to_le_bytes());
        fmt.extend_from_slice(&(rate * 2 * u32::from(count)).to_le_bytes());
        fmt.extend_from_slice(&(2 * count).to_le_bytes());
        fmt.extend_from_slice(&16u16.to_le_bytes());
        let mut chunks = vec![(*b"fmt ", fmt), (*b"data", data)];
        if let Some((start, last)) = looped {
            let mut smpl = vec![0; 28];
            smpl.extend_from_slice(&1u32.to_le_bytes());
            smpl.extend_from_slice(&[0; 4]);
            for word in [0, 0, start, last, 0, 0] {
                smpl.extend_from_slice(&u32::to_le_bytes(word));
            }
            chunks.push((*b"smpl", smpl));
        }
        let mut body = b"WAVE".to_vec();
        for (id, chunk) in chunks {
            body.extend_from_slice(&id);
            body.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            body.extend_from_slice(&chunk);
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }

    #[test]
    fn a_mono_wav_doubles_and_keeps_its_loop() {
        let tone: Vec<i16> = (0..4800)
            .map(|i| ((i % 100) * 300 - 15000) as i16)
            .collect();
        let file = wav(std::slice::from_ref(&tone), 44_100, Some((1000, 3999)));
        let pcm = decode(&file, "wav", LONGEST_LOOP).unwrap();
        assert_eq!(pcm.rate, 44_100);
        assert_eq!(pcm.channels[0], pcm.channels[1]);
        assert_eq!(pcm.channels[0].len(), tone.len());
        assert!((pcm.channels[0][1] - f32::from(tone[1]) / 32768.0).abs() < 1e-4);
        let looped = Some(Loop {
            start: 1000,
            end: Some(4000),
        });
        assert_eq!(pcm.looped, looped);
        let info = info(&file, "wav").unwrap();
        assert_eq!(
            (info.rate, info.frames, info.looped),
            (44_100, Some(4800), looped)
        );
    }

    /// A `smpl` loop of zeros, or one that ends before it starts, is no
    /// loop: the song plays whole.
    #[test]
    fn a_loop_holding_nothing_is_none() {
        let tone = vec![100; 4800];
        for (start, last) in [(0, 0), (3000, 1000), (3000, 3000)] {
            let file = wav(std::slice::from_ref(&tone), 48_000, Some((start, last)));
            assert_eq!(
                info(&file, "wav").unwrap().looped,
                None,
                "{start} to {last}"
            );
        }
        assert_eq!(Loop::of(5, Some(5)), None);
        let whole = Loop {
            start: u64::MAX,
            end: None,
        };
        assert_eq!(Loop::of(u64::MAX, None), Some(whole));
    }

    #[test]
    fn a_stereo_wav_without_a_loop_has_none() {
        let left: Vec<i16> = (0..960).map(|i| i as i16).collect();
        let right: Vec<i16> = left.iter().map(|s| -s).collect();
        let pcm = decode(&wav(&[left, right], 48_000, None), "wav", LONGEST_LOOP).unwrap();
        assert_eq!(pcm.looped, None);
        assert!(pcm.channels[1][5] < 0.0 && pcm.channels[0][5] > 0.0);
    }

    /// A file decodes no further than it's asked to, and a rate outside
    /// [`RATES`] is refused before anything is decoded.
    #[test]
    fn decoding_stops_at_its_length_and_odd_rates_are_refused() {
        let long = wav(&[vec![100; 48_000 * 3]], 48_000, None);
        assert_eq!(decode(&long, "wav", 1.0).unwrap().channels[0].len(), 48_000);
        for rate in [4_000, 384_000] {
            let odd = wav(&[vec![100; 4000]], rate, None);
            assert!(info(&odd, "wav").is_err(), "{rate}");
            assert!(decode(&odd, "wav", 1.0).is_err(), "{rate}");
        }
    }
}
