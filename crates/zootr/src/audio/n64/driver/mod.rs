//! The game's audio driver, run offline: its sequence players read their
//! scripts tick by tick, allocate notes and steer each note's sample,
//! pitch, volume and pan. Each update (one video frame) runs `TICKS`
//! ticks and leaves every note's state for each tick in `ticks`, which the
//! synthesis turns into sound.
//!
//! The driver keeps the game's own order of work and its number types
//! throughout (`u8` that wrap, `f32` math, integer division), so the same
//! sequence gives the same notes. Its pointers become indexes: a layer, a
//! note, a channel (player and index), an offset into a sequence's data.
//!
//! Set as the game's first audio spec on an NTSC console: 32 kHz, 24
//! notes, 4 sequence players, stereo. The game's randomness reads the
//! CPU's clock; here it is a fixed stream, so a render repeats.

mod channel;
mod effects;
mod layer;
mod note;
mod player;
mod script;

use anyhow::{Context, Result};

use super::{Font, Rom, Sequence, Tables, Tuned};
use note::Note;
use player::Player;

pub use note::{Filter, SampleState, Source};

/// Notes playing at once, sequence players, and the layers they share.
pub const NOTES: usize = 24;
const PLAYERS: usize = 4;
const LAYERS: usize = 64;
const CHANNELS: usize = 16;

/// Ticks in an update: (the samples a frame wants + 16) / 208, plus one.
pub const TICKS: usize = 3;

/// The output's rate, and the rate the console's DAC really plays it at:
/// its video clock over the divider that comes nearest 32 kHz.
pub const RATE: u32 = 32000;
pub const DAC_RATE: u16 = 32006;

/// An NTSC frame lasts this many milliseconds over 1000 / 60.
const REFRESH_DEVIATION: f32 = 1.00278;
const REFRESH_RATE: i32 = 60;

/// The ticks a sequence counts a beat in.
const TICKS_PER_BEAT: u16 = 48;

/// A layer, a channel, a sequence player: indexes into the driver.
type LayerId = usize;
type ChannelId = (usize, usize);

/// The note lists a pool keeps, in the game's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Disabled,
    Decaying,
    Releasing,
    Active,
}

const KINDS: [Kind; 4] = [
    Kind::Disabled,
    Kind::Decaying,
    Kind::Releasing,
    Kind::Active,
];

/// A pool of notes: the driver's free one, a player's or a channel's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PoolId {
    Free,
    Player(usize),
    Channel(ChannelId),
}

/// A pool's four lists, front first.
#[derive(Clone, Debug, Default)]
struct Pool {
    lists: [Vec<usize>; 4],
}

/// Where an envelope's points are read from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Env {
    #[default]
    Default,
    /// In a player's sequence data, at an offset.
    Seq {
        player: usize,
        at: usize,
    },
    Inst {
        font: u8,
        inst: u8,
    },
    Drum {
        font: u8,
        drum: u8,
    },
}

/// An instrument's three samples, split by note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Low,
    Normal,
    High,
}

/// A sample and its tuning, as a font holds them. Two refer to the same
/// one when they're equal, as the game compares the pointers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TunedRef {
    Inst { font: u8, inst: u8, range: Range },
    Drum { font: u8, drum: u8 },
    Effect { font: u8, id: u16 },
}

/// An instrument in a font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InstRef {
    font: u8,
    inst: u8,
}

/// Settings a note's envelope starts from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct AdsrSettings {
    decay_index: u8,
    sustain: u8,
    envelope: Env,
}

pub struct Driver<'r> {
    rom: &'r Rom,
    tables: &'r Tables,
    /// Each font by its real index, once a sequence has loaded it.
    fonts: Vec<Option<Font>>,
    players: Vec<Player>,
    layers: Vec<layer::Layer>,
    /// Free layers: freed to the back, taken from the back.
    free_layers: Vec<LayerId>,
    notes: Vec<Note>,
    free: Pool,
    /// Each tick's state for every note, as the synthesis reads them.
    pub ticks: [[SampleState; NOTES]; TICKS],
    /// The tick being run, its row in `ticks`.
    tick: usize,
    max_tempo: i16,
    /// Turns a sample's length into a layer's delay in ticks.
    unk_2870: f32,
    decay_table: [f32; 256],
    random: u32,
    next_random: u32,
    updates: u32,
    /// Opcodes the game skips without reading their arguments, where
    /// they ran: a vanilla sequence runs none.
    pub odd: Vec<String>,
    /// The two slow loads, and the one the next takes.
    slow: [player::SlowLoad; 2],
    slow_pos: usize,
    /// Where the first player's script first jumped back: (the tick the
    /// target first ran in, the jump's tick), counting `TICKS` an update.
    pub looped: Option<(u32, u32)>,
}

impl<'r> Driver<'r> {
    /// A driver with `seq` playing on the first player.
    pub fn new(rom: &'r Rom, seq: Sequence) -> Result<Driver<'r>> {
        let max_tempo = max_tempo_ntsc();
        let unk_2870 =
            REFRESH_RATE as f32 * TICKS as f32 / f32::from(DAC_RATE) / f32::from(max_tempo);
        let mut driver = Driver {
            rom,
            tables: &rom.tables,
            fonts: vec![None; rom.fonts()],
            players: (0..PLAYERS).map(Player::new).collect(),
            layers: (0..LAYERS).map(|_| layer::Layer::default()).collect(),
            free_layers: Vec::new(),
            notes: (0..NOTES).map(|_| Note::default()).collect(),
            free: Pool::default(),
            ticks: Default::default(),
            tick: 0,
            max_tempo,
            unk_2870,
            decay_table: decay_table(),
            random: 0,
            next_random: 0x1234_5678,
            updates: 0,
            odd: Vec::new(),
            slow: Default::default(),
            slow_pos: 0,
            looped: None,
        };
        driver.free_layers.extend(0..LAYERS);
        for n in 0..NOTES {
            driver.push_back(PoolId::Free, Kind::Disabled, n);
        }
        for p in 0..PLAYERS {
            driver.init_player(p);
        }
        driver.start(0, seq)?;
        Ok(driver)
    }

    /// One update: every tick's sequences and notes.
    pub fn update(&mut self) -> Result<()> {
        self.random = self
            .random
            .wrapping_add(self.updates)
            .wrapping_mul(0x0019_660D)
            .wrapping_add(0x3C6E_F35F);
        self.process_slow_loads();
        for i in (1..=TICKS).rev() {
            self.process_sequences(i - 1)?;
            self.push_states(TICKS - i);
        }
        self.updates += 1;
        Ok(())
    }

    /// Updates run so far.
    pub fn updates(&self) -> u32 {
        self.updates
    }

    /// Whether the first player has stopped.
    pub fn ended(&self) -> bool {
        !self.players[0].enabled
    }

    /// The tick's sequences, then its notes.
    fn process_sequences(&mut self, arg: usize) -> Result<()> {
        self.tick = TICKS - arg - 1;
        for p in 0..PLAYERS {
            if self.players[p].enabled {
                self.process_player(p)?;
                self.player_sound(p);
            }
        }
        self.process_notes()?;
        Ok(())
    }

    /// After each tick: a note still on is no longer new, and a note off
    /// is off in the tick's states.
    fn push_states(&mut self, tick: usize) {
        for i in 0..NOTES {
            let note = &mut self.notes[i].sample;
            if note.enabled {
                note.needs_init = false;
            } else {
                self.ticks[tick][i].enabled = false;
            }
            note.harmonic_cur_prev = 0;
        }
    }

    /// The game's per-update random value.
    pub(crate) fn random(&self) -> u32 {
        self.random
    }

    /// The synthesis started note `n` afresh.
    pub(crate) fn note_started(&mut self, n: usize) {
        self.notes[n].sample.finished = false;
    }

    /// The synthesis played note `n`'s sample to its end in `tick`: the
    /// note is finished, and off for the update's later ticks unless one
    /// starts it again.
    pub(crate) fn note_finished(&mut self, n: usize, tick: usize) {
        self.notes[n].sample.finished = true;
        for later in &mut self.ticks[tick + 1..] {
            if later[n].needs_init {
                break;
            }
            later[n].enabled = false;
        }
    }

    /// A fresh random number.
    fn next_random(&mut self) -> u32 {
        let count = self.updates.wrapping_mul(0x9E37_79B9);
        self.next_random = count
            .wrapping_add(0x0123_4567)
            .wrapping_mul(self.next_random.wrapping_add(self.updates));
        self.next_random = self.next_random.wrapping_add(self.random);
        self.next_random
    }

    // The note lists (`AudioListItem`): a note sits in one list at most,
    // and remembers the pool it last joined.

    fn list(&mut self, pool: PoolId, kind: Kind) -> &mut Vec<usize> {
        let pool = match pool {
            PoolId::Free => &mut self.free,
            PoolId::Player(p) => &mut self.players[p].pool,
            PoolId::Channel((p, c)) => &mut self.players[p].channels[c].pool,
        };
        &mut pool.lists[kind as usize]
    }

    fn push_back(&mut self, pool: PoolId, kind: Kind, n: usize) {
        if self.notes[n].list.is_none() {
            self.list(pool, kind).push(n);
            self.notes[n].list = Some((pool, kind));
            self.notes[n].pool = pool;
        }
    }

    fn push_front(&mut self, pool: PoolId, kind: Kind, n: usize) {
        if self.notes[n].list.is_none() {
            self.list(pool, kind).insert(0, n);
            self.notes[n].list = Some((pool, kind));
            self.notes[n].pool = pool;
        }
    }

    fn remove(&mut self, n: usize) {
        if let Some((pool, kind)) = self.notes[n].list.take() {
            self.list(pool, kind).retain(|&m| m != n);
        }
    }

    fn pop_back(&mut self, pool: PoolId, kind: Kind) -> Option<usize> {
        let n = self.list(pool, kind).pop()?;
        self.notes[n].list = None;
        Some(n)
    }

    // The fonts.

    /// Font `id` as loaded, or none when it isn't. An alias reads the
    /// font it stands for, as the game loads it.
    fn font(&self, id: u8) -> Option<&Font> {
        let real = self.rom.real_font(usize::from(id)).ok()?;
        self.fonts.get(real)?.as_ref()
    }

    fn load_font(&mut self, id: u8) -> Result<()> {
        let real = self.rom.real_font(usize::from(id))?;
        if self.fonts[real].is_none() {
            self.fonts[real] = Some(self.rom.font(real)?);
        }
        Ok(())
    }

    pub(crate) fn tuned(&self, tuned: TunedRef) -> Result<&Tuned> {
        let missing = || format!("{tuned:?}, which its font doesn't hold");
        let tuned = match tuned {
            TunedRef::Inst { font, inst, range } => {
                let inst = self
                    .font(font)
                    .and_then(|f| f.instruments.get(usize::from(inst))?.as_ref())
                    .with_context(missing)?;
                match range {
                    Range::Low => inst.low.as_ref(),
                    Range::Normal => Some(&inst.normal),
                    Range::High => inst.high.as_ref(),
                }
            }
            TunedRef::Drum { font, drum } => self
                .font(font)
                .and_then(|f| f.drums.get(usize::from(drum))?.as_ref())
                .map(|d| &d.tuned),
            TunedRef::Effect { font, id } => self
                .font(font)
                .and_then(|f| f.effects.get(usize::from(id))?.as_ref()),
        };
        tuned.with_context(missing)
    }

    /// Point `i` of an envelope: past its end reads as a stop.
    fn envelope_point(&self, env: Env, i: u8) -> (i16, i16) {
        let i = usize::from(i);
        let points =
            |e: Option<&super::Envelope>| e.and_then(|e| e.0.get(i).copied()).unwrap_or((0, 0));
        match env {
            Env::Default => self.tables.envelope.get(i).copied().unwrap_or((0, 0)),
            Env::Seq { player, at } => {
                let data = &self.players[player].data;
                let half = |o: usize| {
                    data.get(o..o + 2)
                        .map_or(0, |b| i16::from_be_bytes([b[0], b[1]]))
                };
                (half(at + 4 * i), half(at + 4 * i + 2))
            }
            Env::Inst { font, inst } => points(
                self.font(font)
                    .and_then(|f| f.instruments.get(usize::from(inst))?.as_ref())
                    .map(|i| &i.envelope),
            ),
            Env::Drum { font, drum } => points(
                self.font(font)
                    .and_then(|f| f.drums.get(usize::from(drum))?.as_ref())
                    .map(|d| &d.envelope),
            ),
        }
    }
}

/// The most ticks a sequence may run a minute, NTSC's: the ticks an
/// update times a minute's milliseconds in beats, over an update's.
fn max_tempo_ntsc() -> i16 {
    let factors = 1000.0 * REFRESH_DEVIATION / REFRESH_RATE as f32;
    let ticks = f32::from(TICKS as i16) * (60 * 1000 * i32::from(TICKS_PER_BEAT)) as f32;
    (ticks / f32::from(TICKS_PER_BEAT) / factors) as u32 as i16
}

/// The release rates by index.
fn decay_table() -> [f32; 256] {
    let inv_scaled = (1.0f32 / 256.0) / TICKS as f32;
    let rate = |scale_inv: f32| (256.0 * inv_scaled) / scale_inv;
    let mut table = [0.0; 256];
    table[255] = rate(0.25);
    table[254] = rate(0.33);
    table[253] = rate(0.5);
    table[252] = rate(0.66);
    table[251] = rate(0.75);
    for (i, rate_at) in table.iter_mut().enumerate().take(251).skip(1) {
        let scale_inv = match i {
            128.. => 251 - i,
            16.. => 4 * (143 - i),
            _ => 60 * (23 - i),
        };
        *rate_at = rate(scale_inv as f32);
    }
    table
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::{FAKE, dump_rom, fake_rom};
    use super::*;

    /// The fake ROM with `seq` as its first sequence.
    /// The fake ROM with `seq` as its first sequence.
    pub(crate) fn rom_with(seq: &[u8]) -> Rom {
        let mut rom = Rom::of(&FAKE, &fake_rom()).unwrap();
        rom.seqs_file = seq.to_vec();
        rom.seqs[0] = super::super::Entry {
            at: 0,
            size: seq.len() as u32,
            data: [0; 3],
        };
        rom
    }

    /// Runs `updates` updates, or until the sequence ends.
    fn run(driver: &mut Driver, updates: u32) {
        while driver.updates() < updates && !driver.ended() {
            driver.update().unwrap();
        }
    }

    #[rustfmt::skip]
    pub(crate) const ONE_NOTE: &[u8] = &[
        0xDB, 0x7F,             // the player's volume, full
        0xDD, 0x78,             // 120 beats a minute
        0xD7, 0x00, 0x01,       // channel 0 takes the player's font
        0x90, 0x00, 0x0E,       // channel 0 starts at 0x0E
        0xFD, 0x60,             // wait 96 ticks
        0xFF, 0x00,             // end
        0xC1, 0x00,             // channel: instrument 0
        0xDF, 0x7F,             // its volume, full
        0x88, 0x00, 0x1A,       // layer 0 starts at 0x1A
        0xFD, 0x60,             // wait 96 ticks
        0xFF, 0x00, 0x00,       // end
        0xC1, 0x7F,             // layer: short notes at full velocity
        0x27, 0x18,             // note 39 for 24 ticks
        0xFF,                   // end
    ];

    #[test]
    fn a_note_plays_its_instrument_at_its_pitch_then_the_sequence_ends() {
        let rom = rom_with(ONE_NOTE);
        let mut driver = Driver::new(&rom, rom.song(0).unwrap()).unwrap();
        let mut heard = None;
        while heard.is_none() && driver.updates() < 20 {
            driver.update().unwrap();
            heard = driver.ticks.iter().flatten().find(|s| s.enabled).copied();
        }
        let state = heard.expect("a note within 20 updates");
        let tuned = TunedRef::Inst {
            font: 0,
            inst: 0,
            range: Range::Normal,
        };
        assert_eq!(state.source, Source::Tuned(tuned));
        // Note 39 is the fake pitch table's 1.0, times the sample's 0.5.
        assert_eq!(state.rate, 0x4000);
        assert!(state.needs_init);
        run(&mut driver, 1000);
        assert!(driver.ended(), "the player ends at its last opcode");
        assert!(driver.odd.is_empty(), "{:?}", driver.odd);
        assert_eq!(driver.looped, None);
    }

    #[test]
    fn the_first_jump_back_marks_the_loop() {
        #[rustfmt::skip]
        let seq = [
            0xDD, 0x78,         // 120 beats a minute
            0xFD, 0x30,         // wait 48 ticks
            0xFB, 0x00, 0x02,   // back to the wait
        ];
        let rom = rom_with(&seq);
        let mut driver = Driver::new(&rom, rom.song(0).unwrap()).unwrap();
        run(&mut driver, 200);
        assert!(!driver.ended());
        let (start, end) = driver.looped.expect("a loop");
        // 48 ticks at 5760 of 10770 a tick is 90 ticks.
        assert!(start < 3, "{start}");
        assert!((88..=92).contains(&(end - start)), "{start} to {end}");
    }

    #[test]
    fn an_opcode_the_game_skips_is_noted() {
        let rom = rom_with(&[0xC0, 0xFF]);
        let mut driver = Driver::new(&rom, rom.song(0).unwrap()).unwrap();
        run(&mut driver, 10);
        assert!(driver.ended());
        assert_eq!(driver.odd, ["player opcode 0xc0 at 0x0"]);
    }

    /// Ten minutes of each, or to its end or its loop. The game steers a
    /// few through their ports: the sound effects', the nature sounds',
    /// Hyrule Field's and the last one's. Every other one plays notes and
    /// ends or loops, and every one but the effects' and Hyrule Field's
    /// stops on its own.
    #[test]
    fn every_vanilla_sequence_plays_to_its_end_or_its_loop() {
        let Some(rom) = dump_rom() else {
            return;
        };
        let (effects, nature, field, last) = (0, 1, 2, rom.sequences() - 1);
        for seq in 0..rom.sequences() {
            let mut driver = Driver::new(&rom, rom.song(seq).unwrap()).unwrap();
            let mut inits = 0;
            while driver.updates() < 60 * 600 && !driver.ended() && driver.looped.is_none() {
                driver.update().unwrap_or_else(|e| {
                    panic!("sequence {seq}, update {}: {e:#}", driver.updates())
                });
                inits += driver
                    .ticks
                    .iter()
                    .flatten()
                    .filter(|s| s.needs_init)
                    .count();
            }
            assert!(driver.odd.is_empty(), "sequence {seq}: {:?}", driver.odd);
            let steered = [effects, nature, field, last].contains(&seq);
            assert!(inits > 0 || steered, "sequence {seq} played no note");
            let done = driver.ended() || driver.looped.is_some();
            assert_eq!(done, ![effects, field].contains(&seq), "sequence {seq}");
        }
    }
}
