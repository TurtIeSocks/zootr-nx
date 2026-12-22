//! A layer: one line of notes in a channel. Its script reads a note,
//! picks the sample and pitch, takes a note to play it on and waits out
//! its length.

use anyhow::{Context, Result, bail, ensure};

use super::super::tables::ARGS_FIRST;
use super::effects::Portamento;
use super::player::{MUTE_4, MUTE_STOP_NOTES};
use super::script::{FLOW_FIRST, Flow, Script};
use super::{AdsrSettings, ChannelId, Driver, Env, InstRef, LayerId, Range, TunedRef};

#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub enabled: bool,
    pub finished: bool,
    muted: bool,
    continuous_notes: bool,
    /// Whether its note is its own ("loaded").
    pub bit3: bool,
    ignore_drum_pan: bool,
    /// Whether its last note ran out ("has initialized continuous notes").
    pub bit1: bool,
    /// Whether its note takes the channel's volume, pan and pitch afresh.
    pub needs_init: bool,
    pub stereo: u8,
    pub inst_or_wave: u8,
    gate_time: u8,
    semitone: u8,
    portamento_target_note: u8,
    pub pan: u8,
    pub note_pan: u8,
    delay: i16,
    gate_delay: i16,
    delay2: i16,
    portamento_time: u16,
    transposition: i16,
    short_note_default_delay: i16,
    last_delay: i16,
    pub adsr: AdsrSettings,
    pub portamento: Portamento,
    pub note: Option<usize>,
    pub freq_scale: f32,
    bend: f32,
    pub velocity_square2: f32,
    velocity_square: f32,
    pub note_velocity: f32,
    pub note_freq_scale: f32,
    instrument: Option<InstRef>,
    pub tuned: Option<TunedRef>,
    pub channel: Option<ChannelId>,
    pub script: Script,
}

impl Layer {
    /// A layer starting afresh, its
    /// channel and envelope set by the caller.
    pub fn reset(&mut self) {
        self.enabled = true;
        self.finished = false;
        self.muted = false;
        self.continuous_notes = false;
        self.bit3 = false;
        self.ignore_drum_pan = false;
        self.bit1 = false;
        self.needs_init = false;
        self.stereo = 0;
        self.portamento.mode = 0;
        self.script.depth = 0;
        self.gate_time = 0x80;
        self.pan = 0x40;
        self.transposition = 0;
        self.delay = 0;
        self.gate_delay = 0;
        self.delay2 = 0;
        self.note = None;
        self.instrument = None;
        self.freq_scale = 1.0;
        self.bend = 1.0;
        self.velocity_square2 = 0.0;
        self.inst_or_wave = 0xFF;
    }
}

/// What a step hands the next, or that the layer is done for the tick.
const END: i32 = -1;

/// Layer opcodes below the flow ones (`ASEQ_OP_LAYER_*`).
const LDELAY: u8 = 0xC0;
const SHORTVEL: u8 = 0xC1;
const TRANSPOSE: u8 = 0xC2;
const SHORTDELAY: u8 = 0xC3;
const LEGATO: u8 = 0xC4;
const NOLEGATO: u8 = 0xC5;
const INSTR: u8 = 0xC6;
const PORTAMENTO: u8 = 0xC7;
const NOPORTAMENTO: u8 = 0xC8;
const SHORTGATE: u8 = 0xC9;
const NOTEPAN: u8 = 0xCA;
const ENV: u8 = 0xCB;
const NODRUMPAN: u8 = 0xCC;
const STEREO: u8 = 0xCD;
const BENDFINE: u8 = 0xCE;
const RELEASERATE: u8 = 0xCF;

/// Portamento kinds that slide down to the note rather than up from it.
const SLIDE_FROM: [u8; 3] = [1, 3, 5];
const SLIDE_TO: [u8; 2] = [2, 4];

impl Driver<'_> {
    /// One tick of a layer.
    pub(super) fn process_layer(&mut self, l: LayerId) -> Result<()> {
        let layer = &mut self.layers[l];
        if !layer.enabled {
            return Ok(());
        }
        if layer.delay > 1 {
            layer.delay -= 1;
            if !layer.muted && layer.delay <= layer.gate_delay {
                self.layer_note_decay(l);
                self.layers[l].muted = true;
            }
            return Ok(());
        }
        self.layer_step1(l);
        let mut cmd = self.layer_step2(l)?;
        if cmd == END {
            return Ok(());
        }
        cmd = self.layer_step3(l, cmd as u8)?;
        if cmd != END {
            cmd = self.layer_step4(l, cmd as u8)?;
        }
        if cmd != END {
            self.layer_step5(l, cmd == 1)?;
        }
        let layer = &self.layers[l];
        if layer.muted && (layer.note.is_some() || layer.continuous_notes) {
            self.layer_note_decay(l);
        }
        Ok(())
    }

    /// The last note lets go, unless it carries on.
    fn layer_step1(&mut self, l: LayerId) {
        let layer = &self.layers[l];
        let own = layer
            .note
            .is_some_and(|n| self.notes[n].wanted_parent == Some(l));
        if !layer.continuous_notes || own {
            self.layer_note_decay(l);
        }
        let layer = &mut self.layers[l];
        if matches!(layer.portamento.kind(), 1 | 2) {
            layer.portamento.mode = 0;
        }
        layer.needs_init = true;
    }

    /// The script up to a note or a long rest.
    fn layer_step2(&mut self, l: LayerId) -> Result<i32> {
        let (p, c) = self.layers[l].channel.context("a layer with no channel")?;
        loop {
            let player = &self.players[p];
            let (data, short_velocity, short_gate) =
                (&player.data, player.short_velocity, player.short_gate);
            let (chan_transposition, player_transposition) =
                (player.channels[c].transposition, player.transposition);
            let layer = &mut self.layers[l];
            let s = &mut layer.script;
            let at = s.pc;
            let cmd = s.u8(data)?;
            if cmd <= LDELAY {
                return Ok(i32::from(cmd));
            }
            if cmd >= FLOW_FIRST {
                let arg = s.flow_arg(data, self.tables.args[usize::from(cmd - ARGS_FIRST)])?;
                match s.flow(data, cmd, arg)? {
                    Flow::Next | Flow::Wait(0) => continue,
                    Flow::Wait(_) | Flow::End => {
                        self.layer_disable(l);
                        return Ok(END);
                    }
                }
            }
            match cmd {
                SHORTVEL => {
                    let v = i32::from(s.u8(data)?);
                    layer.velocity_square = (v * v) as f32 / (127.0 * 127.0);
                }
                NOTEPAN => layer.pan = s.u8(data)?,
                SHORTGATE => layer.gate_time = s.u8(data)?,
                TRANSPOSE => layer.transposition = i16::from(s.u8(data)?),
                LEGATO | NOLEGATO => {
                    layer.continuous_notes = cmd == LEGATO;
                    layer.bit1 = false;
                    self.layer_note_decay(l);
                }
                SHORTDELAY => layer.short_note_default_delay = s.compressed(data)? as i16,
                INSTR => {
                    let inst = s.u8(data)?;
                    if inst >= 0x7E {
                        layer.inst_or_wave = match inst {
                            0x7E => 1,
                            0x7F => 0,
                            _ => {
                                layer.instrument = None;
                                inst
                            }
                        };
                        if inst == 0xFF {
                            layer.adsr.decay_index = 0;
                        }
                    } else {
                        let (found, instrument, adsr) = self.get_instrument((p, c), inst);
                        let layer = &mut self.layers[l];
                        layer.inst_or_wave = if found == 0 { 0xFF } else { found };
                        layer.instrument = instrument;
                        if let Some(adsr) = adsr {
                            layer.adsr.envelope = adsr.envelope;
                            layer.adsr.decay_index = adsr.decay_index;
                        }
                    }
                }
                PORTAMENTO => {
                    layer.portamento.mode = s.u8(data)?;
                    let mut note = s.u8(data)?;
                    note = note.wrapping_add(chan_transposition as u8);
                    note = note.wrapping_add(layer.transposition as u8);
                    note = note.wrapping_add(player_transposition as u8);
                    if note >= 0x80 {
                        note = 0;
                    }
                    layer.portamento_target_note = note;
                    layer.portamento_time = if layer.portamento.special() {
                        u16::from(s.u8(data)?)
                    } else {
                        s.compressed(data)?
                    };
                }
                NOPORTAMENTO => layer.portamento.mode = 0,
                ENV | RELEASERATE => {
                    if cmd == ENV {
                        let at = s.s16(data)? as u16;
                        layer.adsr.envelope = Env::Seq {
                            player: p,
                            at: usize::from(at),
                        };
                    }
                    layer.adsr.decay_index = s.u8(data)?;
                }
                NODRUMPAN => layer.ignore_drum_pan = true,
                STEREO => layer.stereo = s.u8(data)?,
                BENDFINE => {
                    let b = s.u8(data)?;
                    layer.bend = self.tables.bend_fine[usize::from(b.wrapping_add(0x80))];
                }
                _ => match cmd & 0xF0 {
                    0xD0 => {
                        let i = usize::from(cmd & 0xF);
                        let v = i32::from(match short_velocity {
                            Some(at) => super::player::at_u8(data, at + i)?,
                            None => self.tables.short_velocity[i],
                        });
                        self.layers[l].velocity_square = (v * v) as f32 / (127.0 * 127.0);
                    }
                    0xE0 => {
                        let i = usize::from(cmd & 0xF);
                        self.layers[l].gate_time = match short_gate {
                            Some(at) => super::player::at_u8(data, at + i)?,
                            None => self.tables.short_gate[i],
                        };
                    }
                    _ => self.odd("layer", cmd, at),
                },
            }
        }
    }

    /// The note's length, velocity and gate (`..Step3`). The note with its
    /// length bits taken off, or `END` for a rest.
    fn layer_step3(&mut self, l: LayerId, cmd: u8) -> Result<i32> {
        let random = self.random();
        let (p, c) = self.layers[l].channel.context("a layer with no channel")?;
        let player = &self.players[p];
        let data = &player.data;
        let channel = &player.channels[c];
        let layer = &mut self.layers[l];
        let s = &mut layer.script;
        if cmd == LDELAY {
            layer.delay = s.compressed(data)? as i16;
            layer.muted = true;
            layer.bit1 = false;
            return Ok(END);
        }
        layer.muted = false;
        let delay;
        if channel.large_notes {
            let velocity;
            match cmd & 0xC0 {
                0x00 => {
                    delay = s.compressed(data)?;
                    velocity = i32::from(s.u8(data)?);
                    layer.gate_time = s.u8(data)?;
                    layer.last_delay = delay as i16;
                }
                0x40 => {
                    delay = s.compressed(data)?;
                    velocity = i32::from(s.u8(data)?);
                    layer.gate_time = 0;
                    layer.last_delay = delay as i16;
                }
                _ => {
                    delay = layer.last_delay as u16;
                    velocity = i32::from(s.u8(data)?);
                    layer.gate_time = s.u8(data)?;
                }
            }
            let velocity = if velocity > 0x7F { 0x7F } else { velocity } as f32;
            layer.velocity_square = velocity * velocity / (127.0 * 127.0);
        } else {
            delay = match cmd & 0xC0 {
                0x00 => {
                    let d = s.compressed(data)?;
                    layer.last_delay = d as i16;
                    d
                }
                0x40 => layer.short_note_default_delay as u16,
                _ => layer.last_delay as u16,
            };
        }
        let cmd = cmd - (cmd & 0xC0);

        let variance = u32::from(channel.velocity_random_variance);
        if variance != 0 {
            let mut delta = layer.velocity_square * (random % variance) as f32 / 100.0;
            if random & 0x8000 != 0 {
                delta = -delta;
            }
            layer.velocity_square2 = (layer.velocity_square + delta).clamp(0.0, 1.0);
        } else {
            layer.velocity_square2 = layer.velocity_square;
        }
        layer.delay = delay as i16;
        layer.gate_delay = ((i32::from(layer.gate_time) * i32::from(delay)) >> 8) as i16;
        if channel.gate_time_random_variance != 0 {
            // The game's bug: the velocity's variance, not the gate's.
            ensure!(
                variance != 0,
                "a gate variance with no velocity variance, which stops the game"
            );
            let mut delta = (i32::from(layer.gate_delay) * (random % variance) as i32) / 100;
            if random & 0x4000 != 0 {
                delta = -delta;
            }
            layer.gate_delay = layer.gate_delay.wrapping_add(delta as i16);
            if layer.gate_delay < 0 {
                layer.gate_delay = 0;
            } else if layer.gate_delay > layer.delay {
                layer.gate_delay = layer.delay;
            }
        }
        if (player.muted && channel.mute_behavior & (MUTE_STOP_NOTES | MUTE_4) != 0)
            || channel.muted
        {
            layer.muted = true;
            return Ok(END);
        }
        Ok(i32::from(cmd))
    }

    /// The note's sample and pitch (`..Step4`). Whether its sample is the
    /// one the layer played last, or `END`.
    fn layer_step4(&mut self, l: LayerId, cmd: u8) -> Result<i32> {
        let (p, c) = self.layers[l].channel.context("a layer with no channel")?;
        let channel = &self.players[p].channels[c];
        let (chan_transposition, has_instrument, chan_wave, chan_instrument, font) = (
            channel.transposition,
            channel.has_instrument,
            channel.inst_or_wave,
            channel.instrument,
            channel.font_id,
        );
        let (tempo, player_transposition) = (self.players[p].tempo, self.players[p].transposition);
        let mut same = true;
        let mut semitone = cmd;
        let mut inst_or_wave = i16::from(self.layers[l].inst_or_wave);
        if inst_or_wave == 0xFF {
            if !has_instrument {
                return Ok(END);
            }
            inst_or_wave = chan_wave;
        }

        match inst_or_wave {
            0 => {
                let layer = &mut self.layers[l];
                semitone = semitone
                    .wrapping_add((chan_transposition.wrapping_add(layer.transposition)) as u8);
                layer.semitone = semitone;
                let drum = self
                    .font(font)
                    .and_then(|f| f.drums.get(usize::from(semitone))?.as_ref())
                    .map(|d| (d.release, d.pan, d.tuned.tuning));
                let layer = &mut self.layers[l];
                let Some((release, pan, tuning)) = drum else {
                    layer.muted = true;
                    layer.delay2 = layer.delay;
                    return Ok(END);
                };
                layer.adsr.envelope = Env::Drum {
                    font,
                    drum: semitone,
                };
                layer.adsr.decay_index = release;
                if !layer.ignore_drum_pan {
                    layer.pan = pan;
                }
                layer.tuned = Some(TunedRef::Drum {
                    font,
                    drum: semitone,
                });
                layer.freq_scale = tuning;
            }
            1 => {
                let layer = &mut self.layers[l];
                layer.semitone = semitone;
                let sfx = ((layer.transposition as u16) << 6).wrapping_add(u16::from(semitone));
                let tuning = self
                    .font(font)
                    .and_then(|f| f.effects.get(usize::from(sfx))?.as_ref())
                    .map(|t| t.tuning);
                let layer = &mut self.layers[l];
                let Some(tuning) = tuning else {
                    layer.muted = true;
                    layer.delay2 = layer.delay.wrapping_add(1);
                    return Ok(END);
                };
                layer.tuned = Some(TunedRef::Effect { font, id: sfx });
                layer.freq_scale = tuning;
            }
            _ => {
                let layer = &self.layers[l];
                semitone = semitone.wrapping_add(
                    (player_transposition
                        .wrapping_add(chan_transposition)
                        .wrapping_add(layer.transposition)) as u8,
                );
                self.layers[l].semitone = semitone;
                if semitone >= 0x80 {
                    self.layers[l].muted = true;
                    return Ok(END);
                }
                let layer = &self.layers[l];
                let instrument = if layer.inst_or_wave == 0xFF {
                    chan_instrument
                } else {
                    layer.instrument
                };
                if inst_or_wave >= 0xC0 && instrument.is_none() {
                    bail!(
                        "a note on reverb {}'s sample, which renders don't play",
                        inst_or_wave - 0xC0
                    );
                }
                let tables = self.tables;
                let pitch = |n: u8| tables.pitch[usize::from(n)];
                if layer.portamento.mode != 0 {
                    let target = layer.portamento_target_note;
                    let tuning = match instrument {
                        Some(inst) => {
                            let tuned = self.inst_tuned(inst, semitone.max(target))?;
                            same = layer.tuned == Some(tuned);
                            self.layers[l].tuned = Some(tuned);
                            self.tuned(tuned)?.tuning
                        }
                        None => {
                            self.layers[l].tuned = None;
                            1.0
                        }
                    };
                    let here = pitch(semitone) * tuning;
                    let there = pitch(target) * tuning;
                    let layer = &mut self.layers[l];
                    let kind = layer.portamento.kind();
                    let (freq, freq2) = if SLIDE_FROM.contains(&kind) {
                        (there, here)
                    } else if SLIDE_TO.contains(&kind) {
                        (here, there)
                    } else {
                        (here, here)
                    };
                    layer.portamento.extent = freq2 / freq - 1.0;
                    let mut speed = if layer.portamento.special() {
                        let mut speed = i32::from(tempo) * 0x8000 / i32::from(self.max_tempo);
                        if layer.delay != 0 {
                            let over = i32::from(layer.delay) * i32::from(layer.portamento_time);
                            ensure!(
                                over != 0,
                                "a timed slide with no time, which stops the game"
                            );
                            speed = speed * 0x100 / over;
                        }
                        speed
                    } else {
                        let over = i32::from(layer.portamento_time) * super::TICKS as i32;
                        ensure!(over != 0, "a slide with no time, which stops the game");
                        0x20000 / over
                    };
                    speed = speed.clamp(1, 0x7FFF);
                    layer.portamento.speed = speed as u16;
                    layer.portamento.cur = 0;
                    layer.freq_scale = freq;
                    if kind == 5 {
                        layer.portamento_target_note = semitone;
                    }
                } else {
                    match instrument {
                        Some(inst) => {
                            let tuned = self.inst_tuned(inst, semitone)?;
                            same = layer.tuned == Some(tuned);
                            let tuning = self.tuned(tuned)?.tuning;
                            let layer = &mut self.layers[l];
                            layer.tuned = Some(tuned);
                            layer.freq_scale = pitch(semitone) * tuning;
                        }
                        None => {
                            let freq = pitch(semitone);
                            let layer = &mut self.layers[l];
                            layer.tuned = None;
                            layer.freq_scale = freq;
                        }
                    }
                }
            }
        }

        let layer = &mut self.layers[l];
        layer.delay2 = layer.delay;
        layer.freq_scale *= layer.bend;
        if layer.delay == 0 {
            let end = match layer.tuned {
                Some(t) => self.tuned(t)?.sample.looped.end as f32,
                None => 0.0,
            };
            let layer = &mut self.layers[l];
            let mut time = end * f32::from(tempo) * self.unk_2870 / layer.freq_scale;
            if time > 32766.0 {
                time = 32766.0;
            }
            layer.gate_delay = 0;
            layer.delay = (time as i32 as u16).wrapping_add(1) as i16;
            if layer.portamento.mode != 0 && layer.portamento.special() {
                let speed = i32::from(tempo) * 0x8000 / i32::from(self.max_tempo);
                let over = i32::from(layer.delay) * i32::from(layer.portamento_time);
                ensure!(
                    over != 0,
                    "a timed slide with no time, which stops the game"
                );
                layer.portamento.speed = (speed * 0x100 / over).clamp(1, 0x7FFF) as u16;
            }
        }
        Ok(i32::from(same))
    }

    /// The sample an instrument plays a note with.
    fn inst_tuned(&self, inst: InstRef, semitone: u8) -> Result<TunedRef> {
        let i = self
            .font(inst.font)
            .and_then(|f| f.instruments.get(usize::from(inst.inst))?.as_ref())
            .context("a layer's instrument that its font doesn't hold")?;
        let range = if semitone < i.low_top {
            Range::Low
        } else if semitone <= i.high_bottom {
            Range::Normal
        } else {
            Range::High
        };
        Ok(TunedRef::Inst {
            font: inst.font,
            inst: inst.inst,
            range,
        })
    }

    /// A note to play it on (`..Step5`).
    fn layer_step5(&mut self, l: LayerId, same: bool) -> Result<()> {
        let layer = &self.layers[l];
        if layer.continuous_notes && layer.bit1 {
            return Ok(());
        }
        let own = |d: &Driver, n: usize| d.notes[n].parent == Some(l);
        match layer.note {
            Some(n) if layer.continuous_notes && layer.bit3 && same && own(self, n) => {
                if layer.tuned.is_none() {
                    self.init_wave(n, l)?;
                }
            }
            _ => {
                if !same {
                    self.layer_note_decay(l);
                }
                let note = self.alloc_note(l)?;
                self.layers[l].note = note;
                if let Some(n) = note
                    && own(self, n)
                {
                    self.note_vibrato_init(n);
                }
            }
        }
        if let Some(n) = self.layers[l].note
            && own(self, n)
        {
            self.note_portamento_init(n);
        }
        Ok(())
    }
}
