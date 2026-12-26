//! One curve of an animation in a BFRES: a value over its frames, as bone
//! and material animations both keep it.

use std::collections::HashSet;

use anyhow::{Context, Result, bail, ensure};

use crate::bfres::put_floats;
use crate::reader::{Reader, put};

/// A curve's size and fields: its frames, its keys, its formats, how many
/// keys, what it animates, then how its frames and values scale.
pub const SIZE: usize = 0x30;
pub const FRAMES: usize = 0x00;
pub const KEYS: usize = 0x08;
pub const FLAGS: usize = 0x10;
pub(crate) const KEY_COUNT: usize = 0x12;
pub const TARGET: usize = 0x14;
const START: usize = 0x18;
pub(crate) const END: usize = 0x1c;
/// What a stored frame of a curve with [`SCALED`] is worth in frames: the
/// item spin's archive stores its 360 frames as 0 and 180, at 2.
pub(crate) const FRAME_SCALE: usize = 0x20;
/// A value's scale and offset over its quantized step.
pub const SCALE: usize = 0x24;
const OFFSET: usize = 0x28;
/// The flag of a curve whose frames are steps of its [`FRAME_SCALE`] from
/// its [`START`]. Without it they're frames as they stand.
const SCALED: usize = 1 << 10;
/// A rotation curve whose keys are whole quaternions, four floats each,
/// on the bosses' rigs and a few of Link's bones. Not read.
pub(crate) const QUATERNION: usize = 1 << 7;
/// The two floats a [`Kind::Hermite`] curve's key block opens with, unless
/// its keys are floats too ([`float_keys`]).
const KEYS_HEAD: usize = 8;
/// What a frame kept in two bytes and not [`SCALED`] is multiplied by: it's
/// fixed point, with five fraction bits.
const FIXED: f32 = 32.0;
/// Points sampled inside each stretch between two keys.
const SAMPLES: usize = 8;

/// One curve, decoded: what it animates, and each key's frame, value and
/// slope per frame.
///
/// This game's curves aren't the documented layout. Measured against
/// 369,177 segments of two archives (2026-11-27): the value scale and
/// offset sit at 0x24 and 0x28, 0x20 scales the frames, and the key block
/// opens with two floats, `a` and `b`, then holds each key as an unsigned
/// value step and slope step, side by side. A value is `offset + scale *
/// q`, a slope `a * q + b` per frame, and each stretch is a Hermite curve.
/// Decoded so, the item spin is exactly 0 to 2π at 2π over its length.
///
/// Keys stored as floats have none of that: each is its value and its slope
/// per frame. All 10,299 such curves in the game have a scale and offset of
/// 0, and none leaves room for `a` and `b` before the next block where the
/// two are packed (measured 2026-12-23).
///
/// A straight or stepped curve, which only materials have, keeps a value a
/// key and no slope, so nothing opens its key block. The frames of all 4.6
/// million curves in the game's models, read as here, begin and end where
/// the curve says it does (measured 2026-12-23).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Curve {
    /// What it animates, as an offset into its bone's or parameter's values.
    pub(crate) target: u32,
    kind: Kind,
    keys: Vec<Key>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Key {
    frame: f32,
    value: f32,
    slope: f32,
}

/// How a curve runs from one key to the next. Bones have only Hermite ones,
/// materials all three.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Eased by a slope each key keeps beside its value.
    Hermite,
    /// Straight.
    Linear,
    /// The first key's value until the next.
    Step,
}

impl Kind {
    /// The floats or steps each key takes.
    fn width(self) -> usize {
        if self == Self::Hermite { 2 } else { 1 }
    }
}

/// The formats and the kind of the curve at `at`, if it's one
/// [`Curve::read`] reads.
fn formats(r: &Reader, at: usize) -> Result<(usize, Kind)> {
    let flags = r.u16(at + FLAGS)? as usize;
    ensure!(flags & QUATERNION == 0, "a quaternion curve");
    let kind = match flags >> 4 & 7 {
        0 => Kind::Hermite,
        1 => Kind::Linear,
        3 => Kind::Step,
        kind => bail!("a curve of kind {kind}"),
    };
    Ok((flags, kind))
}

/// The bytes a curve's key block opens with, before its keys.
fn head(flags: usize, kind: Kind) -> usize {
    if kind == Kind::Hermite && !keyed_in_floats(flags) {
        KEYS_HEAD
    } else {
        0
    }
}

/// Where the frames and the keys of the curve at `at` are, each with how
/// many bytes it takes.
pub fn spans(data: &[u8], at: usize) -> Result<[(usize, usize); 2]> {
    let r = Reader(data);
    let (flags, kind) = formats(&r, at)?;
    let n = r.u16(at + KEY_COUNT)? as usize;
    Ok([
        (r.ptr(at + FRAMES)?, n * number_size(flags)?),
        (
            r.ptr(at + KEYS)?,
            head(flags, kind) + kind.width() * n * number_size(flags >> 2)?,
        ),
    ])
}

/// The bytes a number takes of the kind `flags`' lowest two bits say.
fn number_size(flags: usize) -> Result<usize> {
    match flags & 3 {
        0 => Ok(4),
        1 => Ok(2),
        2 => Ok(1),
        kind => bail!("a curve of number kind {kind}"),
    }
}

/// Whether a curve with these formats keeps its keys as floats: each value
/// (and slope) as it is, so its scale and offset are 0 and mean nothing.
fn keyed_in_floats(flags: usize) -> bool {
    flags >> 2 & 3 == 0
}

/// Where the keys of the curve at `at` are and how many floats they take,
/// if they're floats. To scale such a curve, scale each of them.
pub fn float_keys(data: &[u8], at: usize) -> Result<Option<(usize, usize)>> {
    let [_, (keys, len)] = spans(data, at)?;
    let flags = Reader(data).u16(at + FLAGS)? as usize;
    Ok(keyed_in_floats(flags).then_some((keys, len / 4)))
}

/// Makes the curve at `at` ease through `values`, evenly apart from frame 0
/// to `end`. It has to be one whose keys are floats and whose frames are
/// fixed point, with as many keys at least: nothing moves to make room.
pub(crate) fn set_keys(data: &mut [u8], at: usize, end: u32, values: &[f32]) -> Result<()> {
    let r = Reader(data);
    let (flags, kind) = formats(&r, at)?;
    ensure!(
        kind == Kind::Hermite && keyed_in_floats(flags) && flags & (SCALED | 3) == 1,
        "a curve of formats {flags:#x} isn't one to write"
    );
    let room = r.u16(at + KEY_COUNT)?;
    let n = u16::try_from(values.len())?;
    ensure!(
        (2..=room).contains(&n),
        "{n} values for a curve of {room} keys"
    );
    let [(frames, _), (keys, _)] = spans(data, at)?;
    for (i, value) in values.iter().enumerate() {
        let frame = i16::try_from(end as usize * 32 * i / (values.len() - 1))?;
        data[frames + 2 * i..][..2].copy_from_slice(&frame.to_le_bytes());
        data[keys + 8 * i..][..4].copy_from_slice(&value.to_le_bytes());
        data[keys + 8 * i + 4..][..4].fill(0);
    }
    data[at + KEY_COUNT..][..2].copy_from_slice(&n.to_le_bytes());
    data[at + END..][..4].copy_from_slice(&(end as f32).to_le_bytes());
    Ok(())
}

/// Runs the curves at `curves`, a whole clip's of `end` frames, backwards.
pub(crate) fn reverse(data: &mut [u8], curves: &[usize], end: f32) -> Result<()> {
    // Curves share their frames, and some their keys.
    let mut done = HashSet::new();
    for &at in curves {
        let r = Reader(data);
        let flags = r.u16(at + FLAGS)? as usize;
        let whole = flags & QUATERNION != 0;
        ensure!(
            whole || formats(&r, at)?.1 == Kind::Hermite,
            "a curve that isn't eased"
        );
        let n = r.u16(at + KEY_COUNT)? as usize;
        let (frames, keys) = (r.ptr(at + FRAMES)?, r.ptr(at + KEYS)?);
        let (from, to) = (r.f32(at + START)?, r.f32(at + END)?);
        put_floats(data, at + START, &[end - to, end - from]);
        if done.insert(frames) {
            reverse_frames(data, frames, n, flags, end)?;
        }
        if !done.insert(keys) {
            continue;
        }
        let (head, numbers) = if whole {
            (0, 4)
        } else {
            (head(flags, Kind::Hermite), Kind::Hermite.width())
        };
        let size = numbers * number_size(flags >> 2)?;
        let stored = Reader(data).bytes(keys + head, n * size)?;
        let backwards: Vec<u8> = stored.chunks(size).rev().flatten().copied().collect();
        put(data, keys + head, &backwards);
        if !whole {
            scale_slopes(data, keys, n, flags, -1.0)?;
        }
    }
    Ok(())
}

/// The `n` frames at `at`, of a curve with these formats in a clip of `end`
/// frames, counted from the clip's end.
fn reverse_frames(data: &mut [u8], at: usize, n: usize, flags: usize, end: f32) -> Result<()> {
    let size = number_size(flags)?;
    let scaled = flags & SCALED != 0;
    let r = Reader(data);
    let stored = (0..n)
        .map(|i| {
            Ok(match size {
                4 => r.f32(at + 4 * i)?,
                2 if scaled => f32::from(r.u16(at + 2 * i)?),
                2 => f32::from(r.u16(at + 2 * i)? as i16),
                _ => f32::from(r.u8(at + i)?),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let last = match size {
        _ if scaled => *stored.last().context("a curve with no keys")?,
        2 => end * FIXED,
        _ => end,
    };
    for (i, frame) in stored.iter().rev().map(|frame| last - frame).enumerate() {
        match size {
            4 => put(data, at + 4 * i, &frame.to_le_bytes()),
            2 if scaled => put(data, at + 2 * i, &(frame as u16).to_le_bytes()),
            2 => put(data, at + 2 * i, &(frame as i16).to_le_bytes()),
            _ => put(data, at + i, &[frame as u8]),
        }
    }
    Ok(())
}

/// Makes the eased curve at `at` stray `by` times as far from `rest`.
pub(crate) fn scale_from(data: &mut [u8], at: usize, rest: f32, by: f32) -> Result<()> {
    let r = Reader(data);
    let (flags, kind) = formats(&r, at)?;
    ensure!(kind == Kind::Hermite, "a curve that isn't eased");
    let (n, keys) = (r.u16(at + KEY_COUNT)? as usize, r.ptr(at + KEYS)?);
    let values = if keyed_in_floats(flags) {
        (0..n).map(|i| keys + 8 * i).collect()
    } else {
        scale_floats(data, &[at + SCALE], by)?;
        vec![at + OFFSET]
    };
    for value in values {
        let v = Reader(data).f32(value)?;
        put_floats(data, value, &[rest + by * (v - rest)]);
    }
    scale_slopes(data, keys, n, flags, by)
}

/// Makes each slope of the `n` eased keys at `keys` `by` times as steep.
fn scale_slopes(data: &mut [u8], keys: usize, n: usize, flags: usize, by: f32) -> Result<()> {
    if keyed_in_floats(flags) {
        let slopes: Vec<_> = (0..n).map(|i| keys + 8 * i + 4).collect();
        scale_floats(data, &slopes, by)
    } else {
        // What a slope's step is worth, and where slopes count from.
        scale_floats(data, &[keys, keys + 4], by)
    }
}

/// Multiplies the float at each of `at` `by`.
fn scale_floats(data: &mut [u8], at: &[usize], by: f32) -> Result<()> {
    for &at in at {
        let v = Reader(data).f32(at)?;
        put_floats(data, at, &[by * v]);
    }
    Ok(())
}

impl Curve {
    /// The curve at `at`.
    pub(crate) fn read(r: &Reader, at: usize) -> Result<Self> {
        let (flags, kind) = formats(r, at)?;
        let n = r.u16(at + KEY_COUNT)? as usize;
        ensure!(n > 0, "a curve with no keys");
        let scaled = flags & SCALED != 0;
        let (start, step) = (r.f32(at + START)?, r.f32(at + FRAME_SCALE)?);
        let frames_at = r.ptr(at + FRAMES)?;
        let frame = |i: usize| -> Result<f32> {
            let stored = match flags & 3 {
                0 => r.f32(frames_at + i * 4)?,
                1 if scaled => f32::from(r.u16(frames_at + i * 2)?),
                1 => f32::from(r.u16(frames_at + i * 2)? as i16) / FIXED,
                2 => f32::from(r.u8(frames_at + i)?),
                kind => bail!("a curve of frame kind {kind}"),
            };
            Ok(if scaled {
                start + step * stored
            } else {
                stored
            })
        };
        let keys_at = r.ptr(at + KEYS)?;
        let steps = keys_at + head(flags, kind);
        let (scale, offset) = if keyed_in_floats(flags) {
            (1.0, 0.0)
        } else {
            (r.f32(at + SCALE)?, r.f32(at + OFFSET)?)
        };
        // What a slope's step is worth, and where slopes count from.
        let (a, b) = if steps == keys_at {
            (1.0, 0.0)
        } else {
            (r.f32(keys_at)?, r.f32(keys_at + 4)?)
        };
        let q = |i: usize| -> Result<f32> {
            Ok(match flags >> 2 & 3 {
                1 => r.u16(steps + i * 2)? as f32,
                2 => r.u8(steps + i)? as f32,
                0 => r.f32(steps + i * 4)?,
                kind => bail!("a curve of key kind {kind}"),
            })
        };
        let keys = (0..n)
            .map(|k| {
                let i = kind.width() * k;
                Ok(Key {
                    frame: frame(k)?,
                    value: offset + scale * q(i)?,
                    slope: match kind {
                        Kind::Hermite => a * q(i + 1)? + b,
                        Kind::Linear | Kind::Step => 0.0,
                    },
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            target: r.u32(at + TARGET)?,
            kind,
            keys,
        })
    }

    /// Each key's frame and [`SAMPLES`] points after it, up to the next.
    pub(crate) fn times(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for (i, k) in self.keys.iter().enumerate() {
            out.push(k.frame);
            if let Some(next) = self.keys.get(i + 1) {
                let span = next.frame - k.frame;
                out.extend((1..SAMPLES).map(|s| k.frame + span * s as f32 / SAMPLES as f32));
            }
        }
        out
    }

    /// Its value at frame `t`, held past the ends.
    pub(crate) fn at(&self, t: f32) -> f32 {
        let i = self.keys.iter().rposition(|k| k.frame <= t).unwrap_or(0);
        let k = self.keys[i];
        let Some(next) = self.keys.get(i + 1).filter(|n| n.frame > k.frame) else {
            return k.value;
        };
        let span = next.frame - k.frame;
        let u = ((t - k.frame) / span).clamp(0.0, 1.0);
        match self.kind {
            Kind::Linear => return k.value + (next.value - k.value) * u,
            Kind::Step => return k.value,
            Kind::Hermite => {}
        }
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * k.value
            + (u3 - 2.0 * u2 + u) * span * k.slope
            + (-2.0 * u3 + 3.0 * u2) * next.value
            + (u3 - u2) * span * next.slope
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A curve of `n` keys: its flags, then where it starts and ends, its
    /// frame scale, and its values' scale and offset, over `frames` and
    /// `keys` as stored.
    fn stored(flags: u16, n: u16, scales: [f32; 5], frames: &[u8], keys: &[u8]) -> Vec<u8> {
        let keys_at = SIZE + frames.len().next_multiple_of(8);
        let mut d = vec![0; keys_at];
        d[FRAMES..][..8].copy_from_slice(&(SIZE as u64).to_le_bytes());
        d[KEYS..][..8].copy_from_slice(&(keys_at as u64).to_le_bytes());
        d[FLAGS..][..2].copy_from_slice(&flags.to_le_bytes());
        d[KEY_COUNT..][..2].copy_from_slice(&n.to_le_bytes());
        for (i, f) in scales.iter().enumerate() {
            d[0x18 + 4 * i..][..4].copy_from_slice(&f.to_le_bytes());
        }
        d[SIZE..][..frames.len()].copy_from_slice(frames);
        d.extend(keys);
        d
    }

    fn floats(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|f| f.to_le_bytes()).collect()
    }

    #[track_caller]
    fn reads(d: &[u8], want: &[(f32, f32)]) {
        let c = Curve::read(&Reader(d), 0).unwrap();
        for &(t, v) in want {
            assert!((c.at(t) - v).abs() < 1e-3, "at {t}: {}, not {v}", c.at(t));
        }
    }

    /// Frames kept to a scale count from the curve's start, in steps of the
    /// scale alone: 43200 at 1/32 is 1350 frames, past what a signed 1/32
    /// holds. The Barinade scene's own.
    #[test]
    fn scaled_frames_count_from_where_the_curve_starts() {
        let frames: Vec<u8> = [0u16, 21600, 43200]
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        let keys = floats(&[1.0, 0.0, 3.0, 0.0, 5.0, 0.0]);
        let d = stored(
            0x4401,
            3,
            [-124.0, 1226.0, 1.0 / 32.0, 0.0, 0.0],
            &frames,
            &keys,
        );
        reads(&d, &[(-124.0, 1.0), (551.0, 3.0), (1226.0, 5.0)]);
    }

    /// Unscaled ones are frames already, whatever the start.
    #[test]
    fn unscaled_frames_are_kept_whole() {
        let frames: Vec<u8> = [-192i16, 32].iter().flat_map(|f| f.to_le_bytes()).collect();
        let keys = floats(&[2.0, 0.0, 4.0, 0.0]);
        let d = stored(0x4001, 2, [-6.0, 1.0, 0.0, 0.0, 0.0], &frames, &keys);
        reads(&d, &[(-6.0, 2.0), (-2.5, 3.0), (1.0, 4.0)]);
    }

    /// A straight line keeps a value a key and no slope, in floats or in
    /// steps, with no two floats before them.
    #[test]
    fn a_straight_curve_runs_evenly_from_key_to_key() {
        let d = stored(
            0x4412,
            3,
            [30.0, 480.0, 2.0, 0.0, 0.0],
            &[0, 150, 225],
            &floats(&[0.25, 1.0, 0.5]),
        );
        reads(
            &d,
            &[(30.0, 0.25), (180.0, 0.625), (330.0, 1.0), (405.0, 0.75)],
        );
        assert_eq!(spans(&d, 0).unwrap()[1].1, 12);

        let d = stored(0x401a, 2, [0.0, 10.0, 0.0, 0.5, -1.0], &[0, 10], &[0, 8]);
        reads(&d, &[(0.0, -1.0), (5.0, 1.0), (10.0, 3.0)]);
        assert_eq!(spans(&d, 0).unwrap()[1].1, 2);
        assert_eq!(float_keys(&d, 0).unwrap(), None);
    }

    #[test]
    fn a_stepped_curve_holds_each_value_until_the_next_key() {
        let d = stored(
            0x4032,
            3,
            [0.0, 60.0, 0.0, 0.0, 0.0],
            &[0, 30, 60],
            &floats(&[3.0, 4.0, 5.0]),
        );
        reads(
            &d,
            &[
                (0.0, 3.0),
                (29.9, 3.0),
                (30.0, 4.0),
                (59.0, 4.0),
                (60.0, 5.0),
            ],
        );
    }

    #[test]
    fn a_curve_of_a_kind_the_game_has_none_of_is_refused() {
        let d = stored(0x4022, 1, [0.0; 5], &[0], &floats(&[1.0]));
        assert!(Curve::read(&Reader(&d), 0).is_err());
        assert!(spans(&d, 0).is_err());
    }

    #[test]
    fn a_hermite_stretch_meets_its_keys_and_eases_by_its_slopes() {
        let k = |frame, value, slope| Key {
            frame,
            value,
            slope,
        };
        let c = Curve {
            target: 0,
            kind: Kind::Hermite,
            keys: vec![k(0.0, 1.0, 0.0), k(10.0, 2.0, 0.0), k(20.0, 2.0, 0.0)],
        };
        assert_eq!(c.at(0.0), 1.0);
        assert!((c.at(10.0) - 2.0).abs() < 1e-6);
        // Flat slopes ease in and out: the middle is halfway.
        assert!((c.at(5.0) - 1.5).abs() < 1e-6);
        assert!(c.at(2.5) < 1.25);
        // Held past the last key.
        assert_eq!(c.at(99.0), 2.0);
    }

    /// Each way Link's clips keep an eased curve: its frames in a byte, in
    /// fixed point and to a scale, its keys as floats and as steps.
    fn eased() -> [Vec<u8>; 3] {
        let halves = |v: &[u16]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let steps = [floats(&[0.01, -0.5]), halves(&[0, 10, 40, 90, 100, 30])].concat();
        let sharp = floats(&[1.0, 0.1, 3.0, -0.2, 2.0, 0.3]);
        let (whole, part) = ([0.0, 30.0, 0.0, 0.05, 1.0], [5.0, 25.0, 2.0, 0.05, 1.0]);
        [
            stored(0x4002, 3, whole, &[0, 12, 30], &sharp),
            stored(0x4005, 3, whole, &halves(&[0, 400, 960]), &steps),
            stored(0x4405, 3, part, &halves(&[0, 3, 10]), &steps),
        ]
    }

    /// Each of [`eased`]'s curves through `edit`: its value at every half
    /// frame of 30 is `want` of the one it was.
    fn edited(edit: impl Fn(&mut [u8]), want: impl Fn(&Curve, f32) -> f32) {
        for (i, was) in eased().into_iter().enumerate() {
            let mut now = was.clone();
            edit(&mut now);
            let read = |d| Curve::read(&Reader(d), 0).unwrap();
            let (was, now) = (read(&was), read(&now));
            for t in (0..=60).map(|t| t as f32 / 2.0) {
                let (want, got) = (want(&was, t), now.at(t));
                assert!((want - got).abs() < 1e-4, "{i} at {t}: {got}, not {want}");
            }
        }
    }

    #[test]
    fn a_reversed_curve_runs_from_the_clip_s_end_to_its_start() {
        edited(
            |d| reverse(d, &[0], 30.0).unwrap(),
            |was, t| was.at(30.0 - t),
        );
    }

    #[test]
    fn a_curve_scaled_from_its_rest_strays_that_much_as_far() {
        edited(
            |d| scale_from(d, 0, 1.0, -0.5).unwrap(),
            |was, t| 1.0 - 0.5 * (was.at(t) - 1.0),
        );
    }
}
