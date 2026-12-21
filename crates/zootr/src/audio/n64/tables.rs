//! The audio driver's own tables, read from the ROM's `code` file: pitch
//! and bend ratios, pan curves, the short-note tables, the default
//! envelope, the filters, the synthetic waves and the sequence opcodes'
//! argument shapes. They sit in one block, in the order the driver's data
//! file lays them out, so a build names the block's address alone.

use anyhow::{Context, Result};

/// Where each table sits, counted from the block's start (the first wave).
const WAVES: usize = 0;
const BEND_OCTAVE: usize = 0x1024;
const BEND_FINE: usize = 0x1424;
const PITCH: usize = 0x1824;
const SHORT_VELOCITY: usize = 0x1A24;
const SHORT_GATE: usize = 0x1A34;
const ENVELOPE: usize = 0x1A44;
const PAN_HEADSET: usize = 0x1B98;
const PAN_STEREO: usize = 0x1D98;
const PAN_DEFAULT: usize = 0x1F98;
const LOW_PASS: usize = 0x2198;
const HIGH_PASS: usize = 0x2298;

/// Samples in one synthetic wave: 64 at each of four harmonics.
pub const WAVE: usize = 256;

/// The opcodes with arguments start here; the table runs to the last.
pub const ARGS_FIRST: u8 = 0xB0;

#[derive(Clone, Debug)]
pub struct Tables {
    /// The synthetic waves 0-7 (sawtooth, triangle, sine, square, white
    /// noise, an unnamed one, an eighth and a quarter pulse), `WAVE`
    /// samples each. Wave 8 is the game's own code read as samples, from
    /// a random place each update: synthesis makes that one.
    pub waves: Vec<i16>,
    /// A ratio for each of 256 steps across an octave down and up, then
    /// across two semitones.
    pub bend_octave: [f32; 256],
    pub bend_fine: [f32; 256],
    /// Each note's ratio to the note a sample was made for.
    pub pitch: [f32; 128],
    pub short_velocity: [u8; 16],
    pub short_gate: [u8; 16],
    pub envelope: [(i16, i16); 4],
    /// Each pan's volume, left's at the pan and right's at its mirror.
    pub pan_headset: [f32; 128],
    pub pan_stereo: [f32; 128],
    pub pan_default: [f32; 128],
    /// Eight taps for each cutoff.
    pub low_pass: [i16; 16 * 8],
    pub high_pass: [i16; 15 * 8],
    /// Each opcode from `ARGS_FIRST` on: bits 0-1 its argument count, and
    /// from bit 7 down, one bit an argument, set for two bytes.
    pub args: [u8; 0x50],
}

impl Tables {
    /// The tables in `code` (loaded at `vram`), from the block at `block`
    /// and the argument shapes at `args`.
    pub fn read(code: &[u8], vram: u32, block: u32, args: u32) -> Result<Tables> {
        let at = |addr: u32| {
            addr.checked_sub(vram)
                .map(|a| a as usize)
                .context("a driver table before the code")
        };
        let (block, args) = (at(block)?, at(args)?);
        let bytes = |from: usize, len: usize| {
            code.get(from..from + len)
                .context("a driver table past the code")
        };
        Ok(Tables {
            waves: halves(bytes(block + WAVES, 8 * WAVE * 2)?),
            bend_octave: fixed(code, block + BEND_OCTAVE, f32::from_be_bytes)?,
            bend_fine: fixed(code, block + BEND_FINE, f32::from_be_bytes)?,
            pitch: fixed(code, block + PITCH, f32::from_be_bytes)?,
            short_velocity: bytes(block + SHORT_VELOCITY, 16)?.try_into()?,
            short_gate: bytes(block + SHORT_GATE, 16)?.try_into()?,
            envelope: {
                let h = halves(bytes(block + ENVELOPE, 16)?);
                [(h[0], h[1]), (h[2], h[3]), (h[4], h[5]), (h[6], h[7])]
            },
            pan_headset: fixed(code, block + PAN_HEADSET, f32::from_be_bytes)?,
            pan_stereo: fixed(code, block + PAN_STEREO, f32::from_be_bytes)?,
            pan_default: fixed(code, block + PAN_DEFAULT, f32::from_be_bytes)?,
            low_pass: fixed(code, block + LOW_PASS, i16::from_be_bytes)?,
            high_pass: fixed(code, block + HIGH_PASS, i16::from_be_bytes)?,
            args: bytes(args, 0x50)?.try_into()?,
        })
    }

    /// Wave `id`'s samples at `harmonic`, 64 of them.
    pub fn wave(&self, id: usize, harmonic: usize) -> &[i16] {
        let at = id * WAVE + harmonic * 64;
        &self.waves[at..at + 64]
    }
}

fn halves(bytes: &[u8]) -> Vec<i16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_be_bytes(*b))
        .collect()
}

/// `N` values of `W` bytes each at `at`.
fn fixed<const N: usize, const W: usize, T: Copy + Default>(
    code: &[u8],
    at: usize,
    from: fn([u8; W]) -> T,
) -> Result<[T; N]> {
    let bytes = code
        .get(at..at + N * W)
        .context("a driver table past the code")?;
    let mut out = [T::default(); N];
    for (o, b) in out.iter_mut().zip(bytes.as_chunks::<W>().0) {
        *o = from(*b);
    }
    Ok(out)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Made-up tables for a fake ROM's code: equal-tempered pitches, a
    /// sine for vibrato, level pans, and argument shapes for the opcodes
    /// the tests run (one byte unless marked two).
    pub fn fake(block: &mut [u8], args: &mut [u8]) {
        let mut put = |at: usize, bytes: &[u8]| block[at..at + bytes.len()].copy_from_slice(bytes);
        let floats = |f: &dyn Fn(f32) -> f32, n: usize| -> Vec<u8> {
            (0..n).flat_map(|i| f(i as f32).to_be_bytes()).collect()
        };
        let sine: Vec<u8> = (0..64)
            .map(|i| ((i as f32 / 64.0 * std::f32::consts::TAU).sin() * 32767.0) as i16)
            .flat_map(i16::to_be_bytes)
            .collect();
        put(WAVES + 2 * WAVE * 2, &sine);
        put(BEND_OCTAVE, &floats(&|i| ((i - 128.0) / 128.0).exp2(), 256));
        put(BEND_FINE, &floats(&|i| ((i - 128.0) / 768.0).exp2(), 256));
        put(PITCH, &floats(&|i| ((i - 39.0) / 12.0).exp2(), 128));
        put(
            SHORT_VELOCITY,
            &[
                12, 25, 38, 51, 57, 64, 71, 76, 83, 89, 96, 102, 109, 115, 121, 127,
            ],
        );
        put(
            SHORT_GATE,
            &[
                229, 203, 177, 151, 139, 126, 113, 100, 87, 74, 61, 48, 36, 23, 10, 0,
            ],
        );
        let envelope: Vec<u8> = [1i16, 32000, 1000, 32000, -1, 0, 0, 0]
            .into_iter()
            .flat_map(i16::to_be_bytes)
            .collect();
        put(ENVELOPE, &envelope);
        let level = floats(&|_| 0.707, 128);
        put(PAN_STEREO, &level);
        put(PAN_DEFAULT, &level);
        const ONE: u8 = 0x01;
        const TWO: u8 = 0x81;
        let shapes: &[(u8, u8)] = &[
            (0xC1, ONE),
            (0xC2, TWO),
            (0xC6, ONE),
            (0xD3, ONE),
            (0xD4, ONE),
            (0xDA, TWO),
            (0xDB, ONE),
            (0xDD, ONE),
            (0xDF, ONE),
            (0xE9, ONE),
            (0xF1, ONE),
            (0xF2, ONE),
            (0xF3, ONE),
            (0xF4, ONE),
            (0xF5, TWO),
            (0xF8, ONE),
            (0xF9, TWO),
            (0xFA, TWO),
            (0xFB, TWO),
            (0xFC, TWO),
        ];
        for &(op, shape) in shapes {
            args[usize::from(op - ARGS_FIRST)] = shape;
        }
    }
}
