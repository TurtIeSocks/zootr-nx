//! The game's audio synthesis, run offline: each update, the driver's
//! notes become commands for the audio microcode, run here on a model of
//! the RSP (`rsp.rs`) in the order the game builds them. Out come 32 kHz
//! stereo samples, as the console hands its DAC.
//!
//! Set as the game's first audio spec and stereo output, as the driver
//! is. The console sizes each update's samples by how much its audio
//! interface still holds; offline, updates alternate 528 and 544 samples
//! to keep the game's own frame of 16.7 ms on average.

mod rsp;
mod voice;

use anyhow::{Result, ensure};

use super::driver::{Driver, NOTES, RATE, TICKS};
use super::tables::Reverb;
use super::{Rom, Sequence};
use rsp::Rsp;
use voice::Voice;

// Where the synthesis keeps things in DMEM.
const TEMP: usize = 0x3C0;
const UNCOMPRESSED_NOTE: usize = 0x580;
const WET_SCRATCH: usize = 0x720;
const COMB_TEMP: usize = 0x760;
const COMPRESSED: usize = 0x940;
const LEFT: usize = 0x940;
const RIGHT: usize = 0xAE0;
const WET_LEFT: usize = 0xC80;
const WET_RIGHT: usize = 0xE20;
/// One channel's room, and two's.
const ONE: usize = 0x1A0;
const TWO: usize = 0x340;

/// An update's samples, fewest and most, and a tick's.
const FRAME_LEAST: usize = 528;
const FRAME_MOST: usize = 544;
const TICK: usize = 176;
const TICK_LEAST: usize = 168;
const TICK_MOST: usize = 184;

/// Updates kept after the sequence ends, for its releases and echoes.
const TAIL: u32 = 120;

/// A reverb's ring of past wet samples, a window long.
struct Ring {
    reverb: Reverb,
    left: Vec<i16>,
    right: Vec<i16>,
    next: usize,
    /// Each tick's place in the ring: its start, then the samples there
    /// and the ones wrapped to the ring's start.
    items: [(usize, usize, usize); TICKS],
}

impl Ring {
    fn new(reverb: Reverb) -> Result<Ring> {
        ensure!(
            reverb.downsample == 1
                && reverb.unk_6 == 0
                && reverb.unk_10 == -1
                && reverb.low_pass_left == 0
                && reverb.low_pass_right == 0,
            "a reverb this doesn't model: {reverb:?}"
        );
        let size = usize::from(reverb.window) * 64;
        Ok(Ring {
            reverb,
            left: vec![0; size],
            right: vec![0; size],
            next: 0,
            items: [(0, 0, 0); TICKS],
        })
    }

    /// Where tick `tick`'s `n` samples go.
    fn place(&mut self, n: usize, tick: usize) {
        let start = self.next;
        let size = self.left.len();
        self.items[tick] = if start + n < size {
            self.next += n;
            (start, n, 0)
        } else {
            let wrapped = start + n - size;
            self.next = wrapped;
            (start, n - wrapped, wrapped)
        };
    }
}

pub struct Synth<'r> {
    rom: &'r Rom,
    pub driver: Driver<'r>,
    rsp: Rsp,
    voices: Vec<Voice>,
    rings: Vec<Ring>,
    /// Where wave 8 reads the code next, from the audio thread's update.
    noise: usize,
    clock: Clock,
    pub left: Vec<i16>,
    pub right: Vec<i16>,
    /// What the game does here that this doesn't model, where it ran.
    pub odd: Vec<String>,
}

/// The samples each update makes and how its ticks split them.
#[derive(Default)]
struct Clock {
    updates: u64,
    /// Samples made so far.
    made: usize,
    /// The sample each tick began at.
    starts: Vec<usize>,
}

impl Clock {
    /// The next update's ticks, each its samples.
    fn update(&mut self) -> [usize; TICKS] {
        let mut left = self.frame();
        let mut ticks = [0; TICKS];
        for (tick, i) in (1..=TICKS).rev().enumerate() {
            let n = match left / i {
                _ if i == 1 => left,
                share if share >= TICK_MOST => TICK_MOST,
                share if share <= TICK_LEAST => TICK_LEAST,
                _ => TICK,
            };
            self.starts.push(self.made);
            self.made += n;
            ticks[tick] = n;
            left -= n;
        }
        self.updates += 1;
        ticks
    }

    /// The samples this update makes: whichever keeps the total nearer
    /// the game's frames at 32 kHz.
    fn frame(&self) -> usize {
        let want = (self.updates + 1) * u64::from(RATE) * 100_278 / 6_000_000;
        if want >= self.made as u64 + (FRAME_LEAST + FRAME_MOST) as u64 / 2 {
            FRAME_MOST
        } else {
            FRAME_LEAST
        }
    }
}

/// How long a sequence plays: to its loop's end, or its end and a tail,
/// or the most it's given. In samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    pub samples: usize,
    /// Where it loops back to, and from.
    pub looped: Option<(usize, usize)>,
}

/// What [`play`] runs: a driver and its clock, maybe with the synthesis.
trait Plays<'r> {
    fn update(&mut self) -> Result<()>;
    fn driver(&self) -> &Driver<'r>;
    fn clock(&self) -> &Clock;
}

/// Runs `it` as far as its sequence plays, up to `most` updates.
fn play<'r>(it: &mut impl Plays<'r>, most: u32) -> Result<Length> {
    let mut ended = None;
    while it.clock().updates < u64::from(most) && it.driver().looped.is_none() {
        it.update()?;
        if it.driver().ended() {
            let end = *ended.get_or_insert(it.clock().updates);
            if it.clock().updates >= end + u64::from(TAIL) {
                break;
            }
        }
    }
    let starts = &it.clock().starts;
    let looped =
        (it.driver().looped).map(|(start, end)| (starts[start as usize], starts[end as usize]));
    Ok(Length {
        samples: looped.map_or(it.clock().made, |(_, end)| end),
        looped,
    })
}

/// The driver alone, its clock beside it: a sequence's [`Length`]
/// without its samples.
struct Measure<'r> {
    driver: Driver<'r>,
    clock: Clock,
}

impl<'r> Plays<'r> for Measure<'r> {
    fn update(&mut self) -> Result<()> {
        self.driver.update()?;
        self.clock.update();
        Ok(())
    }

    fn driver(&self) -> &Driver<'r> {
        &self.driver
    }

    fn clock(&self) -> &Clock {
        &self.clock
    }
}

impl<'r> Plays<'r> for Synth<'r> {
    fn update(&mut self) -> Result<()> {
        Synth::update(self)
    }

    fn driver(&self) -> &Driver<'r> {
        &self.driver
    }

    fn clock(&self) -> &Clock {
        &self.clock
    }
}

/// How long `seq` plays, as [`render`] would render it, without the
/// synthesis: what a song list needs.
pub fn measure(rom: &Rom, seq: Sequence, most: u32) -> Result<Length> {
    let mut it = Measure {
        driver: Driver::new(rom, seq)?,
        clock: Clock::default(),
    };
    play(&mut it, most)
}

/// A rendered sequence: its samples and how long it plays.
pub struct Render {
    pub left: Vec<i16>,
    pub right: Vec<i16>,
    pub length: Length,
    pub odd: Vec<String>,
}

/// `seq` rendered to its end and a tail, or to its loop's end, or for
/// `most` updates.
pub fn render(rom: &Rom, seq: Sequence, most: u32) -> Result<Render> {
    let mut synth = Synth::new(rom, seq)?;
    let length = play(&mut synth, most)?;
    synth.left.truncate(length.samples);
    synth.right.truncate(length.samples);
    let mut odd = synth.driver.odd;
    odd.extend(synth.odd);
    Ok(Render {
        left: synth.left,
        right: synth.right,
        length,
        odd,
    })
}

impl<'r> Synth<'r> {
    pub fn new(rom: &'r Rom, seq: Sequence) -> Result<Synth<'r>> {
        let rings = rom
            .tables
            .reverbs
            .iter()
            .map(|r| Ring::new(*r))
            .collect::<Result<_>>()?;
        Ok(Synth {
            rom,
            driver: Driver::new(rom, seq)?,
            rsp: Rsp::default(),
            voices: vec![Voice::default(); NOTES],
            rings,
            noise: 0,
            clock: Clock::default(),
            left: Vec::new(),
            right: Vec::new(),
            odd: Vec::new(),
        })
    }

    /// One update: the driver's ticks, then each tick's samples.
    pub fn update(&mut self) -> Result<()> {
        self.driver.update()?;
        self.noise = (self.driver.random() & 0xFFF0) as usize;
        for (tick, n) in self.clock.update().into_iter().enumerate() {
            for ring in &mut self.rings {
                ring.place(n, tick);
            }
            self.tick(n, tick)?;
        }
        Ok(())
    }

    /// One tick's `n` samples: each reverb's echo, the notes that feed
    /// it, then the notes with none.
    fn tick(&mut self, n: usize, tick: usize) -> Result<()> {
        let states = &self.driver.ticks[tick];
        let reverbs = self.rings.len();
        let on = |r: &dyn Fn(usize) -> bool| -> Vec<usize> {
            (0..NOTES)
                .filter(|&i| states[i].enabled && r(usize::from(states[i].reverb_index)))
                .collect()
        };
        let mut order: Vec<usize> = (0..reverbs).flat_map(|r| on(&|i| i == r)).collect();
        order.extend(on(&|i| i >= reverbs));

        self.rsp.clear(LEFT, TWO);
        let mut next = 0;
        for r in 0..reverbs {
            let reverb = self.rings[r].reverb;
            self.load_ring(r, tick);
            self.rsp.mix(TWO >> 4, reverb.volume as i16, WET_LEFT, LEFT);
            let decay = reverb.decay.wrapping_add(0x8000) as i16;
            self.rsp.mix(TWO >> 4, decay, WET_LEFT, WET_LEFT);
            if reverb.leak_rtl != 0 || reverb.leak_ltr != 0 {
                self.rsp.copy(WET_LEFT, WET_SCRATCH, ONE);
                self.rsp
                    .mix(ONE >> 4, reverb.leak_rtl as i16, WET_RIGHT, WET_LEFT);
                self.rsp
                    .mix(ONE >> 4, reverb.leak_ltr as i16, WET_SCRATCH, WET_RIGHT);
            }
            while let Some(&i) = order.get(next) {
                if usize::from(self.driver.ticks[tick][i].reverb_index) != r {
                    break;
                }
                self.note(i, tick, n)?;
                next += 1;
            }
            self.save_ring(r, tick);
        }
        for &i in &order[next..] {
            self.note(i, tick, n)?;
        }
        self.rsp.interleave(TEMP, LEFT, RIGHT, n);
        let out = self.rsp.samples(TEMP, 2 * n);
        for pair in out.as_chunks::<2>().0 {
            self.left.push(pair[0]);
            self.right.push(pair[1]);
        }
        Ok(())
    }

    /// The ring's samples from a window ago into the wet channels.
    fn load_ring(&mut self, r: usize, tick: usize) {
        let ring = &self.rings[r];
        let (start, a, b) = ring.items[tick];
        for (dmem, buf) in [(WET_LEFT, &ring.left), (WET_RIGHT, &ring.right)] {
            self.rsp.put_samples(dmem, &buf[start..start + a]);
            self.rsp.put_samples(dmem + 2 * a, &buf[..b]);
        }
    }

    /// The wet channels back into the ring, in the same place.
    fn save_ring(&mut self, r: usize, tick: usize) {
        let ring = &mut self.rings[r];
        let (start, a, b) = ring.items[tick];
        for (dmem, buf) in [(WET_LEFT, &mut ring.left), (WET_RIGHT, &mut ring.right)] {
            buf[start..start + a].copy_from_slice(&self.rsp.samples(dmem, a));
            buf[..b].copy_from_slice(&self.rsp.samples(dmem + 2 * a, b));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::driver::tests::{ONE_NOTE, rom_with};
    use super::super::tests::dump_rom;
    use super::*;

    #[test]
    fn a_tick_splits_an_update_as_the_game_does() {
        let rom = rom_with(ONE_NOTE);
        let mut synth = Synth::new(&rom, rom.song(0).unwrap()).unwrap();
        synth.update().unwrap();
        synth.update().unwrap();
        assert_eq!(synth.clock.starts, [0, 176, 352, 528, 704, 888]);
        assert_eq!(synth.left.len(), 528 + 544);
    }

    #[test]
    fn updates_keep_to_the_games_frame() {
        let rom = rom_with(ONE_NOTE);
        let mut synth = Synth::new(&rom, rom.song(0).unwrap()).unwrap();
        for _ in 0..600 {
            synth.update().unwrap();
        }
        // Ten seconds of the game's 16.7 ms frames.
        let want = 600 * 32000 * 100_278 / 6_000_000;
        assert!(synth.left.len().abs_diff(want) < 16, "{}", synth.left.len());
    }

    /// The loudest sample in a render.
    fn loudest(render: &Render) -> u16 {
        render
            .left
            .iter()
            .chain(&render.right)
            .map(|s| s.unsigned_abs())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn a_sample_note_sounds_and_the_render_ends_after_a_tail() {
        // The fake sample is quiet: residuals of a few steps.
        let rom = rom_with(ONE_NOTE);
        let render = render(&rom, rom.song(0).unwrap(), 6000).unwrap();
        assert!(render.odd.is_empty(), "{:?}", render.odd);
        assert_eq!(render.length.looped, None);
        assert!(loudest(&render) > 0);
        assert!(render.left.len() < 6000 * 544, "the render stopped");
    }

    #[test]
    fn a_wave_note_sounds_loud_from_its_first_tick() {
        // The channel's instrument as wave 2, the sine (the fake's first
        // harmonic only), its note an octave down to play that harmonic.
        let mut seq = ONE_NOTE.to_vec();
        seq[15] = 0x82;
        seq[28] = 27;
        let rom = rom_with(&seq);
        let render = render(&rom, rom.song(0).unwrap(), 6000).unwrap();
        assert!(render.odd.is_empty(), "{:?}", render.odd);
        assert!(loudest(&render) > 1000, "{}", loudest(&render));
        // Its envelope rises over two ticks, then holds.
        assert_eq!(render.left[0], 0);
    }

    /// Every vanilla sequence renders a minute without anything this
    /// doesn't model, and every one the game doesn't steer makes sound.
    #[test]
    fn every_vanilla_sequence_renders() {
        let Some(rom) = dump_rom() else {
            return;
        };
        let (effects, nature, field, last) = (0, 1, 2, rom.sequences() - 1);
        for seq in 0..rom.sequences() {
            let song = rom.song(seq).unwrap();
            let render = render(&rom, song.clone(), 60 * 60)
                .unwrap_or_else(|e| panic!("sequence {seq}: {e:#}"));
            assert!(render.odd.is_empty(), "sequence {seq}: {:?}", render.odd);
            let measured = measure(&rom, song, 60 * 60).unwrap();
            assert_eq!(measured, render.length, "sequence {seq}");
            assert_eq!(render.left.len(), render.length.samples, "sequence {seq}");
            let loud = render
                .left
                .iter()
                .chain(&render.right)
                .any(|s| s.unsigned_abs() > 256);
            let steered = [effects, nature, field, last].contains(&seq);
            assert!(loud || steered, "sequence {seq} is silent");
        }
    }
}
