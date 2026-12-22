//! The notes: twenty-four voices the layers take turns on. Each tick a
//! note's envelope, vibrato and slide move, and its state for the
//! synthesis is set from its layer, or from what it kept when its layer
//! let go (`playback.c`).

use anyhow::{Context, Result, bail};

use super::effects::{Adsr, AdsrState, Portamento, Vibrato};
use super::player::{MUTE_3, MUTE_STOP_NOTES};
use super::{Driver, Kind, LayerId, NOTES, PoolId, TICKS, TunedRef};

/// What a note plays: a font's sample, or a synthetic wave at one of its
/// four harmonics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    None,
    Tuned(TunedRef),
    /// Wave 8 is the game's code read as samples: `noise` is where in it,
    /// past the audio thread's update, fixed when the note took the wave.
    Wave {
        id: u8,
        harmonic: u8,
        noise: u16,
    },
}

/// Where a note's filter taps are read when it's synthesized: a channel's
/// in its sequence, or the copy a note kept when its layer let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Seq { player: usize, at: usize },
    Note(usize),
}

/// A note's state for one tick, as the synthesis reads it
/// (`NoteSampleState`).
#[derive(Clone, Copy, Debug, Default)]
pub struct SampleState {
    pub enabled: bool,
    pub needs_init: bool,
    pub finished: bool,
    pub strong_right: bool,
    pub strong_left: bool,
    pub stereo_headset: bool,
    pub headset_pan: bool,
    pub reverb_index: u8,
    pub book_offset: u8,
    pub synthetic: bool,
    pub two_parts: bool,
    pub gain: u8,
    pub reverb_vol: u8,
    /// Bits 3-2 the wave's harmonic now, bits 1-0 the one before.
    pub harmonic_cur_prev: u8,
    pub comb_filter_size: u8,
    pub target_vol_left: u16,
    pub target_vol_right: u16,
    /// The sample's step per output sample, 1.15 fixed point.
    pub rate: u16,
    pub comb_filter_gain: u16,
    pub source: Source,
    pub filter: Option<Filter>,
}

/// What a note keeps of its layer and channel once the layer lets go
/// (`NoteAttributes`).
#[derive(Clone, Copy, Debug, Default)]
struct Attrs {
    reverb: u8,
    gain: u8,
    pan: u8,
    stereo: u8,
    comb_filter_size: u8,
    comb_filter_gain: u16,
    freq_scale: f32,
    velocity: f32,
    filter: Option<Filter>,
    filter_buf: [i16; 8],
}

/// The tick's inputs to a note's sample state
/// (`NoteSampleStateAttributes`).
struct Inputs {
    reverb_vol: u8,
    gain: u8,
    pan: u8,
    stereo: u8,
    frequency: f32,
    velocity: f32,
    filter: Option<Filter>,
    comb_filter_size: u8,
    comb_filter_gain: u16,
}

#[derive(Clone, Debug)]
pub struct Note {
    /// The list it sits in, if any, and the pool it last joined.
    pub list: Option<(PoolId, Kind)>,
    pub pool: PoolId,
    pub sample: SampleState,
    priority: u8,
    harmonic: u8,
    /// 0 playing for its layer, 1 decaying, 2 releasing.
    unk_04: u8,
    stereo_headset: bool,
    portamento_freq_scale: f32,
    vibrato_freq_scale: f32,
    prev_parent: Option<LayerId>,
    pub parent: Option<LayerId>,
    pub wanted_parent: Option<LayerId>,
    attrs: Attrs,
    adsr: Adsr,
    portamento: Portamento,
    vibrato: Vibrato,
}

impl Default for Note {
    fn default() -> Note {
        Note {
            list: None,
            pool: PoolId::Free,
            sample: SampleState::default(),
            priority: 0,
            harmonic: 0,
            unk_04: 0,
            stereo_headset: false,
            portamento_freq_scale: 0.0,
            vibrato_freq_scale: 0.0,
            prev_parent: None,
            parent: None,
            wanted_parent: None,
            attrs: Attrs::default(),
            adsr: Adsr::default(),
            portamento: Portamento::default(),
            vibrato: Vibrato::default(),
        }
    }
}

/// A released note's fade: gone in one update.
const RELEASE_VEL: f32 = 1.0 / TICKS as f32;

/// Ratios above these take the synthesis two passes.
const ONE_PASS: f32 = 2.0;
const MOST: f32 = 1.99998;

impl Driver<'_> {
    /// Each note's tick: hand-offs, its envelope and effects, then its
    /// state for the synthesis.
    pub(super) fn process_notes(&mut self) -> Result<()> {
        for i in 0..NOTES {
            let note = &self.notes[i];
            if let Some(l) = note.parent {
                let layer = &self.layers[l];
                let (p, c) = layer.channel.context("a layer with no channel")?;
                let player = &self.players[p];
                let let_go = layer.note != Some(i) && note.unk_04 == 0;
                let stopped = !layer.enabled && note.unk_04 == 0 && note.priority >= 1;
                let muted = player.muted && player.channels[c].mute_behavior & MUTE_STOP_NOTES != 0;
                if let_go {
                    let note = &mut self.notes[i];
                    note.adsr.release = true;
                    note.adsr.fade_out_vel = RELEASE_VEL;
                    note.priority = 1;
                    note.unk_04 = 2;
                } else if stopped || muted {
                    self.layer_note_release(l);
                    self.remove(i);
                    let pool = self.notes[i].pool;
                    self.push_front(pool, Kind::Decaying, i);
                    let note = &mut self.notes[i];
                    note.priority = 1;
                    note.unk_04 = 2;
                }
            } else if note.unk_04 == 0 && note.priority >= 1 {
                continue;
            }
            if self.notes[i].priority != 0 {
                self.note_tick(i)?;
            }
        }
        Ok(())
    }

    /// A playing note's tick. False when it's freed instead.
    fn note_tick(&mut self, i: usize) -> Result<bool> {
        let note = &self.notes[i];
        let idle = note.adsr.state == AdsrState::Disabled;
        if note.unk_04 >= 1 || note.sample.finished {
            if idle || note.sample.finished {
                match note.wanted_parent {
                    Some(w) => {
                        self.note_disable(i);
                        self.note_init_for_layer(i, w)?;
                        self.note_effects_init(i);
                        self.remove(i);
                        let pool = self.notes[i].pool;
                        self.push_back(pool, Kind::Active, i);
                        self.notes[i].wanted_parent = None;
                    }
                    None => {
                        self.note_free(i);
                        return Ok(false);
                    }
                }
            }
        } else if idle {
            self.note_free(i);
            return Ok(false);
        }

        let mut adsr = self.notes[i].adsr;
        let scale = self.adsr_update(&mut adsr)?;
        self.notes[i].adsr = adsr;
        self.note_effects_update(i);

        let note = &self.notes[i];
        let (mut inputs, book_offset) = if note.unk_04 == 1 || note.unk_04 == 2 {
            let a = &note.attrs;
            let inputs = Inputs {
                frequency: a.freq_scale,
                velocity: a.velocity,
                pan: a.pan,
                reverb_vol: a.reverb,
                stereo: a.stereo,
                gain: a.gain,
                filter: a.filter,
                comb_filter_size: a.comb_filter_size,
                comb_filter_gain: a.comb_filter_gain,
            };
            (inputs, note.sample.book_offset)
        } else {
            let layer = &self.layers[note.parent.context("a playing note with no layer")?];
            let id = layer.channel.context("a layer with no channel")?;
            let c = self.channel_ref(id);
            let mut inputs = Inputs {
                frequency: layer.note_freq_scale,
                velocity: layer.note_velocity,
                pan: layer.note_pan,
                stereo: if layer.stereo == 0 {
                    c.stereo
                } else {
                    layer.stereo
                },
                reverb_vol: c.target_reverb_vol,
                gain: c.gain,
                filter: c.filter.map(|at| Filter::Seq { player: id.0, at }),
                comb_filter_size: c.comb_filter_size,
                comb_filter_gain: c.comb_filter_gain,
            };
            if self.players[id.0].muted && c.mute_behavior & MUTE_3 != 0 {
                inputs.frequency = 0.0;
                inputs.velocity = 0.0;
            }
            (inputs, c.book_offset & 7)
        };
        inputs.frequency *= note.vibrato_freq_scale * note.portamento_freq_scale;
        inputs.velocity *= scale;
        self.init_sample_state(i, &inputs);
        self.notes[i].sample.book_offset = book_offset;
        Ok(true)
    }

    /// Disables a note and puts it back in its pool's free list.
    fn note_free(&mut self, i: usize) {
        if let Some(l) = self.notes[i].parent {
            self.layers[l].bit1 = true;
        }
        self.note_disable(i);
        self.remove(i);
        let pool = self.notes[i].pool;
        self.push_back(pool, Kind::Disabled, i);
    }

    /// The note's state for the synthesis this tick, its pan and volume
    /// as the stereo output mode sets them.
    fn init_sample_state(&mut self, i: usize, inputs: &Inputs) {
        let note = &self.notes[i];
        let mut s = note.sample;
        set_rate(&mut s, inputs.frequency);
        let pan = usize::from(inputs.pan & 0x7F);
        let stereo = inputs.stereo;
        let (strong_right, strong_left) = (stereo & 8 != 0, stereo & 4 != 0);
        s.strong_right = false;
        s.strong_left = false;
        s.stereo_headset = stereo & 2 != 0;
        s.headset_pan = stereo & 1 != 0;
        let t = self.tables;
        let (left, right) = if note.stereo_headset {
            let (left, right) = (pan < 0x20, pan > 0x60);
            s.strong_right = right;
            s.strong_left = left;
            match stereo >> 4 & 3 {
                1 => (s.strong_right, s.strong_left) = (strong_right, strong_left),
                2 => (s.strong_right, s.strong_left) = (strong_right | right, strong_left | left),
                3 => (s.strong_right, s.strong_left) = (strong_right ^ right, strong_left ^ left),
                _ => {}
            }
            (t.pan_stereo[pan], t.pan_stereo[0x7F - pan])
        } else {
            s.strong_right = strong_right;
            s.strong_left = strong_left;
            (t.pan_default[pan], t.pan_default[0x7F - pan])
        };
        let vel = inputs.velocity.clamp(0.0, 1.0);
        s.target_vol_left = ((vel * left) * (4096.0 - 0.001)) as i32 as u16;
        s.target_vol_right = ((vel * right) * (4096.0 - 0.001)) as i32 as u16;
        s.gain = inputs.gain;
        s.filter = inputs.filter;
        s.comb_filter_size = inputs.comb_filter_size;
        s.comb_filter_gain = inputs.comb_filter_gain;
        s.reverb_vol = inputs.reverb_vol;
        self.ticks[self.tick][i] = s;
    }

    /// A note starting its layer's sample.
    fn note_init(&mut self, i: usize) -> Result<()> {
        let l = self.notes[i]
            .parent
            .context("a note started with no layer")?;
        let layer = &self.layers[l];
        let envelope = if layer.adsr.decay_index == 0 {
            let id = layer.channel.context("a layer with no channel")?;
            self.channel_ref(id).adsr.envelope
        } else {
            layer.adsr.envelope
        };
        let note = &mut self.notes[i];
        note.adsr.init(envelope);
        note.unk_04 = 0;
        note.adsr.state = AdsrState::Initial;
        note.sample = SampleState {
            enabled: true,
            needs_init: true,
            ..SampleState::default()
        };
        Ok(())
    }

    /// Stops a note.
    fn note_disable(&mut self, i: usize) {
        let note = &mut self.notes[i];
        note.sample.needs_init = false;
        note.priority = 0;
        note.sample.enabled = false;
        note.unk_04 = 0;
        note.sample.finished = false;
        note.parent = None;
        note.prev_parent = None;
        note.adsr.state = AdsrState::Disabled;
        note.adsr.current = 0.0;
    }

    /// Gives a note to a layer.
    fn note_init_for_layer(&mut self, i: usize, l: LayerId) -> Result<()> {
        let id = self.layers[l].channel.context("a layer with no channel")?;
        let c = self.channel_ref(id);
        let (priority, chan_wave, headset, reverb) = (
            c.note_priority,
            c.inst_or_wave,
            c.stereo_headset,
            c.reverb_index,
        );
        let note = &mut self.notes[i];
        note.prev_parent = None;
        note.parent = Some(l);
        note.priority = priority;
        let layer = &mut self.layers[l];
        layer.needs_init = true;
        layer.bit3 = true;
        layer.note = Some(i);
        layer.note_velocity = 0.0;
        self.note_init(i)?;
        let layer = &self.layers[l];
        let mut inst = i16::from(layer.inst_or_wave);
        if inst == 0xFF {
            inst = chan_wave;
        }
        let synthetic = (0x80..0xC0).contains(&inst);
        let tuned = layer.tuned;
        let note = &mut self.notes[i];
        note.sample.source = tuned.map_or(Source::None, Source::Tuned);
        note.sample.synthetic = synthetic;
        if synthetic {
            self.build_wave(i, l, inst)?;
        }
        let note = &mut self.notes[i];
        note.stereo_headset = headset;
        note.sample.reverb_index = reverb & 3;
        Ok(())
    }

    /// The vibrato and slide a note starts with.
    pub(super) fn note_effects_init(&mut self, i: usize) {
        self.note_vibrato_init(i);
        self.note_portamento_init(i);
    }

    pub(super) fn note_vibrato_init(&mut self, i: usize) {
        let Some(channel) = self.notes[i].parent.and_then(|l| self.layers[l].channel) else {
            return;
        };
        let mut vib = self.notes[i].vibrato;
        self.vibrato_init(&mut vib, channel);
        let note = &mut self.notes[i];
        note.vibrato_freq_scale = 1.0;
        note.vibrato = vib;
    }

    pub(super) fn note_portamento_init(&mut self, i: usize) {
        if let Some(l) = self.notes[i].parent {
            let portamento = self.layers[l].portamento;
            let note = &mut self.notes[i];
            note.portamento_freq_scale = 1.0;
            note.portamento = portamento;
        }
    }

    /// One tick of a note's vibrato and slide.
    fn note_effects_update(&mut self, i: usize) {
        let note = &self.notes[i];
        let (mut portamento, mut vibrato) = (note.portamento, note.vibrato);
        if portamento.mode != 0 {
            self.notes[i].portamento_freq_scale = self.portamento_scale(&mut portamento);
            self.notes[i].portamento = portamento;
        }
        if vibrato.active {
            self.notes[i].vibrato_freq_scale = self.vibrato_scale(&mut vibrato);
            self.notes[i].vibrato = vibrato;
        }
    }

    /// Picks the harmonic a wave plays at for the layer's pitch, and
    /// scales the pitch to it.
    fn build_wave(&mut self, i: usize, l: LayerId, wave: i16) -> Result<u8> {
        let wave = wave.max(0x80);
        let layer = &mut self.layers[l];
        let mut freq = layer.freq_scale;
        if layer.portamento.mode != 0 && layer.portamento.extent > 0.0 {
            freq *= layer.portamento.extent + 1.0;
        }
        // The game's last two ratios add a double to a float.
        let (harmonic, ratio): (u8, f32) = if freq < 0.99999 {
            (0, 1.0465)
        } else if freq < 1.99999 {
            (1, 1.0465 / 2.0)
        } else if freq < 3.99999 {
            (2, (f64::from(1.0465f32 / 4.0) + 1.005e-3) as f32)
        } else {
            (3, (f64::from(1.0465f32 / 8.0) - 2.5e-6) as f32)
        };
        layer.freq_scale *= ratio;
        let id = wave - 0x80;
        if id > 8 {
            bail!("synthetic wave {id}, past the game's nine");
        }
        self.notes[i].harmonic = harmonic;
        let noise = if id == 8 {
            self.random() as u16 & 0xFFF0
        } else {
            0
        };
        let note = &mut self.notes[i];
        note.sample.source = Source::Wave {
            id: id as u8,
            harmonic,
            noise,
        };
        Ok(harmonic)
    }

    /// A wave note that keeps playing for its layer's next note.
    pub(super) fn init_wave(&mut self, i: usize, l: LayerId) -> Result<()> {
        let layer = &self.layers[l];
        let mut wave = i16::from(layer.inst_or_wave);
        if wave == 0xFF {
            wave = self
                .channel_ref(layer.channel.context("a layer with no channel")?)
                .inst_or_wave;
        }
        let prev = self.notes[i].harmonic;
        let cur = self.build_wave(i, l, wave)?;
        if cur != prev {
            self.notes[i].sample.harmonic_cur_prev = (cur << 2) + prev;
        }
        Ok(())
    }

    /// The layer's note fades out at its release rate.
    pub(super) fn layer_note_decay(&mut self, l: LayerId) {
        self.decay_release(l, false);
    }

    /// The layer's note fades out in an update.
    pub(super) fn layer_note_release(&mut self, l: LayerId) {
        self.decay_release(l, true);
    }

    /// The note keeps what it plays and
    /// fades, its layer free for another.
    fn decay_release(&mut self, l: LayerId, release: bool) {
        self.layers[l].bit3 = false;
        let Some(n) = self.layers[l].note else {
            return;
        };
        if self.notes[n].wanted_parent == Some(l) {
            self.notes[n].wanted_parent = None;
        }
        let note = &self.notes[n];
        if note.parent != Some(l) {
            if note.parent.is_none()
                && note.wanted_parent.is_none()
                && note.prev_parent == Some(l)
                && release
            {
                let note = &mut self.notes[n];
                note.adsr.fade_out_vel = RELEASE_VEL;
                note.adsr.release = true;
            }
            return;
        }
        if note.adsr.state != AdsrState::Decay {
            let layer = &self.layers[l];
            let mut attrs = note.attrs;
            attrs.freq_scale = layer.note_freq_scale;
            attrs.velocity = layer.note_velocity;
            attrs.pan = layer.note_pan;
            let mut finished = note.sample.finished;
            let priority;
            let (mut decay_index, mut sustain) = (layer.adsr.decay_index, 0);
            match layer.channel {
                Some(id) => {
                    let c = self.channel_ref(id);
                    attrs.reverb = c.target_reverb_vol;
                    attrs.gain = c.gain;
                    attrs.filter = None;
                    if let Some(at) = c.filter {
                        let data = &self.players[id.0].data;
                        for (k, tap) in attrs.filter_buf.iter_mut().enumerate() {
                            let o = at + 2 * k;
                            *tap = data
                                .get(o..o + 2)
                                .map_or(0, |b| i16::from_be_bytes([b[0], b[1]]));
                        }
                        attrs.filter = Some(Filter::Note(n));
                    }
                    attrs.comb_filter_gain = c.comb_filter_gain;
                    attrs.comb_filter_size = c.comb_filter_size;
                    if self.players[id.0].muted && c.mute_behavior & MUTE_3 != 0 {
                        finished = true;
                    }
                    attrs.stereo = if layer.stereo == 0 {
                        c.stereo
                    } else {
                        layer.stereo
                    };
                    priority = c.some_other_priority;
                    if decay_index == 0 {
                        decay_index = c.adsr.decay_index;
                    }
                    sustain = c.adsr.sustain;
                }
                None => {
                    attrs.stereo = layer.stereo;
                    priority = 1;
                }
            }
            let decay_vel = self.decay_table[usize::from(decay_index)];
            let note = &mut self.notes[n];
            note.attrs = attrs;
            note.sample.finished = finished;
            note.priority = priority;
            note.prev_parent = note.parent;
            note.parent = None;
            if release {
                note.adsr.fade_out_vel = RELEASE_VEL;
                note.adsr.release = true;
                note.unk_04 = 2;
            } else {
                note.unk_04 = 1;
                note.adsr.decay = true;
                note.adsr.fade_out_vel = decay_vel;
                note.adsr.sustain = (i32::from(sustain) as f32 * note.adsr.current) / 256.0;
            }
        }
        if !release {
            self.remove(n);
            let pool = self.notes[n].pool;
            self.push_front(pool, Kind::Decaying, n);
        }
    }

    /// A note for the layer, by its channel's policy.
    pub(super) fn alloc_note(&mut self, l: LayerId) -> Result<Option<usize>> {
        let id = self.layers[l].channel.context("a layer with no channel")?;
        let policy = self.channel_ref(id).note_alloc_policy;
        let (chan, player) = (PoolId::Channel(id), PoolId::Player(id.0));
        if policy & 1 != 0
            && let Some(n) = self.layers[l].note
            && self.notes[n].prev_parent == Some(l)
            && self.notes[n].wanted_parent.is_none()
        {
            self.release_and_take(n, l);
            self.remove(n);
            let pool = self.notes[n].pool;
            self.push_back(pool, Kind::Releasing, n);
            return Ok(Some(n));
        }
        let order: &[PoolId] = if policy & 2 != 0 {
            &[chan]
        } else if policy & 4 != 0 {
            &[chan, player]
        } else if policy & 8 != 0 {
            &[PoolId::Free]
        } else {
            &[chan, player, PoolId::Free]
        };
        for &pool in order {
            if let Some(n) = self.pop_back(pool, Kind::Disabled) {
                self.note_init_for_layer(n, l)?;
                self.push_front(pool, Kind::Active, n);
                return Ok(Some(n));
            }
        }
        for &pool in order {
            if let Some(n) = self.pop_back(pool, Kind::Decaying) {
                self.release_and_take(n, l);
                self.push_back(pool, Kind::Releasing, n);
                return Ok(Some(n));
            }
        }
        for &pool in order {
            if let Some(n) = self.alloc_from_active(pool, l) {
                return Ok(Some(n));
            }
        }
        self.layers[l].bit3 = true;
        Ok(None)
    }

    /// Takes the lowest-priority note under the layer's, releasing or
    /// playing.
    fn alloc_from_active(&mut self, pool: PoolId, l: LayerId) -> Option<usize> {
        let id = self.layers[l].channel?;
        let limit = self.channel_ref(id).note_priority;
        let releasing = self.lowest_priority(pool, Kind::Releasing, limit);
        let active = self.lowest_priority(pool, Kind::Active, limit);
        let priority = |n: Option<usize>| n.map_or(0x10, |n| self.notes[n].priority);
        let (r_priority, a_priority) = (priority(releasing), priority(active));
        if let Some(a) = active
            && a_priority < r_priority
        {
            self.remove(a);
            if let Some(parent) = self.notes[a].parent {
                self.layer_note_release(parent);
            }
            self.notes[a].wanted_parent = Some(l);
            self.push_back(pool, Kind::Releasing, a);
            self.notes[a].priority = limit;
            return Some(a);
        }
        let r = releasing?;
        self.notes[r].wanted_parent = Some(l);
        self.notes[r].priority = limit;
        Some(r)
    }

    /// The list's last note of least priority, if under `limit`.
    fn lowest_priority(&mut self, pool: PoolId, kind: Kind, limit: u8) -> Option<usize> {
        let list = self.list(pool, kind).clone();
        let mut best = *list.first()?;
        for &n in &list {
            if self.notes[best].priority >= self.notes[n].priority {
                best = n;
            }
        }
        (self.notes[best].priority < limit).then_some(best)
    }

    /// The note releases, to play for `l` once it's quiet.
    fn release_and_take(&mut self, n: usize, l: LayerId) {
        let priority = self.layers[l]
            .channel
            .map_or(0, |id| self.channel_ref(id).note_priority);
        let note = &mut self.notes[n];
        note.wanted_parent = Some(l);
        note.priority = priority;
        note.adsr.fade_out_vel = RELEASE_VEL;
        note.adsr.release = true;
    }

    /// A filter's eight taps as they stand now.
    pub fn filter(&self, filter: Filter) -> [i16; 8] {
        match filter {
            Filter::Note(n) => self.notes[n].attrs.filter_buf,
            Filter::Seq { player, at } => {
                let data = &self.players[player].data;
                std::array::from_fn(|k| {
                    let o = at + 2 * k;
                    data.get(o..o + 2)
                        .map_or(0, |b| i16::from_be_bytes([b[0], b[1]]))
                })
            }
        }
    }
}

/// The sample's step per output sample.
fn set_rate(s: &mut SampleState, ratio: f32) {
    let rate = if ratio < ONE_PASS {
        s.two_parts = false;
        ratio.min(MOST)
    } else {
        s.two_parts = true;
        if ratio > 3.99996 { MOST } else { ratio * 0.5 }
    };
    s.rate = (rate * 32768.0) as i32 as u16;
}
