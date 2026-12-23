//! One note's synthesis for a tick: its sample decoded (or its wave
//! repeated) to the samples its pitch needs, resampled to the tick's
//! length, filtered, and mixed into the dry and wet channels at its
//! volume.

use anyhow::{Context, Result, bail};

use super::super::vadpcm::Codec;
use super::rsp::{CONTINUE, INIT, LOOP};
use super::{
    COMB_TEMP, COMPRESSED, LEFT, RIGHT, Synth, TEMP, UNCOMPRESSED_NOTE, WET_LEFT, WET_RIGHT,
};
use crate::driver::{SampleState, Source};

/// A frame's samples, and a wave's.
const FRAME: i32 = 16;
const WAVE: usize = 64;

/// A wave's period at each harmonic.
const PERIODS: [i32; 4] = [64, 32, 16, 8];

/// What a note's synthesis keeps from tick to tick.
#[derive(Clone, Default)]
pub(super) struct Voice {
    restart: bool,
    pos: i32,
    frac: u16,
    vol: [u16; 2],
    reverb_vol: u8,
    comb_needs_init: bool,
    adpcm: [i16; 16],
    resample: [i16; 16],
    filter: [i16; 16],
    comb: Vec<u8>,
}

fn align16(n: i32) -> i32 {
    (n + 15) & !15
}

impl Synth<'_> {
    /// Note `n` for tick `tick`, `len` samples.
    pub(super) fn note(&mut self, n: usize, tick: usize, len: usize) -> Result<()> {
        let state = self.driver.ticks[tick][n];
        let mut finished = state.finished;
        let mut flags = CONTINUE;
        if state.needs_init {
            flags = INIT;
            let v = &mut self.voices[n];
            v.restart = false;
            v.pos = 0;
            v.frac = 0;
            v.vol = [0, 0];
            v.reverb_vol = state.reverb_vol;
            v.comb_needs_init = true;
            self.driver.note_started(n);
            finished = false;
        }
        let v = &mut self.voices[n];
        let fixed = u32::from(state.rate) * len as u32 * 2 + u32::from(v.frac);
        let to_load = (fixed >> 16) as i32;
        v.frac = fixed as u16;

        let before = if state.synthetic {
            self.wave(&state, n, to_load)?;
            let v = &mut self.voices[n];
            let before = UNCOMPRESSED_NOTE + 2 * v.pos as usize;
            v.pos += to_load;
            before
        } else {
            self.sample(&state, n, tick, to_load, flags, &mut finished)?
        };

        let flags = if state.needs_init { INIT } else { CONTINUE };
        let v = &mut self.voices[n];
        if state.rate == 0 {
            self.rsp.clear(TEMP, 2 * len);
        } else {
            self.rsp.set_buffer(before, TEMP, 2 * len);
            self.rsp.resample(
                flags,
                state.rate,
                &mut v.resample,
                &self.rom.tables.resample,
            );
        }
        if state.book_offset >= 2 && !state.synthetic {
            self.odd(format!("book offset {} on note {n}", state.book_offset));
        }
        if state.gain != 0 {
            self.rsp
                .gain(state.gain.max(0x10), TEMP, 2 * (len + FRAME as usize));
        }
        if let Some(filter) = state.filter {
            let taps = self.driver.filter(filter);
            self.rsp.filter_setup(2 * len, taps);
            self.rsp.filter(flags, TEMP, &mut self.voices[n].filter);
        }
        self.comb(&state, n, len);
        self.envelope(&state, n, len);
        Ok(())
    }

    /// A synthetic wave's samples: its 64 repeated from where it left off
    /// (scaled to a new harmonic's period), or with a book offset, the
    /// game's code read on as noise.
    fn wave(&mut self, state: &SampleState, n: usize, to_load: i32) -> Result<()> {
        let Source::Wave {
            id,
            harmonic,
            noise,
        } = state.source
        else {
            bail!("note {n} is a wave without one");
        };
        let code = &self.rom.tables.noise;
        let code_at = |at: usize, len: usize| -> Vec<u8> {
            (at..at + len)
                .map(|i| code.get(i).copied().unwrap_or(0))
                .collect()
        };
        if state.book_offset != 0 {
            let bytes = align16(2 * to_load) as usize;
            self.rsp
                .load(UNCOMPRESSED_NOTE, &code_at(self.noise, bytes));
            self.noise += 2 * to_load as usize;
            return Ok(());
        }
        let harmonic = usize::from(harmonic);
        if id == 8 {
            let at = usize::from(noise) + harmonic * 2 * WAVE;
            self.rsp.load(UNCOMPRESSED_NOTE, &code_at(at, 2 * WAVE));
        } else {
            let wave = self.rom.tables.wave(usize::from(id), harmonic);
            self.rsp.put_samples(UNCOMPRESSED_NOTE, wave);
        }
        let v = &mut self.voices[n];
        let mut pos = v.pos;
        let cur_prev = usize::from(state.harmonic_cur_prev);
        if cur_prev != 0 {
            pos = pos * PERIODS[cur_prev >> 2] / PERIODS[cur_prev & 3];
        }
        let pos = (pos as u32 % WAVE as u32) as i32;
        let avail = WAVE as i32 - pos;
        if to_load > avail {
            let copies = (to_load - avail + WAVE as i32 - 1) / WAVE as i32;
            self.rsp.duplicate(
                copies as usize,
                UNCOMPRESSED_NOTE,
                UNCOMPRESSED_NOTE + 2 * WAVE,
            );
        }
        self.voices[n].pos = pos;
        Ok(())
    }

    /// A font sample's frames decoded to the samples this tick needs, in
    /// one part or two (every other sample of each, for a pitch past
    /// what one part can resample). Gives where the resampler reads.
    fn sample(
        &mut self,
        state: &SampleState,
        n: usize,
        tick: usize,
        to_load: i32,
        mut flags: u8,
        finished: &mut bool,
    ) -> Result<usize> {
        let Source::Tuned(tuned) = state.source else {
            bail!("note {n} plays a sample without one");
        };
        let sample = self.driver.tuned(tuned)?.sample.clone();
        let (bank, at) = self.rom.sample_bank(&sample)?;
        let small = match sample.codec {
            Codec::Adpcm => false,
            Codec::Small => true,
        };
        let frame_size = sample.codec.frame_bytes() as i32;
        let looped = &sample.looped;
        let loop_end = looped.end as i32;
        let loop_state = looped.state.unwrap_or([0; 16]);
        let parts = if state.two_parts { 2 } else { 1 };
        let mut before = UNCOMPRESSED_NOTE;
        let mut skip = 0;
        let mut temp_len = 0;
        if state.book_offset == 1 {
            self.odd(format!("book offset 1 on note {n}"));
        }
        // The microcode loads the book's bytes: 8 coefficients a row.
        let book = sample.book.order * sample.book.predictors * 8;
        let coefs = sample.book.coefs.get(..book).context("a book cut short")?;
        for part in 0..parts {
            let mut processed = 0;
            let mut s5 = 0;
            let adjusted = match parts {
                2 if to_load & 1 != 0 => (to_load & !1) + 2 * part,
                _ => to_load,
            };
            self.rsp.load_book(coefs);
            while processed != adjusted {
                let v = &mut self.voices[n];
                let mut note_finished = false;
                let mut restart = false;
                let mut s4 = 0;
                let mut ignore = v.pos & 0xF;
                let until_end = loop_end - v.pos;
                let to_process = adjusted - processed;
                if ignore == 0 && !v.restart {
                    ignore = FRAME;
                }
                let mut in_first = FRAME - ignore;
                let (frames, mut to_decode, trailing);
                if to_process < until_end {
                    frames = (to_process - in_first + FRAME - 1) / FRAME;
                    to_decode = frames * FRAME;
                    trailing = in_first + to_decode - to_process;
                } else {
                    to_decode = until_end - in_first;
                    trailing = 0;
                    if to_decode <= 0 {
                        to_decode = 0;
                        in_first = until_end;
                    }
                    frames = (to_decode + FRAME - 1) / FRAME;
                    if looped.count == Some(0) {
                        note_finished = true;
                    } else {
                        restart = true;
                    }
                }
                let aligned = align16(frames * frame_size + FRAME);
                let addr = COMPRESSED - aligned as usize;
                let mut pad = 0;
                if frames != 0 {
                    let index = (v.pos + FRAME - ignore) / FRAME;
                    let start = at + (index * frame_size) as usize;
                    pad = start & 0xF;
                    let data: Vec<u8> = (start - pad..start - pad + aligned as usize)
                        .map(|i| bank.get(i).copied().unwrap_or(0))
                        .collect();
                    self.rsp.load(addr, &data);
                } else {
                    to_decode = 0;
                }
                if v.restart {
                    flags = LOOP;
                    v.restart = false;
                }
                let this = to_decode + in_first - trailing;
                if processed == 0 {
                    skip = 2 * ignore;
                } else {
                    s4 = align16(s5 + 16);
                }
                let out = UNCOMPRESSED_NOTE + s4 as usize;
                self.rsp.set_buffer(addr + pad, out, 2 * to_decode as usize);
                self.rsp.decode(flags, small, &mut v.adpcm, &loop_state);
                if processed != 0 {
                    self.rsp.copy(
                        out + 2 * ignore as usize,
                        UNCOMPRESSED_NOTE + s5 as usize,
                        2 * this as usize,
                    );
                }
                processed += this;
                s5 = match flags {
                    INIT => {
                        skip = 2 * FRAME;
                        2 * (to_decode + FRAME)
                    }
                    LOOP => s5 + 2 * this,
                    _ if s5 != 0 => s5 + 2 * this,
                    _ => 2 * (ignore + this),
                };
                flags = CONTINUE;
                if note_finished {
                    let rest = (2 * (adjusted - processed)).max(0) as usize;
                    self.rsp.clear(UNCOMPRESSED_NOTE + s5 as usize, rest);
                    *finished = true;
                    self.driver.note_finished(n, tick);
                    break;
                }
                let v = &mut self.voices[n];
                if restart {
                    v.restart = true;
                    v.pos = looped.start as i32;
                } else {
                    v.pos += to_process;
                }
            }
            let at = UNCOMPRESSED_NOTE + skip as usize;
            let half = ((adjusted / 2 + 7) & !7) as usize;
            match (parts, part) {
                (1, _) => before = at,
                (_, 0) => {
                    before = TEMP + 2 * FRAME as usize;
                    self.rsp.interl(at, before, half);
                    temp_len = adjusted as usize;
                    if *finished {
                        self.rsp
                            .clear(before + temp_len, adjusted as usize + FRAME as usize);
                    }
                }
                _ => self
                    .rsp
                    .interl(at, TEMP + 2 * FRAME as usize + temp_len, half),
            }
            if *finished {
                break;
            }
        }
        Ok(before)
    }

    /// The comb filter: the tick's samples added to themselves from a
    /// little earlier, carried over from the last tick.
    fn comb(&mut self, state: &SampleState, n: usize, len: usize) {
        let size = usize::from(state.comb_filter_size);
        let v = &mut self.voices[n];
        if size == 0 || state.comb_filter_gain == 0 {
            v.comb_needs_init = true;
            return;
        }
        let bytes = 2 * len;
        self.rsp.copy(TEMP, COMB_TEMP, bytes);
        let at = COMB_TEMP - size;
        if v.comb_needs_init {
            self.rsp.clear(at, size);
            v.comb_needs_init = false;
        } else {
            v.comb.resize(size, 0);
            self.rsp.load(at, &v.comb[..size]);
        }
        v.comb = (0..size)
            .map(|i| self.rsp.byte(TEMP + bytes - size + i))
            .collect();
        self.rsp
            .mix(bytes >> 4, state.comb_filter_gain as i16, COMB_TEMP, at);
        self.rsp.copy(at, TEMP, bytes);
    }

    /// The volume ramps to the tick's targets, then the mix into the dry
    /// and wet channels.
    fn envelope(&mut self, state: &SampleState, n: usize, len: usize) {
        let v = &mut self.voices[n];
        let steps = (len >> 3) as i32;
        let ramp = |target: u16, cur: u16| -> i16 {
            let target = target << 4;
            if target == cur {
                0
            } else {
                ((i32::from(target) - i32::from(cur)) / steps) as i16
            }
        };
        let cur = v.vol;
        let ramps = [
            ramp(state.target_vol_left, cur[0]),
            ramp(state.target_vol_right, cur[1]),
        ];
        let source = v.reverb_vol;
        let base = source & 0x7F;
        let ramp_wet = if source != state.reverb_vol {
            v.reverb_vol = state.reverb_vol;
            ((i32::from(state.reverb_vol & 0x7F) - i32::from(base)) << 9) / steps
        } else {
            0
        } as i16;
        for j in 0..2 {
            v.vol[j] = (i32::from(cur[j]) + i32::from(ramps[j]) * steps) as u16;
        }
        self.rsp.env_setup(base * 2, ramp_wet, ramps[0], ramps[1]);
        self.rsp.env_volume(cur[0], cur[1]);
        let flip = |on: bool, by: i16| if on { by } else { 0 };
        let flips = [
            flip(state.strong_right, -1),
            flip(state.strong_left, -1),
            flip(state.stereo_headset, -4),
            flip(state.headset_pan, -2),
        ];
        self.rsp.env_mix(
            TEMP,
            len,
            source & 0x80 != 0,
            flips,
            [LEFT, RIGHT, WET_LEFT, WET_RIGHT],
        );
    }

    /// Notes `what` once, with the update it first ran in.
    fn odd(&mut self, what: String) {
        note_once(&mut self.odd, &what, self.clock.updates);
    }
}

/// Adds `what` and the update it ran in to `odd`, unless it's there from
/// an earlier one.
fn note_once(odd: &mut Vec<String>, what: &str, update: u64) {
    let what = format!("{what}, update ");
    if !odd.iter().any(|o| o.starts_with(&what)) {
        odd.push(format!("{what}{update}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_odd_note_is_told_of_once() {
        let mut odd = Vec::new();
        for (what, update) in [("note 12", 3), ("note 1", 5), ("note 12", 6)] {
            note_once(&mut odd, what, update);
        }
        assert_eq!(odd, ["note 12, update 3", "note 1, update 5"]);
    }
}
