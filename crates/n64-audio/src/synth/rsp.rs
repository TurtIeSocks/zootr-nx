//! The audio microcode's commands, run on a model of its 4 KB of data
//! memory (DMEM). Samples there are big-endian 16-bit, and an address past
//! the end wraps to its start, as the RSP's does.
//!
//! Each command keeps the microcode's rounding of its size: whole 16-byte
//! rows, whole frames of 16 samples, whole blocks of 8.

use super::super::vadpcm::{self, Codec};

/// The bytes of DMEM.
const DMEM: usize = 0x1000;

/// Flags the decoder, the resampler and the filter take.
pub const INIT: u8 = 1;
pub const CONTINUE: u8 = 0;
pub const LOOP: u8 = 2;

pub struct Rsp {
    dmem: Box<[u8; DMEM]>,
    /// A decoder's or a resampler's input and output, and its bytes.
    input: usize,
    output: usize,
    bytes: usize,
    /// The loaded codebook, 16 coefficients a predictor.
    book: Vec<i16>,
    /// The envelope mixer's volumes and their steps every 8 samples.
    vol: [u16; 2],
    rate: [u16; 2],
    vol_wet: u16,
    rate_wet: u16,
    /// The filter's bytes and taps.
    filter_bytes: usize,
    filter: [i16; 8],
}

impl Default for Rsp {
    fn default() -> Rsp {
        Rsp {
            dmem: Box::new([0; DMEM]),
            input: 0,
            output: 0,
            bytes: 0,
            book: Vec::new(),
            vol: [0; 2],
            rate: [0; 2],
            vol_wet: 0,
            rate_wet: 0,
            filter_bytes: 0,
            filter: [0; 8],
        }
    }
}

fn up(n: usize, to: usize) -> usize {
    n.next_multiple_of(to)
}

fn clamp(v: i32) -> i16 {
    v.clamp(i16::MIN.into(), i16::MAX.into()) as i16
}

impl Rsp {
    pub fn byte(&self, at: usize) -> u8 {
        self.dmem[at % DMEM]
    }

    pub fn get(&self, at: usize) -> i16 {
        i16::from_be_bytes([self.byte(at), self.byte(at + 1)])
    }

    pub fn put(&mut self, at: usize, v: i16) {
        let [hi, lo] = v.to_be_bytes();
        self.dmem[at % DMEM] = hi;
        self.dmem[(at + 1) % DMEM] = lo;
    }

    /// `n` samples from `at`.
    pub fn samples(&self, at: usize, n: usize) -> Vec<i16> {
        (0..n).map(|i| self.get(at + 2 * i)).collect()
    }

    pub fn put_samples(&mut self, at: usize, samples: &[i16]) {
        for (i, &s) in samples.iter().enumerate() {
            self.put(at + 2 * i, s);
        }
    }

    pub fn load(&mut self, at: usize, data: &[u8]) {
        for (i, &b) in data.iter().enumerate() {
            self.dmem[(at + i) % DMEM] = b;
        }
    }

    pub fn clear(&mut self, at: usize, bytes: usize) {
        for i in 0..up(bytes, 16) {
            self.dmem[(at + i) % DMEM] = 0;
        }
    }

    /// Copies `bytes` (whole rows) as one move, overlap and all.
    pub fn copy(&mut self, from: usize, to: usize, bytes: usize) {
        let n = up(bytes, 16);
        let held: Vec<u8> = (0..n).map(|i| self.byte(from + i)).collect();
        self.load(to, &held);
    }

    /// `to` mixed with `from` times `gain` (a 1.15 fraction), in rows of
    /// 16 bytes, two at a time. A gain of -1 takes `from` away instead.
    pub fn mix(&mut self, rows: usize, gain: i16, from: usize, to: usize) {
        let n = up((rows * 16) & !15, 32) / 2;
        for i in 0..n {
            let (a, b) = (from + 2 * i, to + 2 * i);
            let (x, y) = (i32::from(self.get(a)), i32::from(self.get(b)));
            let v = if gain == i16::MIN {
                y - x
            } else {
                (y * 0x7FFF + x * i32::from(gain) + 0x4000) >> 15
            };
            self.put(b, clamp(v));
        }
    }

    /// Left and right, `samples` each, taken in turn to `to`.
    pub fn interleave(&mut self, to: usize, left: usize, right: usize, samples: usize) {
        let n = up(2 * samples, 8) / 2;
        let l = self.samples(left, n);
        let r = self.samples(right, n);
        for i in 0..n {
            self.put(to + 4 * i, l[i]);
            self.put(to + 4 * i + 2, r[i]);
        }
    }

    /// Every other sample of `from`, `samples` of them in blocks of 8.
    pub fn interl(&mut self, from: usize, to: usize, samples: usize) {
        for i in 0..up(samples.max(1), 8) {
            let s = self.get(from + 4 * i);
            self.put(to + 2 * i, s);
        }
    }

    pub fn set_buffer(&mut self, input: usize, output: usize, bytes: usize) {
        (self.input, self.output, self.bytes) = (input, output, bytes);
    }

    pub fn load_book(&mut self, coefs: &[i16]) {
        self.book = coefs.to_vec();
    }

    /// Decodes VADPCM frames from the input, after the 16 samples it
    /// carries on from: none, the loop's or the last call's. Leaves the
    /// last 16 decoded in `state`.
    pub fn decode(&mut self, flags: u8, small: bool, state: &mut [i16; 16], from: &[i16; 16]) {
        let start = if flags & INIT != 0 {
            [0; 16]
        } else if flags & LOOP != 0 {
            *from
        } else {
            *state
        };
        let (codec, frame) = if small {
            (Codec::Small, 5)
        } else {
            (Codec::Adpcm, 9)
        };
        self.put_samples(self.output, &start);
        let mut out = self.output + 32;
        let mut input = self.input;
        let mut last = [start[14], start[15]];
        for _ in 0..up(self.bytes, 32) / 32 {
            let head = self.byte(input);
            let body: Vec<u8> = (1..frame).map(|i| self.byte(input + i)).collect();
            input += frame;
            let p = usize::from(head & 0xF) * 16;
            let coefs: [i16; 16] =
                std::array::from_fn(|i| self.book.get(p + i).copied().unwrap_or(0));
            let residuals = vadpcm::residuals(codec, head >> 4, &body);
            for half in residuals.as_chunks::<8>().0 {
                let decoded = vadpcm::predict(half, &coefs, last);
                last = [decoded[6], decoded[7]];
                self.put_samples(out, &decoded);
                out += 16;
            }
        }
        let tail = self.samples(out - 32, 16);
        state.copy_from_slice(&tail);
    }

    /// Resamples the input to the output at `pitch` (1.15), four taps a
    /// sample from `table`, carrying on from `state`.
    pub fn resample(
        &mut self,
        flags: u8,
        pitch: u16,
        state: &mut [i16; 16],
        table: &[[i16; 4]; 64],
    ) {
        let mut tmp = [0i16; 16];
        if flags & INIT == 0 {
            tmp = *state;
        }
        let first = self.input;
        let mut input = first - 8;
        self.put_samples(input, &tmp[..4]);
        let mut acc = u32::from(tmp[4] as u16);
        let mut out = self.output;
        for _ in 0..up(self.bytes, 16) / 2 {
            let taps = &table[((acc * 64) >> 16) as usize];
            let v: i32 = (0..4)
                .map(|k| (i32::from(self.get(input + 2 * k)) * i32::from(taps[k]) + 0x4000) >> 15)
                .sum();
            self.put(out, clamp(v));
            out += 2;
            acc += u32::from(pitch) << 1;
            input += 2 * (acc >> 16) as usize;
            acc &= 0xFFFF;
        }
        state[4] = acc as i16;
        state[..4].copy_from_slice(&self.samples(input, 4));
        let mut i = ((input + 8 - first) / 2) & 7;
        input -= 2 * i;
        if i != 0 {
            i += 8;
        }
        state[5] = -(i as i16);
        state[8..].copy_from_slice(&self.samples(input, 8));
    }

    /// The envelope mixer's start: the wet volume, its step, and the
    /// left's and right's steps.
    pub fn env_setup(&mut self, wet: u8, rate_wet: i16, left: i16, right: i16) {
        self.vol_wet = u16::from(wet) << 8;
        self.rate_wet = rate_wet as u16;
        self.rate = [left as u16, right as u16];
    }

    pub fn env_volume(&mut self, left: u16, right: u16) {
        self.vol = [left, right];
    }

    /// Mixes `samples` from `from` into the dry and wet channels (left,
    /// right, wet left, wet right), each scaled by its volume and flipped
    /// where its flag asks. The volumes step every 8 samples.
    pub fn env_mix(
        &mut self,
        from: usize,
        samples: usize,
        swap: bool,
        flips: [i16; 4],
        to: [usize; 4],
    ) {
        let (mut vol, mut vol_wet) = (self.vol, self.vol_wet);
        let mut at = to;
        for block in 0..up(samples, 16) / 8 {
            for k in 0..8 {
                let s = i32::from(self.get(from + 16 * block + 2 * k));
                let dry: [i16; 2] =
                    std::array::from_fn(|j| ((s * i32::from(vol[j])) >> 16) as i16 ^ flips[j]);
                for j in 0..2 {
                    let d = self.get(at[j]);
                    self.put(at[j], clamp(i32::from(d) + i32::from(dry[j])));
                    let wet_in = dry[usize::from(swap) ^ j];
                    let w = ((i32::from(wet_in) * i32::from(vol_wet)) >> 16) as i16 ^ flips[2 + j];
                    let d = self.get(at[2 + j]);
                    self.put(at[2 + j], clamp(i32::from(d) + i32::from(w)));
                }
                for a in &mut at {
                    *a += 2;
                }
            }
            for (v, rate) in vol.iter_mut().zip(self.rate) {
                *v = v.wrapping_add(rate);
            }
            vol_wet = vol_wet.wrapping_add(self.rate_wet);
        }
    }

    pub fn filter_setup(&mut self, bytes: usize, taps: [i16; 8]) {
        self.filter_bytes = up(bytes, 16);
        self.filter = taps;
    }

    /// The 8-tap filter over `at`, its taps eased halfway from the last
    /// call's, carrying on from `state` (the last 8 inputs, then the taps).
    pub fn filter(&mut self, flags: u8, at: usize, state: &mut [i16; 16]) {
        let (mut tmp, prev) = if flags == INIT {
            ([0i16; 16], [0i16; 8])
        } else {
            let mut tmp = [0; 16];
            tmp[..8].copy_from_slice(&state[..8]);
            (tmp, std::array::from_fn(|i| state[8 + i]))
        };
        for (tap, prev) in self.filter.iter_mut().zip(prev) {
            *tap = ((i32::from(prev) + i32::from(*tap)) / 2) as i16;
        }
        let mut buf = at;
        for _ in 0..self.filter_bytes.max(1).div_ceil(16) {
            tmp[8..].copy_from_slice(&self.samples(buf, 8));
            for i in 0..8 {
                let v: i64 = 0x4000
                    + (0..8)
                        .map(|j| i64::from(tmp[i + j]) * i64::from(self.filter[7 - j]))
                        .sum::<i64>();
                self.put(buf + 2 * i, clamp((v >> 15) as i32));
            }
            tmp.copy_within(8.., 0);
            buf += 16;
        }
        state[..8].copy_from_slice(&tmp[..8]);
        state[8..].copy_from_slice(&self.filter);
    }

    /// `bytes` at `at` times `gain` (4.4 fixed point).
    pub fn gain(&mut self, gain: u8, at: usize, bytes: usize) {
        for i in 0..up(bytes, 32) / 2 {
            let s = i32::from(self.get(at + 2 * i));
            self.put(at + 2 * i, clamp((s * i32::from(gain)) >> 4));
        }
    }

    /// `copies` of the 128 bytes at `from`, one after another at `to`.
    pub fn duplicate(&mut self, copies: usize, from: usize, to: usize) {
        let held: Vec<u8> = (0..128).map(|i| self.byte(from + i)).collect();
        for c in 0..copies {
            self.load(to + 128 * c, &held);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_past_dmem_wraps() {
        let mut rsp = Rsp::default();
        rsp.put(0xFFF, 0x1234);
        assert_eq!(rsp.byte(0xFFF), 0x12);
        assert_eq!(rsp.byte(0), 0x34);
    }

    #[test]
    fn mixing_adds_at_the_gain_and_minus_one_subtracts() {
        let mut rsp = Rsp::default();
        rsp.put_samples(0, &[1000; 16]);
        rsp.put_samples(0x100, &[100; 16]);
        rsp.mix(2, 0x4000, 0, 0x100);
        assert_eq!(rsp.get(0x100), 100 + 500);
        rsp.mix(2, i16::MIN, 0, 0x100);
        assert_eq!(rsp.get(0x100), 600 - 1000);
    }

    #[test]
    fn resampling_at_one_carries_the_samples_through() {
        // Taps that take the second input: at pitch 1.0 each output is the
        // input two back, the state's for the first.
        let mut table = [[0; 4]; 64];
        table.fill([0, 0x7FFF, 0, 0]);
        let mut rsp = Rsp::default();
        let input: Vec<i16> = (1..=32).map(|i| i * 1000).collect();
        rsp.put_samples(0x100, &input);
        rsp.set_buffer(0x100, 0x400, 32);
        let mut state = [0; 16];
        rsp.resample(INIT, 0x8000, &mut state, &table);
        let out = rsp.samples(0x400, 16);
        let scaled = |s: i32| ((s * 0x7FFF + 0x4000) >> 15) as i16;
        assert_eq!(&out[..4], &[0, 0, 0, scaled(1000)]);
        assert_eq!(out[15], scaled(13000));
        // The next call carries on from the samples this one stopped at.
        rsp.put_samples(0x100, &input[16..]);
        rsp.resample(CONTINUE, 0x8000, &mut state, &table);
        assert_eq!(rsp.get(0x400), scaled(14000));
    }

    #[test]
    fn the_envelope_steps_every_eight_samples() {
        let mut rsp = Rsp::default();
        rsp.put_samples(0, &[0x4000; 16]);
        rsp.env_setup(0, 0, 0x1000, 0);
        rsp.env_volume(0x8000, 0x8000);
        let to = [0x200, 0x300, 0x400, 0x500];
        rsp.env_mix(0, 16, false, [0; 4], to);
        assert_eq!(rsp.get(0x200), 0x2000);
        assert_eq!(rsp.get(0x200 + 16), ((0x4000 * 0x9000) >> 16) as i16);
        assert_eq!(rsp.get(0x300 + 16), 0x2000);
        assert_eq!(rsp.get(0x400), 0, "no wet volume");
    }
}
