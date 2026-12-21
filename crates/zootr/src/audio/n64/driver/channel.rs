//! A channel: one of a player's sixteen voices, with its instrument,
//! volume, pan, vibrato and effects, and up to four layers playing notes.

use anyhow::{Context, Result, ensure};

use super::super::tables::ARGS_FIRST;
use super::player::at_u8;
use super::script::{FLOW_FIRST, Flow, Script};
use super::{AdsrSettings, ChannelId, Driver, Env, InstRef, LayerId, Pool, PoolId};

#[derive(Clone, Debug, Default)]
pub struct Channel {
    pub enabled: bool,
    pub finished: bool,
    stop_script: bool,
    pub muted: bool,
    pub has_instrument: bool,
    pub stereo_headset: bool,
    pub large_notes: bool,
    /// What changed since the last sound pass: pitch, volume, pan.
    changed_freq: bool,
    changed_volume: bool,
    changed_pan: bool,
    pub note_alloc_policy: u8,
    pub mute_behavior: u8,
    pub target_reverb_vol: u8,
    pub note_priority: u8,
    pub some_other_priority: u8,
    pub font_id: u8,
    pub reverb_index: u8,
    pub book_offset: u8,
    new_pan: u8,
    pan_channel_weight: u8,
    pub gain: u8,
    pub velocity_random_variance: u8,
    pub gate_time_random_variance: u8,
    pub comb_filter_size: u8,
    pub vibrato_rate_start: u16,
    pub vibrato_depth_start: u16,
    pub vibrato_rate_target: u16,
    pub vibrato_depth_target: u16,
    pub vibrato_rate_change_delay: u16,
    pub vibrato_depth_change_delay: u16,
    pub vibrato_delay: u16,
    delay: u16,
    pub comb_filter_gain: u16,
    unk_22: u16,
    pub inst_or_wave: i16,
    pub transposition: i16,
    volume_scale: f32,
    volume: f32,
    pan: i32,
    applied_volume: f32,
    freq_scale: f32,
    /// A table in the sequence, at an offset.
    dyn_table: Option<usize>,
    pub instrument: Option<InstRef>,
    pub layers: [Option<LayerId>; 4],
    script: Script,
    pub adsr: AdsrSettings,
    pub pool: Pool,
    io: [i8; 8],
    /// Its filter's eight taps, in the sequence at an offset.
    pub filter: Option<usize>,
    pub stereo: u8,
}

impl Driver<'_> {
    /// A channel as the driver starts it.
    pub(super) fn init_channel(&mut self, id: ChannelId) {
        let c = self.channel(id);
        c.enabled = false;
        c.finished = false;
        c.stop_script = false;
        c.muted = false;
        c.has_instrument = false;
        c.stereo_headset = false;
        c.transposition = 0;
        c.large_notes = false;
        c.book_offset = 0;
        c.stereo = 0;
        (c.changed_freq, c.changed_volume, c.changed_pan) = (true, true, true);
        c.script.depth = 0;
        c.new_pan = 0x40;
        c.pan_channel_weight = 0x80;
        c.velocity_random_variance = 0;
        c.gate_time_random_variance = 0;
        c.reverb_index = 0;
        c.target_reverb_vol = 0;
        c.gain = 0;
        c.note_priority = 3;
        c.some_other_priority = 1;
        c.delay = 0;
        c.adsr = AdsrSettings {
            envelope: Env::Default,
            decay_index: 0xF0,
            sustain: 0,
        };
        c.vibrato_rate_target = 0x800;
        c.vibrato_rate_start = 0x800;
        c.vibrato_depth_target = 0;
        c.vibrato_depth_start = 0;
        c.vibrato_rate_change_delay = 0;
        c.vibrato_depth_change_delay = 0;
        c.vibrato_delay = 0;
        c.filter = None;
        c.comb_filter_gain = 0;
        c.comb_filter_size = 0;
        c.volume = 1.0;
        c.volume_scale = 1.0;
        c.freq_scale = 1.0;
        c.io = [-1; 8];
        c.pool = Pool::default();
    }

    pub(super) fn channel(&mut self, (p, c): ChannelId) -> &mut Channel {
        &mut self.players[p].channels[c]
    }

    pub(super) fn channel_ref(&self, (p, c): ChannelId) -> &Channel {
        &self.players[p].channels[c]
    }

    /// Stops a channel: its layers and its notes.
    pub(super) fn disable_channel(&mut self, id: ChannelId) {
        for i in 0..4 {
            self.free_layer(id, i);
        }
        self.pool_clear(PoolId::Channel(id));
        let c = self.channel(id);
        c.enabled = false;
        c.finished = true;
    }

    /// Starts a channel, its script at `pc`.
    pub(super) fn enable_channel(&mut self, id: ChannelId, pc: usize) {
        let c = self.channel(id);
        c.enabled = true;
        c.finished = false;
        c.script = Script::at(pc);
        c.delay = 0;
        for i in 0..4 {
            if self.channel_ref(id).layers[i].is_some() {
                self.free_layer(id, i);
            }
        }
    }

    /// Gives the channel a layer at `i`, a fresh one if it had
    /// none. False when none is free.
    fn set_layer(&mut self, id: ChannelId, i: usize) -> bool {
        let l = match self.channel_ref(id).layers[i] {
            Some(l) => {
                self.layer_note_decay(l);
                l
            }
            None => {
                let Some(l) = self.free_layers.pop() else {
                    return false;
                };
                self.channel(id).layers[i] = Some(l);
                l
            }
        };
        let adsr = self.channel_ref(id).adsr;
        let layer = &mut self.layers[l];
        layer.channel = Some(id);
        layer.adsr = adsr;
        layer.adsr.decay_index = 0;
        layer.reset();
        true
    }

    /// Gives a channel's layer back to the free list.
    pub(super) fn free_layer(&mut self, id: ChannelId, i: usize) {
        if let Some(l) = self.channel_ref(id).layers[i] {
            if !self.free_layers.contains(&l) {
                self.free_layers.push(l);
            }
            self.layer_disable(l);
            self.channel(id).layers[i] = None;
        }
    }

    /// Stops a layer: its note decays.
    pub(super) fn layer_disable(&mut self, l: LayerId) {
        let finished = self.layers[l]
            .channel
            .is_some_and(|(p, _)| self.players[p].finished);
        if finished {
            self.layer_note_release(l);
        } else {
            self.layer_note_decay(l);
        }
        let layer = &mut self.layers[l];
        layer.enabled = false;
        layer.finished = true;
    }

    /// Instrument `inst` of the channel's font, its envelope taken into
    /// `adsr`; its id plus two, or 0 when the font hasn't it.
    pub(super) fn get_instrument(
        &self,
        id: ChannelId,
        inst: u8,
    ) -> (u8, Option<InstRef>, Option<AdsrSettings>) {
        let font = self.channel_ref(id).font_id;
        let found = self
            .font(font)
            .and_then(|f| f.instruments.get(usize::from(inst))?.as_ref());
        match found {
            None => (0, None, None),
            Some(i) => (
                inst.wrapping_add(2),
                Some(InstRef { font, inst }),
                Some(AdsrSettings {
                    decay_index: i.release,
                    sustain: 0,
                    envelope: Env::Inst { font, inst },
                }),
            ),
        }
    }

    /// Sets the channel's instrument, or its wave.
    fn set_instrument(&mut self, id: ChannelId, inst: u8) {
        let c = self.channel(id);
        match inst {
            0x80.. => {
                c.inst_or_wave = i16::from(inst);
                c.instrument = None;
            }
            0x7F => c.inst_or_wave = 0,
            0x7E => c.inst_or_wave = 1,
            _ => {
                let (found, instrument, adsr) = self.get_instrument(id, inst);
                let c = self.channel(id);
                c.inst_or_wave = i16::from(found);
                if found == 0 {
                    c.has_instrument = false;
                    return;
                }
                c.instrument = instrument;
                if let Some(adsr) = adsr {
                    c.adsr.envelope = adsr.envelope;
                    c.adsr.decay_index = adsr.decay_index;
                }
            }
        }
        self.channel(id).has_instrument = true;
    }

    /// One tick of a channel's script, then its layers'.
    pub(super) fn process_channel(&mut self, id: ChannelId) -> Result<()> {
        let (p, _) = id;
        let c = self.channel_ref(id);
        let run = if c.stop_script {
            false
        } else if self.players[p].muted && c.mute_behavior & super::player::MUTE_STOP_SCRIPT != 0 {
            return Ok(());
        } else if c.delay >= 2 {
            self.channel(id).delay -= 1;
            false
        } else {
            true
        };
        if run {
            self.run_channel_script(id)?;
        }
        for i in 0..4 {
            if let Some(l) = self.channel_ref(id).layers[i] {
                self.process_layer(l)?;
            }
        }
        Ok(())
    }

    fn run_channel_script(&mut self, id: ChannelId) -> Result<()> {
        let (p, ci) = id;
        loop {
            let player = &mut self.players[p];
            let data = &player.data;
            let s = &mut player.channels[ci].script;
            let at = s.pc;
            let cmd = s.u8(data)?;
            if cmd >= ARGS_FIRST {
                let mut shape = self.tables.args[usize::from(cmd - ARGS_FIRST)];
                let mut args = [0u32; 3];
                for arg in args.iter_mut().take(usize::from(shape & 3)) {
                    *arg = if shape & 0x80 == 0 {
                        u32::from(s.u8(data)?)
                    } else {
                        s.s16(data)? as i32 as u32
                    };
                    shape <<= 1;
                }
                if cmd >= FLOW_FIRST {
                    match s.flow(data, cmd, args[0] as u16)? {
                        Flow::Next | Flow::Wait(0) => continue,
                        Flow::Wait(d) => self.channel(id).delay = d,
                        Flow::End => self.disable_channel(id),
                    }
                    return Ok(());
                }
                if !self.channel_op(id, cmd, args, at)? {
                    return Ok(());
                }
                continue;
            }
            if cmd >= 0x70 {
                self.channel_layer_op(id, cmd)?;
                continue;
            }
            if !self.channel_nibble_op(id, cmd, at)? {
                return Ok(());
            }
        }
    }

    /// A channel opcode from 0xB0 on, its arguments read. False when it
    /// ends the channel's script for the tick.
    fn channel_op(&mut self, id: ChannelId, cmd: u8, args: [u32; 3], at: usize) -> Result<bool> {
        let (p, ci) = id;
        let random = self.random();
        let a = args[0] as u8;
        let a16 = args[0] as u16;
        match cmd {
            0xEA => {
                self.channel(id).stop_script = true;
                return Ok(false);
            }
            0xF1 => {
                self.pool_clear(PoolId::Channel(id));
                self.pool_fill(PoolId::Channel(id), usize::from(a));
            }
            0xF0 => self.pool_clear(PoolId::Channel(id)),
            0xC2 => self.channel(id).dyn_table = Some(usize::from(a16)),
            0xC5 => {
                let value = self.channel_ref(id).script.value;
                if value != -1 {
                    let to = self.dyn_entry(id, value)?;
                    self.channel(id).dyn_table = Some(usize::from(to));
                }
            }
            0xEB | 0xC6 => {
                let font = self.font_of_list(p, a)?;
                if self.font(font).is_some() {
                    self.channel(id).font_id = font;
                }
                if cmd == 0xEB {
                    self.set_instrument(id, args[1] as u8);
                }
            }
            0xC1 => self.set_instrument(id, a),
            0xC3 => self.channel(id).large_notes = false,
            0xC4 => self.channel(id).large_notes = true,
            0xDF => {
                let c = self.channel(id);
                c.volume = i32::from(a) as f32 / 127.0;
                c.changed_volume = true;
            }
            0xE0 => {
                let c = self.channel(id);
                c.volume_scale = i32::from(a) as f32 / 128.0;
                c.changed_volume = true;
            }
            0xDE => {
                let c = self.channel(id);
                c.freq_scale = i32::from(a16) as f32 / 32768.0;
                c.changed_freq = true;
            }
            0xD3 | 0xEE => {
                let i = usize::from(a.wrapping_add(0x80));
                let ratio = match cmd {
                    0xD3 => self.tables.bend_octave[i],
                    _ => self.tables.bend_fine[i],
                };
                let c = self.channel(id);
                c.freq_scale = ratio;
                c.changed_freq = true;
            }
            0xDD => {
                let c = self.channel(id);
                c.new_pan = a;
                c.changed_pan = true;
            }
            0xDC => {
                let c = self.channel(id);
                c.pan_channel_weight = a;
                c.changed_pan = true;
            }
            0xDB => self.channel(id).transposition = i16::from(a as i8),
            0xDA => {
                self.channel(id).adsr.envelope = Env::Seq {
                    player: p,
                    at: usize::from(a16),
                }
            }
            0xD9 => self.channel(id).adsr.decay_index = a,
            0xD8 => {
                let c = self.channel(id);
                c.vibrato_depth_target = u16::from(a) * 8;
                c.vibrato_depth_start = 0;
                c.vibrato_depth_change_delay = 0;
            }
            0xD7 => {
                let c = self.channel(id);
                c.vibrato_rate_change_delay = 0;
                c.vibrato_rate_target = u16::from(a) * 32;
                c.vibrato_rate_start = u16::from(a) * 32;
            }
            0xE2 => {
                let c = self.channel(id);
                c.vibrato_depth_start = u16::from(a) * 8;
                c.vibrato_depth_target = u16::from(args[1] as u8) * 8;
                c.vibrato_depth_change_delay = u16::from(args[2] as u8) * 16;
            }
            0xE1 => {
                let c = self.channel(id);
                c.vibrato_rate_start = u16::from(a) * 32;
                c.vibrato_rate_target = u16::from(args[1] as u8) * 32;
                c.vibrato_rate_change_delay = u16::from(args[2] as u8) * 16;
            }
            0xE3 => self.channel(id).vibrato_delay = u16::from(a) * 16,
            0xD4 => self.channel(id).target_reverb_vol = a,
            0xC7 => {
                let value = self.channel_ref(id).script.value;
                let byte = (value as u8).wrapping_add(a);
                let to = usize::from(args[1] as u16);
                let data = &mut self.players[p].data;
                *data.get_mut(to).context("a sequence write past its data")? = byte;
            }
            0xC8 | 0xCC | 0xC9 => {
                let by = a as i8;
                let s = &mut self.channel(id).script;
                s.value = match cmd {
                    0xC8 => s.value.wrapping_sub(by),
                    0xCC => by,
                    _ => s.value & by,
                };
            }
            0xCD => {
                ensure!(usize::from(a) < super::CHANNELS, "channel {a} stopped");
                self.disable_channel((p, usize::from(a)));
            }
            0xCA => {
                let c = self.channel(id);
                c.mute_behavior = a;
                c.changed_volume = true;
            }
            0xCB => {
                let value = self.channel_ref(id).script.value;
                let at = (u32::from(a16).wrapping_add_signed(i32::from(value))) as usize;
                let byte = at_u8(&self.players[p].data, at)?;
                self.channel(id).script.value = byte as i8;
            }
            0xCE => self.channel(id).unk_22 = a16,
            0xCF => {
                let ptr = self.channel_ref(id).unk_22;
                let to = usize::from(a16);
                let data = &mut self.players[p].data;
                ensure!(to + 2 <= data.len(), "a sequence write past its data");
                data[to..to + 2].copy_from_slice(&ptr.to_be_bytes());
            }
            0xD0 => {
                let c = self.channel(id);
                c.stereo_headset = a & 0x80 != 0;
                c.stereo = a & 0x7F;
            }
            0xD1 => self.channel(id).note_alloc_policy = a,
            0xD2 => self.channel(id).adsr.sustain = a,
            0xE5 => self.channel(id).reverb_index = a,
            0xE4 => {
                let value = self.channel_ref(id).script.value;
                if value != -1 {
                    let to = self.dyn_entry(id, value)?;
                    let s = &mut self.channel(id).script;
                    s.push(s.pc)?;
                    s.pc = usize::from(to);
                }
            }
            0xE6 => self.channel(id).book_offset = a,
            0xE7 => {
                let at = usize::from(a16);
                let data = &self.players[p].data;
                let b: Vec<u8> = (0..8).map(|i| at_u8(data, at + i)).collect::<Result<_>>()?;
                self.set_params(id, [b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            }
            0xE8 => {
                let player = &mut self.players[p];
                let s = &mut player.channels[ci].script;
                let mut rest = [0u8; 5];
                for r in &mut rest {
                    *r = s.u8(&player.data)?;
                }
                let [t, pan, weight, reverb, index] = rest;
                self.set_params(
                    id,
                    [
                        a,
                        args[1] as u8,
                        args[2] as u8,
                        t,
                        pan,
                        weight,
                        reverb,
                        index,
                    ],
                );
            }
            0xEC => {
                let c = self.channel(id);
                c.vibrato_depth_target = 0;
                c.vibrato_depth_start = 0;
                c.vibrato_depth_change_delay = 0;
                c.vibrato_rate_target = 0;
                c.vibrato_rate_start = 0;
                c.vibrato_rate_change_delay = 0;
                c.filter = None;
                c.gain = 0;
                c.adsr.sustain = 0;
                c.velocity_random_variance = 0;
                c.gate_time_random_variance = 0;
                c.comb_filter_size = 0;
                c.comb_filter_gain = 0;
                c.book_offset = 0;
                c.freq_scale = 1.0;
            }
            0xE9 => self.set_priorities(id, a),
            0xED => self.channel(id).gain = a,
            0xB0 => self.channel(id).filter = Some(usize::from(a16)),
            0xB1 => self.channel(id).filter = None,
            0xB3 => {
                if let Some(at) = self.channel_ref(id).filter {
                    let taps = self.filter_taps(a >> 4 & 0xF, a & 0xF);
                    let data = &mut self.players[p].data;
                    ensure!(at + 16 <= data.len(), "a filter past its sequence");
                    for (i, t) in taps.iter().enumerate() {
                        data[at + 2 * i..at + 2 * i + 2].copy_from_slice(&t.to_be_bytes());
                    }
                }
            }
            0xB2 => {
                let value = self.channel_ref(id).script.value;
                let at = u32::from(a16).wrapping_add_signed(i32::from(value) * 2) as usize;
                let data = &self.players[p].data;
                let ptr = u16::from_be_bytes([at_u8(data, at)?, at_u8(data, at + 1)?]);
                self.channel(id).unk_22 = ptr;
            }
            0xB4 => {
                let ptr = self.channel_ref(id).unk_22;
                self.channel(id).dyn_table = Some(usize::from(ptr));
            }
            0xB5 => {
                let value = self.channel_ref(id).script.value;
                let ptr = self.dyn_entry(id, value)?;
                self.channel(id).unk_22 = ptr;
            }
            0xB6 => {
                let c = self.channel_ref(id);
                let table = c
                    .dyn_table
                    .context("a channel table read before one was set")?;
                let at = table.wrapping_add_signed(isize::from(c.script.value));
                let byte = at_u8(&self.players[p].data, at)?;
                self.channel(id).script.value = byte as i8;
            }
            0xB7 | 0xB8 => {
                let n = args[0];
                let r = if n == 0 { random & 0xFFFF } else { random % n };
                let c = self.channel(id);
                if cmd == 0xB7 {
                    c.unk_22 = r as u16;
                } else {
                    c.script.value = r as i8;
                }
            }
            0xBD => {
                let r = self.next_random();
                let n = args[0];
                let c = self.channel(id);
                c.unk_22 = (if n == 0 { r & 0xFFFF } else { r % n }) as u16;
                c.unk_22 = c.unk_22.wrapping_add(args[1] as u16);
                let hi = i32::from(c.unk_22) / 0x100 + 0x80;
                let lo = i32::from(c.unk_22) % 0x100;
                c.unk_22 = ((hi << 8) | lo) as u16;
            }
            0xB9 => self.channel(id).velocity_random_variance = a,
            0xBA => self.channel(id).gate_time_random_variance = a,
            0xBB => {
                let c = self.channel(id);
                c.comb_filter_size = a;
                c.comb_filter_gain = args[1] as u16;
            }
            0xBC => {
                let c = self.channel(id);
                c.unk_22 = c.unk_22.wrapping_add(args[0] as u16);
            }
            _ => self.odd("channel", cmd, at),
        }
        Ok(true)
    }

    /// A channel opcode from 0x70 to 0xAF: its low three bits a layer or
    /// a port.
    fn channel_layer_op(&mut self, id: ChannelId, cmd: u8) -> Result<()> {
        let (p, ci) = id;
        let mut i = usize::from(cmd & 7);
        if cmd & 0xF8 != 0x70 && i >= 4 {
            i = 0;
        }
        match cmd & 0xF8 {
            0x80 => {
                let value = match self.channel_ref(id).layers[i] {
                    Some(l) => i8::from(self.layers[l].finished),
                    None => -1,
                };
                self.channel(id).script.value = value;
            }
            0x88 | 0x78 => {
                let player = &mut self.players[p];
                let s = &mut player.channels[ci].script;
                let by = s.s16(&player.data)?;
                let to = match cmd & 0xF8 {
                    0x88 => usize::from(by as u16),
                    _ => s.pc.wrapping_add_signed(isize::from(by)),
                };
                if self.set_layer(id, i) {
                    let l = self.channel_ref(id).layers[i].context("a layer just set")?;
                    self.layers[l].script = Script::at(to);
                }
            }
            0x90 => self.free_layer(id, i),
            0x98 => {
                let value = self.channel_ref(id).script.value;
                if value != -1 && self.set_layer(id, i) {
                    let to = self.dyn_entry(id, value)?;
                    let l = self.channel_ref(id).layers[i].context("a layer just set")?;
                    self.layers[l].script = Script::at(usize::from(to));
                }
            }
            0x70 => {
                let c = self.channel(id);
                c.io[i] = c.script.value;
            }
            _ => self.odd("channel", cmd, self.channel_ref(id).script.pc - 1),
        }
        Ok(())
    }

    /// A channel opcode below 0x70: its low nibble a delay, a port or a
    /// channel. False when it ends the script for the tick.
    fn channel_nibble_op(&mut self, id: ChannelId, cmd: u8, at: usize) -> Result<bool> {
        let (p, ci) = id;
        let n = usize::from(cmd & 0xF);
        let port = |n: usize| -> Result<usize> {
            ensure!(n < 8, "a channel port {n} past the eight");
            Ok(n)
        };
        match cmd & 0xF0 {
            0x00 => {
                self.channel(id).delay = n as u16;
                return Ok(false);
            }
            0x60 => {
                let c = self.channel(id);
                c.script.value = c.io[port(n)?];
                if n < 2 {
                    c.io[n] = -1;
                }
            }
            0x50 => {
                let c = self.channel(id);
                c.script.value = c.script.value.wrapping_sub(c.io[port(n)?]);
            }
            0x20 => {
                let player = &mut self.players[p];
                let to = player.channels[ci].script.s16(&player.data)? as u16;
                self.enable_channel((p, n), usize::from(to));
            }
            0x30 | 0x40 => {
                let player = &mut self.players[p];
                let port = usize::from(player.channels[ci].script.u8(&player.data)?);
                ensure!(port < 8, "a channel port {port} past the eight");
                if cmd & 0xF0 == 0x30 {
                    let value = player.channels[ci].script.value;
                    player.channels[n].io[port] = value;
                } else {
                    let value = player.channels[n].io[port];
                    player.channels[ci].script.value = value;
                }
            }
            _ => self.odd("channel", cmd, at),
        }
        Ok(true)
    }

    /// The two-byte entry `value` of the channel's table.
    fn dyn_entry(&self, id: ChannelId, value: i8) -> Result<u16> {
        let c = self.channel_ref(id);
        let table = c
            .dyn_table
            .context("a channel table read before one was set")?;
        let at = table.wrapping_add_signed(isize::from(value) * 2);
        let data = &self.players[id.0].data;
        Ok(u16::from_be_bytes([at_u8(data, at)?, at_u8(data, at + 1)?]))
    }

    /// Font `i` of the sequence's list, counted back from its last, as
    /// the game reads it when the player has a font
    /// (`ASEQ_OP_CHAN_FONTINSTR`). One past the first reads the list's
    /// count, as the game does.
    fn font_of_list(&self, p: usize, i: u8) -> Result<u8> {
        let player = &self.players[p];
        if player.default_font == 0xFF {
            return Ok(i);
        }
        let list = self.rom.sequence_fonts(usize::from(player.seq_id));
        match list.len().checked_sub(usize::from(i)) {
            Some(0) => Ok(list.len() as u8),
            Some(at) => Ok(list[at - 1]),
            None => anyhow::bail!("font {i} back from a list of {}", list.len()),
        }
    }

    fn set_params(&mut self, id: ChannelId, b: [u8; 8]) {
        let c = self.channel(id);
        c.mute_behavior = b[0];
        c.note_alloc_policy = b[1];
        self.set_priorities(id, b[2]);
        let c = self.channel(id);
        c.transposition = i16::from(b[3] as i8);
        c.new_pan = b[4];
        c.pan_channel_weight = b[5];
        c.target_reverb_vol = b[6];
        c.reverb_index = b[7];
        c.changed_pan = true;
    }

    /// Sets the channel's note priorities.
    fn set_priorities(&mut self, id: ChannelId, priority: u8) {
        let c = self.channel(id);
        if priority & 0xF != 0 {
            c.note_priority = priority & 0xF;
        }
        if priority >> 4 != 0 {
            c.some_other_priority = priority >> 4;
        }
    }

    /// A filter's taps for a low and high cutoff.
    fn filter_taps(&self, low: u8, high: u8) -> [i16; 8] {
        let t = self.tables;
        let (low, high) = (usize::from(low), usize::from(high));
        let mut taps = [0; 8];
        for (i, tap) in taps.iter_mut().enumerate() {
            *tap = match (low, high) {
                (_, 0) => t.low_pass[8 * low + i],
                (0, _) => t.high_pass[8 * (high - 1) + i],
                _ => {
                    ((i32::from(t.low_pass[8 * low + i])
                        + i32::from(t.high_pass[8 * (high - 1) + i]))
                        / 2) as i16
                }
            };
        }
        taps
    }

    /// The channel's volume, pan and pitch into each of its layers' notes.
    pub(super) fn channel_sound(&mut self, id: ChannelId, recalc: bool, apply_bend: bool) {
        let (p, _) = id;
        let player = &self.players[p];
        let (fade, muted, mute_scale, bend) = (
            player.applied_fade_volume,
            player.muted,
            player.mute_volume_scale,
            player.bend,
        );
        let c = self.channel(id);
        if c.changed_volume || recalc {
            let mut volume = c.volume * c.volume_scale * fade;
            if muted && c.mute_behavior & super::player::MUTE_SOFTEN != 0 {
                volume *= mute_scale;
            }
            c.applied_volume = volume * volume;
        }
        if c.changed_pan {
            c.pan = i32::from(c.new_pan) * i32::from(c.pan_channel_weight);
        }
        let mut freq = c.freq_scale;
        if apply_bend {
            freq *= bend;
            c.changed_freq = true;
        }
        let c = self.channel_ref(id).clone_sound();
        for l in c.layers.into_iter().flatten() {
            let layer = &mut self.layers[l];
            if !layer.enabled || layer.note.is_none() {
                continue;
            }
            let pan = (c.pan + i32::from(layer.pan) * (0x80 - i32::from(c.weight))) >> 7;
            if layer.needs_init {
                layer.note_freq_scale = layer.freq_scale * freq;
                layer.note_velocity = layer.velocity_square2 * c.volume;
                layer.note_pan = pan as u8;
                layer.needs_init = false;
            } else {
                if c.changed_freq {
                    layer.note_freq_scale = layer.freq_scale * freq;
                }
                if c.changed_volume || recalc {
                    layer.note_velocity = layer.velocity_square2 * c.volume;
                }
                if c.changed_pan {
                    layer.note_pan = pan as u8;
                }
            }
        }
        let c = self.channel(id);
        (c.changed_freq, c.changed_volume, c.changed_pan) = (false, false, false);
    }
}

/// What a sound pass reads of a channel.
struct Sound {
    layers: [Option<LayerId>; 4],
    pan: i32,
    weight: u8,
    volume: f32,
    changed_freq: bool,
    changed_volume: bool,
    changed_pan: bool,
}

impl Channel {
    fn clone_sound(&self) -> Sound {
        Sound {
            layers: self.layers,
            pan: self.pan,
            weight: self.pan_channel_weight,
            volume: self.applied_volume,
            changed_freq: self.changed_freq,
            changed_volume: self.changed_volume,
            changed_pan: self.changed_pan,
        }
    }
}
