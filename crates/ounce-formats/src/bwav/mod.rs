//! BWAV streams: the header (channels, rate, length, loop) and the
//! DSP-ADPCM samples ([`dsp`]). The file header holds a crc32 of every
//! channel's data at 0x08 and a prefetch flag at 0x0C. Each channel has a
//! 0x4C-byte info block from 0x10: codec, pan, rate, sample count, the
//! samples this file holds at +0x0C, 16 coefficients at +0x10, its data's
//! offset in the whole stream at +0x30 and in this file at +0x34, the
//! loop's end and start at +0x3C and +0x40 (end -1 for no loop), and the
//! decoder's state at the loop start from +0x44 (frame header, then the
//! two samples before it).
//!
//! A sound bank keeps a head of each stream ([`head`]): its header alone,
//! or for a one-shot also each channel's first 0x2000 bytes, so it starts
//! at once. Read from the music bank: 333 of its 347 heads are the header
//! alone, and the 13 with data are the fanfares and two more.

pub mod dsp;

use anyhow::{Result, ensure};

use crate::crc32::crc32;
use crate::reader::Reader;

const MAGIC: &[u8; 4] = b"BWAV";
const INFO: usize = 0x10;
const INFO_SIZE: usize = 0x4C;
const DSP_ADPCM: u16 = 1;
/// Where a stream's and a head's data start: past the header, on a 0x40 line.
const ALIGN: usize = 0x40;
/// Each channel's data a head with a prefetch holds.
const PREFETCH: usize = 0x2000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header {
    pub channels: u16,
    pub rate: u32,
    pub samples: u32,
    /// Where a looping stream goes back to, in samples. None for a one-shot.
    pub loop_start: Option<u32>,
}

impl Header {
    pub fn seconds(&self) -> f32 {
        self.samples as f32 / self.rate as f32
    }
}

/// The header, from the stream's first `0x10 + 0x4C` bytes at least.
pub fn header(b: &[u8]) -> Result<Header> {
    ensure!(
        b.len() >= INFO + INFO_SIZE && &b[..4] == MAGIC,
        "not a BWAV"
    );
    let r = Reader(b);
    let channels = r.u16(0x0E)?;
    ensure!(channels > 0, "a BWAV with no channels");
    let loop_end = r.i32(INFO + 0x3C)?;
    let looped = r.u32(INFO + 0x40)?;
    Ok(Header {
        channels,
        rate: r.u32(INFO + 4)?,
        samples: r.u32(INFO + 8)?,
        loop_start: (loop_end != -1).then_some(looped),
    })
}

/// Every channel's samples, decoded.
pub fn decode(b: &[u8]) -> Result<Vec<Vec<i16>>> {
    let head = header(b)?;
    ensure!(
        b.len() >= INFO + INFO_SIZE * head.channels as usize,
        "BWAV cut short"
    );
    let r = Reader(b);
    (0..head.channels as usize)
        .map(|c| {
            let info = INFO + c * INFO_SIZE;
            ensure!(r.u16(info)? == DSP_ADPCM, "channel {c} isn't DSP-ADPCM");
            let mut coefs = [0i16; 16];
            for (i, c) in coefs.iter_mut().enumerate() {
                *c = r.u16(info + 0x10 + 2 * i)? as i16;
            }
            let data = r.offset(info + 0x34)?;
            ensure!(data <= b.len(), "channel {c}'s data is past the end");
            dsp::decode(&b[data..], r.offset(info + 8)?, &coefs)
        })
        .collect()
}

/// A stream of `channels` (each the same length) at `rate`. With
/// `loop_start`, it plays to its end and goes back there, as every looping
/// track of the game does. A stereo stream's channels pan left and right,
/// a mono one's to the middle.
pub fn encode(channels: &[Vec<i16>], rate: u32, loop_start: Option<u32>) -> Result<Vec<u8>> {
    ensure!(!channels.is_empty(), "a stream with no channels");
    let n = channels[0].len();
    ensure!(
        channels.iter().all(|c| c.len() == n),
        "channels of different lengths"
    );
    ensure!(u32::try_from(n).is_ok(), "a stream too long for a BWAV");
    ensure!(
        loop_start.is_none_or(|s| (s as usize) < n),
        "a loop that starts past the end"
    );
    let encoded: Vec<dsp::Encoded> = channels.iter().map(|c| dsp::encode(c)).collect();
    let head = INFO + INFO_SIZE * channels.len();
    let mut out = vec![0u8; head.next_multiple_of(ALIGN)];
    out[..4].copy_from_slice(MAGIC);
    out[4..8].copy_from_slice(&[0xFF, 0xFE, 0x01, 0x00]);
    out[0x0E..0x10].copy_from_slice(&(channels.len() as u16).to_le_bytes());
    let mut all = Vec::new();
    for (c, e) in encoded.iter().enumerate() {
        if c > 0 {
            out.resize(out.len().next_multiple_of(ALIGN), 0);
        }
        let data = out.len() as u32;
        out.extend_from_slice(&e.data);
        all.extend_from_slice(&e.data);
        let pan: u16 = match channels.len() {
            1 => 2,
            _ => c as u16,
        };
        let mut info = [0u8; INFO_SIZE];
        let mut put = |at: usize, bytes: &[u8]| info[at..at + bytes.len()].copy_from_slice(bytes);
        put(0x00, &DSP_ADPCM.to_le_bytes());
        put(0x02, &pan.to_le_bytes());
        put(0x04, &rate.to_le_bytes());
        put(0x08, &(n as u32).to_le_bytes());
        put(0x0C, &(n as u32).to_le_bytes());
        for (i, v) in dsp::flat(&e.coefs).iter().enumerate() {
            put(0x10 + 2 * i, &v.to_le_bytes());
        }
        put(0x30, &data.to_le_bytes());
        put(0x34, &data.to_le_bytes());
        put(0x38, &1u32.to_le_bytes());
        match loop_start {
            None => put(0x3C, &u32::MAX.to_le_bytes()),
            Some(start) => {
                put(0x3C, &(n as u32).to_le_bytes());
                put(0x40, &start.to_le_bytes());
                let s = start as usize;
                let frame = e.data[s / dsp::FRAME_SAMPLES * dsp::FRAME_BYTES];
                let decoded = dsp::decode(&e.data, s, &dsp::flat(&e.coefs))?;
                let before = |k: usize| s.checked_sub(k).map_or(0, |i| decoded[i]);
                put(0x44, &(frame as u16).to_le_bytes());
                put(0x46, &before(1).to_le_bytes());
                put(0x48, &before(2).to_le_bytes());
            }
        }
        let at = INFO + c * INFO_SIZE;
        out[at..at + INFO_SIZE].copy_from_slice(&info);
    }
    out[8..12].copy_from_slice(&crc32(&all).to_le_bytes());
    Ok(out)
}

/// What a sound bank keeps of `stream`: its header, each channel's
/// file-own count and offset pointing into the head. With `prefetch`, also
/// each channel's first 0x2000 bytes (flag 1 at 0x0C), so it starts at once.
pub fn head(stream: &[u8], prefetch: bool) -> Result<Vec<u8>> {
    let channels = header(stream)?.channels as usize;
    let size = INFO + INFO_SIZE * channels;
    ensure!(stream.len() >= size, "BWAV cut short");
    let top = size.next_multiple_of(ALIGN);
    let mut out = stream[..size].to_vec();
    out.resize(top, 0);
    out[0x0C..0x0E].copy_from_slice(&u16::from(prefetch).to_le_bytes());
    for c in 0..channels {
        let info = INFO + c * INFO_SIZE;
        let (held, at) = match prefetch {
            false => (0, top),
            true => {
                let samples = Reader(stream).offset(info + 8)?;
                let held = samples.min(PREFETCH / dsp::FRAME_BYTES * dsp::FRAME_SAMPLES);
                (held, top + c * PREFETCH)
            }
        };
        out[info + 0x0C..info + 0x10].copy_from_slice(&(held as u32).to_le_bytes());
        out[info + 0x34..info + 0x38].copy_from_slice(&(at as u32).to_le_bytes());
    }
    if prefetch {
        for c in 0..channels {
            let from = Reader(stream).offset(INFO + c * INFO_SIZE + 0x30)?;
            let end = (from + PREFETCH).min(stream.len());
            ensure!(from <= end, "channel {c}'s data is past the end");
            out.extend_from_slice(&stream[from..end]);
            out.resize(top + (c + 1) * PREFETCH, 0);
        }
    }
    Ok(out)
}

/// `channels` as a 16-bit stereo WAV: even channels mixed to the left,
/// odd to the right, a mono stream on both.
pub fn wav(channels: &[Vec<i16>], rate: u32) -> Vec<u8> {
    let n = channels.iter().map(Vec::len).min().unwrap_or(0);
    let side = |odd: usize| -> Vec<&Vec<i16>> {
        let picked: Vec<_> = channels.iter().skip(odd).step_by(2).collect();
        if picked.is_empty() {
            channels.iter().collect()
        } else {
            picked
        }
    };
    let (left, right) = (side(0), side(1));
    let mix = |side: &[&Vec<i16>], i: usize| {
        let sum: i32 = side.iter().map(|c| c[i] as i32).sum();
        (sum / side.len().max(1) as i32) as i16
    };
    let data = (n * 4) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    // A 16-byte PCM format chunk: format 1, two channels, the rate, bytes a
    // second, bytes a frame, bits a sample.
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for i in 0..n {
        out.extend_from_slice(&mix(&left, i).to_le_bytes());
        out.extend_from_slice(&mix(&right, i).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], at: usize) -> u16 {
        Reader(b).u16(at).unwrap()
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        Reader(b).u32(at).unwrap()
    }

    /// A one-channel stream of `frames`, its coefficients `coefs`.
    fn stream(coefs: [i16; 16], samples: u32, loop_end: i32, frames: &[[u8; 8]]) -> Vec<u8> {
        let data = INFO + INFO_SIZE;
        let mut b = vec![0u8; data];
        b[..4].copy_from_slice(MAGIC);
        b[0x0E..0x10].copy_from_slice(&1u16.to_le_bytes());
        b[INFO..INFO + 2].copy_from_slice(&DSP_ADPCM.to_le_bytes());
        b[INFO + 4..INFO + 8].copy_from_slice(&48000u32.to_le_bytes());
        b[INFO + 8..INFO + 12].copy_from_slice(&samples.to_le_bytes());
        for (i, c) in coefs.iter().enumerate() {
            let at = INFO + 0x10 + 2 * i;
            b[at..at + 2].copy_from_slice(&c.to_le_bytes());
        }
        for offset in [INFO + 0x30, INFO + 0x34] {
            b[offset..offset + 4].copy_from_slice(&(data as u32).to_le_bytes());
        }
        b[INFO + 0x3C..INFO + 0x40].copy_from_slice(&loop_end.to_le_bytes());
        b[INFO + 0x40..INFO + 0x44].copy_from_slice(&7u32.to_le_bytes());
        frames.iter().for_each(|f| b.extend_from_slice(f));
        b
    }

    #[test]
    fn the_header_reads_length_and_loop() {
        let one_shot = header(&stream([0; 16], 96000, -1, &[])).unwrap();
        assert_eq!(one_shot.seconds(), 2.0);
        assert_eq!(one_shot.loop_start, None);
        let looping = header(&stream([0; 16], 48000, 40000, &[])).unwrap();
        assert_eq!(looping.loop_start, Some(7));
        assert!(header(b"RIFF").is_err());
    }

    #[test]
    fn a_heads_samples_are_read_where_the_head_has_them() {
        let mut head = stream([0; 16], 4, -1, &[[0x00, 0x17, 0xF8, 0, 0, 0, 0, 0]]);
        let whole = decode(&head).unwrap();
        // In the whole stream they're further in.
        head[INFO + 0x30..INFO + 0x34].copy_from_slice(&0x4000u32.to_le_bytes());
        assert_eq!(decode(&head).unwrap(), whole);
    }

    #[test]
    fn adpcm_scales_nibbles_and_follows_its_history() {
        // Scale 2^0, no prediction: each nibble is its sample, sign-extended.
        let plain = stream([0; 16], 4, -1, &[[0x00, 0x17, 0xF8, 0, 0, 0, 0, 0]]);
        assert_eq!(decode(&plain).unwrap(), [vec![1, 7, -1, -8]]);
        // Coefficient 1.0 (2048) on the last sample: each nibble adds on.
        let mut coefs = [0; 16];
        coefs[0] = 2048;
        let ramp = stream(coefs, 3, -1, &[[0x00, 0x11, 0x10, 0, 0, 0, 0, 0]]);
        assert_eq!(decode(&ramp).unwrap(), [vec![1, 2, 3]]);
    }

    fn tone(n: usize, hz: f64) -> Vec<i16> {
        (0..n)
            .map(|i| (8000.0 * (i as f64 * hz * std::f64::consts::TAU / 48000.0).sin()) as i16)
            .collect()
    }

    #[test]
    fn an_encoded_stream_reads_back() {
        let (l, r) = (tone(30000, 440.0), tone(30000, 660.0));
        let b = encode(&[l.clone(), r.clone()], 48000, Some(1000)).unwrap();
        let head = header(&b).unwrap();
        assert_eq!((head.channels, head.rate, head.samples), (2, 48000, 30000));
        assert_eq!(head.loop_start, Some(1000));
        let back = decode(&b).unwrap();
        assert_eq!(back.len(), 2);
        let close = |a: &[i16], b: &[i16]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 200);
        assert!(close(&back[0], &l) && close(&back[1], &r));
        // The second channel starts on a 0x40 line, and the crc covers both.
        let second = u32_at(&b, INFO + INFO_SIZE + 0x30) as usize;
        assert_eq!(second % ALIGN, 0);
        let first = u32_at(&b, INFO + 0x30) as usize;
        let n = dsp::bytes_for(30000);
        let data = [&b[first..first + n], &b[second..second + n]].concat();
        assert_eq!(u32_at(&b, 8), crc32(&data));
        assert_eq!(b.len(), second + n, "the last channel ends the file");
        let once = encode(&[l], 48000, None).unwrap();
        assert_eq!(header(&once).unwrap().loop_start, None);
        assert_eq!(u16_at(&once, INFO + 2), 2, "mono pans to the middle");
    }

    #[test]
    fn a_head_points_into_itself() {
        let b = encode(&[tone(20000, 440.0), tone(20000, 550.0)], 48000, None).unwrap();
        let bare = head(&b, false).unwrap();
        assert_eq!(bare.len(), 0xC0);
        assert_eq!(u16_at(&bare, 0x0C), 0);
        for c in 0..2 {
            let info = INFO + c * INFO_SIZE;
            assert_eq!(u32_at(&bare, info + 0x0C), 0);
            assert_eq!(u32_at(&bare, info + 0x34), 0xC0);
            assert_eq!(u32_at(&bare, info + 0x30), u32_at(&b, info + 0x30));
        }
        let fetched = head(&b, true).unwrap();
        assert_eq!(fetched.len(), 0xC0 + 2 * PREFETCH);
        assert_eq!(u16_at(&fetched, 0x0C), 1);
        let second = INFO + INFO_SIZE;
        assert_eq!(u32_at(&fetched, second + 0x0C), 14336);
        assert_eq!(u32_at(&fetched, second + 0x34), 0xC0 + 0x2000);
        let from = u32_at(&b, second + 0x30) as usize;
        assert_eq!(fetched[0xC0 + 0x2000..][..0x100], b[from..from + 0x100]);
    }

    #[test]
    fn a_wav_is_stereo_whatever_the_stream_has() {
        let sample = |b: &[u8], frame: usize, side: usize| {
            let at = 44 + frame * 4 + side * 2;
            i16::from_le_bytes([b[at], b[at + 1]])
        };
        let mono = wav(&[vec![100, -100]], 48000);
        assert_eq!(&mono[..4], b"RIFF");
        assert_eq!(mono.len(), 44 + 2 * 4);
        assert_eq!((sample(&mono, 1, 0), sample(&mono, 1, 1)), (-100, -100));
        // Four channels: 0 and 2 to the left, 1 and 3 to the right.
        let four = wav(&[vec![10], vec![20], vec![30], vec![40]], 48000);
        assert_eq!((sample(&four, 0, 0), sample(&four, 0, 1)), (20, 30));
    }
}
