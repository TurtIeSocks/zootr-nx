//! DSP-ADPCM, the codec of every BWAV: 8-byte frames of 14 samples. A
//! frame's first byte picks one of 8 coefficient pairs (high nibble) and a
//! scale, a power of two (low nibble). Each sample is its signed nibble
//! times the scale, plus the pair's prediction from the two samples before
//! it, in 11-bit fixed point.
//!
//! The encoder picks the 8 pairs for a whole channel: each frame's own best
//! predictor by least squares, then those grouped into 8 by weighted
//! k-means. Each frame then takes the pair and scale that rebuild it with
//! the least error, rebuilt exactly as the decoder does.

use anyhow::{Result, ensure};

/// Samples in one frame: a header byte, then 7 bytes of nibbles.
pub const FRAME_SAMPLES: usize = 14;
pub const FRAME_BYTES: usize = 8;
const PAIRS: usize = 8;
/// One fixed-point unit of a coefficient.
const ONE: f64 = 2048.0;
/// The largest scale exponent tried: 2^12 times 8 spans the 16-bit range.
const MAX_SCALE: u8 = 12;
const KMEANS_ROUNDS: usize = 24;

/// A channel's coefficient pairs, in 11-bit fixed point, by header value.
pub type Coefs = [[i16; 2]; PAIRS];

/// The pairs as a BWAV channel stores them: 16 values in a row.
pub fn flat(coefs: &Coefs) -> [i16; 16] {
    let mut out = [0; 16];
    for (i, [a, b]) in coefs.iter().enumerate() {
        (out[2 * i], out[2 * i + 1]) = (*a, *b);
    }
    out
}

/// The sample a nibble gives, as the game's decoder makes it.
fn rebuilt(nibble: i32, scale: i32, pair: [i16; 2], h1: i32, h2: i32) -> i32 {
    let predicted = i64::from(pair[0]) * i64::from(h1) + i64::from(pair[1]) * i64::from(h2);
    let s = ((i64::from(nibble * scale) << 11) + 1024 + predicted) >> 11;
    s.clamp(i16::MIN.into(), i16::MAX.into()) as i32
}

/// `n` samples of DSP-ADPCM, stopping early where the data runs out.
pub fn decode(data: &[u8], n: usize, coefs: &[i16; 16]) -> Result<Vec<i16>> {
    let held = data.len().div_ceil(FRAME_BYTES) * FRAME_SAMPLES;
    let mut out = Vec::with_capacity(n.min(held));
    let (mut h1, mut h2) = (0i32, 0i32);
    // The last frame may be cut after its last nibble.
    for frame in data.chunks(FRAME_BYTES) {
        let scale = 1i32 << (frame[0] & 0xF);
        let pair = (frame[0] >> 4) as usize;
        ensure!(pair < PAIRS, "a DSP-ADPCM frame of pair {pair}");
        let pair = [coefs[2 * pair], coefs[2 * pair + 1]];
        for k in 0..FRAME_SAMPLES {
            if out.len() == n {
                return Ok(out);
            }
            let Some(&byte) = frame.get(1 + k / 2) else {
                return Ok(out);
            };
            let nibble = if k % 2 == 0 { byte >> 4 } else { byte & 0xF };
            let s = rebuilt(((nibble as i32) << 28) >> 28, scale, pair, h1, h2);
            out.push(s as i16);
            (h2, h1) = (h1, s);
        }
    }
    Ok(out)
}

/// The bytes `n` samples take: whole frames, then a last frame cut after
/// its last nibble, as the game's streams end.
pub fn bytes_for(n: usize) -> usize {
    let (whole, rest) = (n / FRAME_SAMPLES, n % FRAME_SAMPLES);
    whole * FRAME_BYTES + if rest == 0 { 0 } else { 1 + rest.div_ceil(2) }
}

/// One channel encoded: its frames (cut as [`bytes_for`] says) and pairs.
pub struct Encoded {
    pub data: Vec<u8>,
    pub coefs: Coefs,
}

pub fn encode(samples: &[i16]) -> Encoded {
    let coefs = coefficients(samples);
    let mut data = Vec::with_capacity(samples.len().div_ceil(FRAME_SAMPLES) * FRAME_BYTES);
    let (mut h1, mut h2) = (0i32, 0i32);
    for chunk in samples.chunks(FRAME_SAMPLES) {
        let best = (0..PAIRS)
            .flat_map(|p| scales(chunk, coefs[p], h1, h2).map(move |s| (p, s)))
            .map(|(p, s)| frame(chunk, p, s, coefs[p], h1, h2))
            .min_by_key(|f| f.error)
            .expect("8 pairs give at least one frame");
        data.extend_from_slice(&best.bytes);
        (h1, h2) = (best.h1, best.h2);
    }
    data.truncate(bytes_for(samples.len()));
    Encoded { data, coefs }
}

struct Frame {
    bytes: [u8; FRAME_BYTES],
    error: u64,
    h1: i32,
    h2: i32,
}

/// The scales worth trying for `chunk` with `pair`: the smallest whose
/// nibbles reach its largest prediction error, read from the source, and
/// the one above it.
fn scales(chunk: &[i16], pair: [i16; 2], h1: i32, h2: i32) -> impl Iterator<Item = u8> {
    let (mut p1, mut p2, mut worst) = (h1, h2, 0i32);
    for &x in chunk {
        let predicted = (pair[0] as i32 * p1 + pair[1] as i32 * p2 + 1024) >> 11;
        worst = worst.max((x as i32 - predicted).abs());
        (p2, p1) = (p1, x as i32);
    }
    let mut s = 0u8;
    while s < MAX_SCALE && (7i32 << s) < worst {
        s += 1;
    }
    s..=(s + 1).min(MAX_SCALE)
}

/// `chunk` as one frame of `pair` (header value `p`) and scale 2^`s`.
fn frame(chunk: &[i16], p: usize, s: u8, pair: [i16; 2], h1: i32, h2: i32) -> Frame {
    let scale = 1i32 << s;
    let mut bytes = [0u8; FRAME_BYTES];
    bytes[0] = ((p as u8) << 4) | s;
    let (mut h1, mut h2, mut error) = (h1, h2, 0u64);
    for (k, &x) in chunk.iter().enumerate() {
        let predicted = pair[0] as i32 * h1 + pair[1] as i32 * h2;
        let wanted = ((x as i32) << 11) - predicted - 1024;
        let nibble = ((wanted as f64) / ((scale << 11) as f64)).round() as i32;
        let nibble = nibble.clamp(-8, 7);
        let got = rebuilt(nibble, scale, pair, h1, h2);
        error += ((got - x as i32) as i64).pow(2) as u64;
        let bits = (nibble & 0xF) as u8;
        bytes[1 + k / 2] |= if k % 2 == 0 { bits << 4 } else { bits };
        (h2, h1) = (h1, got);
    }
    Frame {
        bytes,
        error,
        h1,
        h2,
    }
}

/// The 8 pairs for a channel: each frame's least-squares predictor, weighted
/// by the frame's energy, grouped by k-means. A silent channel gets zeros.
fn coefficients(samples: &[i16]) -> Coefs {
    let mut points: Vec<([f64; 2], f64)> = Vec::new();
    for (i, chunk) in samples.chunks(FRAME_SAMPLES).enumerate() {
        let start = i * FRAME_SAMPLES;
        let at = |n: usize| samples.get(n).map_or(0.0, |&s| s as f64);
        let back = |n: usize, by: usize| -> f64 { n.checked_sub(by).map_or(0.0, at) };
        let (mut r11, mut r12, mut r22, mut r1, mut r2) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for n in start..start + chunk.len() {
            let (x, x1, x2) = (at(n), back(n, 1), back(n, 2));
            r11 += x1 * x1;
            r12 += x1 * x2;
            r22 += x2 * x2;
            r1 += x * x1;
            r2 += x * x2;
        }
        let det = r11 * r22 - r12 * r12;
        if r11 <= 0.0 || det.abs() < 1e-9 * r11 * r22.max(1.0) {
            continue;
        }
        let a = [(r1 * r22 - r2 * r12) / det, (r2 * r11 - r1 * r12) / det];
        points.push((stable(a), r11));
    }
    let mut centers = seeds(&points);
    for _ in 0..KMEANS_ROUNDS {
        let mut sums = [[0.0f64; 3]; PAIRS];
        for (p, w) in &points {
            let c = nearest(&centers, *p);
            sums[c][0] += p[0] * w;
            sums[c][1] += p[1] * w;
            sums[c][2] += w;
        }
        for (c, [a, b, w]) in centers.iter_mut().zip(sums) {
            if w > 0.0 {
                *c = [a / w, b / w];
            }
        }
    }
    let fixed = |v: f64| (v * ONE).round().clamp(i16::MIN as f64, i16::MAX as f64) as i16;
    let mut out = [[0i16; 2]; PAIRS];
    for (o, c) in out.iter_mut().zip(centers) {
        *o = [fixed(c[0]), fixed(c[1])];
    }
    out
}

/// A predictor pulled inside the stable triangle (|a2| < 1, |a1| < 1 - a2),
/// so a rebuilt frame's errors die away rather than ring.
fn stable([a1, a2]: [f64; 2]) -> [f64; 2] {
    let a2 = a2.clamp(-0.99, 0.99);
    let edge = 0.99 * (1.0 - a2);
    [a1.clamp(-edge, edge), a2]
}

/// The k-means start: the heaviest point, then each next the point
/// farthest from those chosen, weighted. Pairs left over stay at zero
/// (no prediction), which every channel can use.
fn seeds(points: &[([f64; 2], f64)]) -> [[f64; 2]; PAIRS] {
    let mut centers = [[0.0; 2]; PAIRS];
    let Some(first) = points.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return centers;
    };
    centers[1] = first.0;
    for k in 2..PAIRS {
        let far = points.iter().max_by(|a, b| {
            let d = |p: &([f64; 2], f64)| distance(&centers[..k], p.0) * p.1;
            d(a).total_cmp(&d(b))
        });
        centers[k] = far.map_or([0.0; 2], |p| p.0);
    }
    centers
}

fn distance(centers: &[[f64; 2]], p: [f64; 2]) -> f64 {
    centers
        .iter()
        .map(|c| (c[0] - p[0]).powi(2) + (c[1] - p[1]).powi(2))
        .fold(f64::INFINITY, f64::min)
}

fn nearest(centers: &[[f64; 2]; PAIRS], p: [f64; 2]) -> usize {
    (0..PAIRS)
        .min_by(|&a, &b| {
            let d = |c: [f64; 2]| (c[0] - p[0]).powi(2) + (c[1] - p[1]).powi(2);
            d(centers[a]).total_cmp(&d(centers[b]))
        })
        .expect("8 centers")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signal-to-noise of `got` against `want`, in decibels.
    fn snr(want: &[i16], got: &[i16]) -> f64 {
        let signal: f64 = want.iter().map(|&s| (s as f64).powi(2)).sum();
        let noise: f64 = (want.iter().zip(got))
            .map(|(&a, &b)| (a as f64 - b as f64).powi(2))
            .sum();
        10.0 * (signal / noise.max(1.0)).log10()
    }

    fn round_trip(samples: &[i16]) -> Vec<i16> {
        let e = encode(samples);
        assert_eq!(e.data.len(), bytes_for(samples.len()));
        decode(&e.data, samples.len(), &flat(&e.coefs)).unwrap()
    }

    #[test]
    fn a_sine_comes_back_close() {
        let sine: Vec<i16> = (0..48000)
            .map(|i| (12000.0 * (i as f64 * 440.0 * std::f64::consts::TAU / 48000.0).sin()) as i16)
            .collect();
        let got = round_trip(&sine);
        assert_eq!(got.len(), sine.len());
        assert!(snr(&sine, &got) > 40.0, "{} dB", snr(&sine, &got));
    }

    #[test]
    fn noise_and_a_mix_of_tones_come_back_close() {
        // A fixed pseudo-random walk under two tones: no predictor fits it
        // well, so the scales have to.
        let mut x = 0x1234_5678u32;
        let mix: Vec<i16> = (0..30000)
            .map(|i| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                let t = i as f64 * std::f64::consts::TAU / 48000.0;
                let tones = 6000.0 * (t * 220.0).sin() + 4000.0 * (t * 1375.0).sin();
                (tones + (x % 2001) as f64 - 1000.0) as i16
            })
            .collect();
        assert!(snr(&mix, &round_trip(&mix)) > 20.0);
    }

    #[test]
    fn silence_and_odd_lengths_survive() {
        assert_eq!(round_trip(&[0; 100]), vec![0; 100]);
        assert_eq!(round_trip(&[]), Vec::<i16>::new());
        let short = [1000, -1000, 500];
        let got = round_trip(&short);
        assert_eq!(got.len(), 3);
        assert!(snr(&short, &got) > 20.0);
    }

    #[test]
    fn a_cut_frame_ends_after_its_last_nibble() {
        assert_eq!(bytes_for(14), 8);
        assert_eq!(bytes_for(15), 8 + 2);
        assert_eq!(bytes_for(17), 8 + 1 + 2);
        assert_eq!(bytes_for(0), 0);
    }

    #[test]
    fn a_frame_naming_a_pair_past_the_eighth_is_refused() {
        assert!(decode(&[0x80, 0, 0, 0, 0, 0, 0, 0], 14, &[0; 16]).is_err());
    }

    #[test]
    fn the_strongest_prediction_stays_in_range() {
        // Two samples at the bottom, then a pair that pushes them on.
        let mut coefs = [0; 16];
        (coefs[2], coefs[3]) = (i16::MIN, i16::MIN);
        let loud = [0x0c, 0x88, 0x88, 0x88, 0x88, 0x88, 0x88, 0x88];
        let pushed = [0x1c, 0x77, 0x77, 0x77, 0x77, 0x77, 0x77, 0x77];
        let got = decode(&[loud, pushed].concat(), 28, &coefs).unwrap();
        assert_eq!(got[14], i16::MAX);
    }

    #[test]
    fn a_length_past_the_data_asks_for_no_more_than_the_data_holds() {
        let got = decode(&[0; 8], usize::MAX, &[0; 16]).unwrap();
        assert_eq!(got.len(), 14);
    }
}
