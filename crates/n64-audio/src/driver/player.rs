//! A sequence player: its script runs at the sequence's tempo, starts and
//! stops channels, and sets the volume, fades and transposition every
//! channel under it takes.

use anyhow::{Context, Result, ensure};

use super::super::Sequence;
use super::super::tables::ARGS_FIRST;
use super::channel::Channel;
use super::script::{FLOW_FIRST, Flow, Script, jumps_back};
use super::{CHANNELS, Driver, KINDS, Pool, PoolId, TICKS, TICKS_PER_BEAT};

/// Mute behaviours: stop the scripts, stop new notes, soften the volume.
pub const MUTE_STOP_SCRIPT: u8 = 0x80;
pub const MUTE_STOP_NOTES: u8 = 0x40;
pub const MUTE_SOFTEN: u8 = 0x20;
pub const MUTE_4: u8 = 0x10;
pub const MUTE_3: u8 = 0x08;

#[derive(Clone, Debug, Default)]
pub struct Player {
    pub enabled: bool,
    pub finished: bool,
    pub muted: bool,
    pub recalc_volume: bool,
    stop_script: bool,
    pub apply_bend: bool,
    state: u8,
    pub note_alloc_policy: u8,
    pub mute_behavior: u8,
    /// The fonts its sequence loads, the one it plays first last.
    pub fonts: Vec<u8>,
    pub default_font: u8,
    index: i8,
    pub tempo: u16,
    tempo_acc: u16,
    tempo_change: u16,
    pub transposition: i16,
    delay: u16,
    fade_timer: u16,
    fade_timer_unk_eu: u16,
    /// The sequence, which its scripts may write to.
    pub data: Vec<u8>,
    fade_volume: f32,
    fade_velocity: f32,
    fade_volume_scale: f32,
    pub mute_volume_scale: f32,
    pub applied_fade_volume: f32,
    pub bend: f32,
    pub channels: Vec<Channel>,
    script: Script,
    /// The short notes' velocity and gate tables: the driver's, or one in
    /// the sequence at an offset.
    pub short_velocity: Option<usize>,
    pub short_gate: Option<usize>,
    pub pool: Pool,
    script_counter: u32,
    io: [i8; 8],
    /// The tick each script place first ran in, for the loop.
    seen: Vec<Option<u32>>,
}

impl Player {
    pub fn new(index: usize) -> Player {
        Player {
            index: index as i8,
            channels: (0..CHANNELS).map(|_| Channel::default()).collect(),
            ..Player::default()
        }
    }
}

impl Driver<'_> {
    /// A player as the driver starts it, and its channels.
    pub(super) fn init_player(&mut self, p: usize) {
        let player = &mut self.players[p];
        player.enabled = false;
        player.muted = false;
        player.apply_bend = false;
        player.io = [-1; 8];
        player.mute_behavior = MUTE_SOFTEN | MUTE_STOP_NOTES;
        player.fade_volume_scale = 1.0;
        player.bend = 1.0;
        player.pool = Pool::default();
        self.reset_player(p);
    }

    /// Clears a player for a new sequence.
    fn reset_player(&mut self, p: usize) {
        self.disable_player(p);
        let player = &mut self.players[p];
        player.stop_script = false;
        player.delay = 0;
        player.state = 1;
        player.fade_timer = 0;
        player.fade_timer_unk_eu = 0;
        player.tempo_acc = 0;
        player.tempo = 120 * TICKS_PER_BEAT;
        player.tempo_change = 0;
        player.transposition = 0;
        player.note_alloc_policy = 0;
        player.short_velocity = None;
        player.short_gate = None;
        player.script_counter = 0;
        player.fade_volume = 1.0;
        player.fade_velocity = 0.0;
        player.mute_volume_scale = 0.5;
        for c in 0..CHANNELS {
            self.init_channel((p, c));
        }
    }

    /// Stops a player and its channels, as NTSC 1.0 does.
    pub(super) fn disable_player(&mut self, p: usize) {
        for c in 0..CHANNELS {
            self.disable_channel((p, c));
        }
        self.pool_clear(PoolId::Player(p));
        let player = &mut self.players[p];
        if player.enabled {
            player.enabled = false;
            player.finished = true;
        }
    }

    /// Starts `seq` on player `p`, its fonts loaded.
    pub(super) fn start(&mut self, p: usize, seq: Sequence) -> Result<()> {
        self.disable_player(p);
        for &font in &seq.fonts {
            self.load_font(font)?;
        }
        let last = *seq.fonts.last().context("a sequence with no font")?;
        let data = seq.data;
        self.reset_player(p);
        let default_font = self.rom.real_font(usize::from(last))? as u8;
        let player = &mut self.players[p];
        player.fonts = seq.fonts;
        player.default_font = default_font;
        player.seen = vec![None; data.len()];
        player.data = data;
        player.enabled = true;
        player.script = Script::at(0);
        player.delay = 0;
        player.finished = false;
        player.index = p as i8;
        Ok(())
    }

    /// Readies the channels a bitmask names.
    fn setup_channels(&mut self, p: usize, bits: u16) {
        let player = &mut self.players[p];
        let (font, mute, policy) = (
            player.default_font,
            player.mute_behavior,
            player.note_alloc_policy,
        );
        for (i, channel) in player.channels.iter_mut().enumerate() {
            if bits >> i & 1 != 0 {
                channel.font_id = font;
                channel.mute_behavior = mute;
                channel.note_alloc_policy = policy;
            }
        }
    }

    /// One tick of player `p`'s script, then its channels'.
    pub(super) fn process_player(&mut self, p: usize) -> Result<()> {
        let max_tempo = self.max_tempo;
        let player = &mut self.players[p];
        if !player.enabled {
            return Ok(());
        }
        if player.muted && player.mute_behavior & MUTE_STOP_SCRIPT != 0 {
            return Ok(());
        }
        player.script_counter = player.script_counter.wrapping_add(1);
        player.tempo_acc = player.tempo_acc.wrapping_add(player.tempo);
        player.tempo_acc = player
            .tempo_acc
            .wrapping_add_signed(player.tempo_change as i16);
        if i32::from(player.tempo_acc) < i32::from(max_tempo) {
            return Ok(());
        }
        player.tempo_acc = player.tempo_acc.wrapping_sub(max_tempo as u16);
        if player.stop_script {
            return Ok(());
        }
        if player.delay > 1 {
            player.delay -= 1;
        } else {
            player.recalc_volume = true;
            if !self.run_player_script(p)? {
                return Ok(());
            }
        }
        for c in 0..CHANNELS {
            if self.players[p].channels[c].enabled {
                self.process_channel((p, c))?;
            }
        }
        Ok(())
    }

    /// The player's script until it waits. False when the player's work
    /// for the tick ends there, its channels unrun.
    fn run_player_script(&mut self, p: usize) -> Result<bool> {
        loop {
            let now = self.updates * TICKS as u32 + self.tick as u32;
            let player = &mut self.players[p];
            let at = player.script.pc;
            if let Some(seen) = player.seen.get_mut(at) {
                seen.get_or_insert(now);
            }
            let data = &player.data;
            let cmd = player.script.u8(data)?;
            if cmd >= FLOW_FIRST {
                let shape = self.tables.args[usize::from(cmd - ARGS_FIRST)];
                let player = &mut self.players[p];
                let arg = player.script.flow_arg(&player.data, shape)?;
                let flow = player.script.flow(&player.data, cmd, arg)?;
                if p == 0 && self.looped.is_none() && jumps_back(cmd, at, player.script.pc) {
                    let start = player.seen.get(player.script.pc).copied().flatten();
                    self.looped = start.map(|s| (s, now));
                }
                match flow {
                    Flow::Next | Flow::Wait(0) => continue,
                    Flow::Wait(d) => self.players[p].delay = d,
                    Flow::End => self.disable_player(p),
                }
                return Ok(true);
            }
            if cmd >= 0xC0 {
                if !self.player_op(p, cmd, at)? {
                    return Ok(false);
                }
                continue;
            }
            self.player_nibble_op(p, cmd, at)?;
        }
    }

    /// A player opcode from 0xC0 on. False when it ends the tick's work.
    fn player_op(&mut self, p: usize, cmd: u8, at: usize) -> Result<bool> {
        let random = self.random();
        let max_tempo = self.max_tempo;
        let player = &mut self.players[p];
        let s = &mut player.script;
        let data = &player.data;
        match cmd {
            0xF1 => {
                let count = s.u8(data)?;
                self.pool_fill(PoolId::Player(p), usize::from(count));
            }
            0xF0 => self.pool_clear(PoolId::Player(p)),
            0xDF | 0xDE => {
                let by = s.u8(data)? as i8;
                if cmd == 0xDF {
                    player.transposition = 0;
                }
                player.transposition = player.transposition.wrapping_add(i16::from(by));
            }
            0xDD => {
                player.tempo = u16::from(s.u8(data)?) * TICKS_PER_BEAT;
                if i32::from(player.tempo) > i32::from(max_tempo) {
                    player.tempo = max_tempo as u16;
                }
                if player.tempo as i16 <= 0 {
                    player.tempo = 1;
                }
            }
            0xDC => {
                player.tempo_change = (i16::from(s.u8(data)? as i8) * 48) as u16;
            }
            0xDA => {
                let mode = s.u8(data)?;
                let time = s.s16(data)? as u16;
                match mode {
                    0 | 1 if player.state != 2 => {
                        player.fade_timer_unk_eu = time;
                        player.state = mode;
                    }
                    2 => {
                        player.fade_timer = time;
                        player.state = mode;
                        player.fade_velocity =
                            (0.0 - player.fade_volume) / i32::from(player.fade_timer) as f32;
                    }
                    _ => {}
                }
            }
            0xDB => {
                let value = i32::from(s.u8(data)?);
                if player.state == 1 {
                    player.state = 0;
                    player.fade_volume = 0.0;
                }
                if player.state == 0 {
                    player.fade_timer = player.fade_timer_unk_eu;
                    if player.fade_timer_unk_eu != 0 {
                        player.fade_velocity = ((value as f32 / 127.0) - player.fade_volume)
                            / i32::from(player.fade_timer) as f32;
                    } else {
                        player.fade_volume = value as f32 / 127.0;
                    }
                }
            }
            0xD9 => player.fade_volume_scale = f32::from(s.u8(data)? as i8) / 127.0,
            0xD7 => {
                let bits = s.s16(data)? as u16;
                self.setup_channels(p, bits);
            }
            0xD6 => {
                s.s16(data)?;
            }
            0xD5 => player.mute_volume_scale = f32::from(s.u8(data)? as i8) / 127.0,
            0xD4 => player.muted = true,
            0xD3 => player.mute_behavior = s.u8(data)?,
            0xD1 | 0xD2 => {
                let table = Some(usize::from(s.s16(data)? as u16));
                if cmd == 0xD2 {
                    player.short_velocity = table;
                } else {
                    player.short_gate = table;
                }
            }
            0xD0 => player.note_alloc_policy = s.u8(data)?,
            0xCE => {
                let n = u32::from(s.u8(data)?);
                s.value = match n {
                    0 => (random >> 2) & 0xFF,
                    n => (random >> 2) % n,
                } as i8;
            }
            0xCD => {
                let table = s.s16(data)? as u16;
                if s.value != -1 && s.depth != 3 {
                    let at = (i32::from(table) + (i32::from(s.value) << 1)) as u32 as usize;
                    let to = u16::from_be_bytes([at_u8(data, at)?, at_u8(data, at + 1)?]);
                    s.push(s.pc)?;
                    s.pc = usize::from(to);
                }
            }
            0xCC => s.value = s.u8(data)? as i8,
            0xC9 => s.value &= s.u8(data)? as i8,
            0xC8 => s.value = s.value.wrapping_sub(s.u8(data)? as i8),
            0xC7 => {
                let add = s.u8(data)?;
                let to = usize::from(s.s16(data)? as u16);
                let value = (s.value as u8).wrapping_add(add);
                *player
                    .data
                    .get_mut(to)
                    .context("a sequence write past its data")? = value;
            }
            0xC6 => {
                player.stop_script = true;
                return Ok(false);
            }
            0xC5 => player.script_counter = u32::from(s.s16(data)? as u16),
            0xEF => {
                s.s16(data)?;
                s.u8(data)?;
            }
            0xC4 => {
                let mut target = s.u8(data)?;
                if target == 0xFF {
                    target = player.index as u8;
                }
                let seq = s.u8(data)?;
                let own = target == player.index as u8;
                ensure!(
                    usize::from(target) < self.players.len(),
                    "a sequence started on player {target}"
                );
                if usize::from(seq) < self.rom.sequences() {
                    let seq = self.rom.song(usize::from(seq))?;
                    self.start(usize::from(target), seq)?;
                }
                if own {
                    return Ok(false);
                }
            }
            _ => self.odd("player", cmd, at),
        }
        Ok(true)
    }

    /// A player opcode below 0xC0: its low nibble a channel or a port.
    fn player_nibble_op(&mut self, p: usize, cmd: u8, at: usize) -> Result<()> {
        let n = usize::from(cmd & 0xF);
        let player = &mut self.players[p];
        let s = &mut player.script;
        let data = &player.data;
        let port = |n: usize| -> Result<usize> {
            ensure!(n < 8, "a sequence port {n} past the eight");
            Ok(n)
        };
        match cmd & 0xF0 {
            0x00 => s.value = i8::from(!player.channels[n].enabled),
            0x50 => s.value = s.value.wrapping_sub(player.io[port(n)?]),
            0x70 => player.io[port(n)?] = s.value,
            0x80 => {
                s.value = player.io[port(n)?];
                if n < 2 {
                    player.io[n] = -1;
                }
            }
            0x40 => self.disable_channel((p, n)),
            0x90 => {
                let to = usize::from(s.s16(data)? as u16);
                self.enable_channel((p, n), to);
            }
            0xA0 => {
                let by = s.s16(data)?;
                let to = s.pc.wrapping_add_signed(isize::from(by));
                self.enable_channel((p, n), to);
            }
            0xB0 => {
                let seq = usize::from(s.u8(data)?);
                let to = usize::from(s.s16(data)? as u16);
                self.slow_load(p, seq, to, port(n)?)?;
            }
            0x60 => {
                s.u8(data)?;
                s.u8(data)?;
                self.odd("player load", cmd, at);
            }
            _ => self.odd("player", cmd, at),
        }
        Ok(())
    }

    /// The tick's fade, then each channel's volume, pan and pitch.
    pub(super) fn player_sound(&mut self, p: usize) {
        let player = &mut self.players[p];
        if player.fade_timer != 0 {
            player.fade_volume += player.fade_velocity;
            player.recalc_volume = true;
            player.fade_volume = player.fade_volume.clamp(0.0, 1.0);
            player.fade_timer -= 1;
            if player.fade_timer == 0 && player.state == 2 {
                self.disable_player(p);
                return;
            }
        }
        let player = &mut self.players[p];
        if player.recalc_volume {
            player.applied_fade_volume = player.fade_volume * player.fade_volume_scale;
        }
        let (recalc, bend) = (player.recalc_volume, player.apply_bend);
        for c in 0..CHANNELS {
            if self.players[p].channels[c].enabled {
                self.channel_sound((p, c), recalc, bend);
            }
        }
        self.players[p].recalc_volume = false;
    }

    /// Moves every note in a pool back to the free one.
    pub(super) fn pool_clear(&mut self, pool: PoolId) {
        for kind in KINDS {
            while let Some(&n) = self.list(pool, kind).first() {
                self.remove(n);
                self.push_back(PoolId::Free, kind, n);
            }
        }
    }

    /// Takes `count` notes from the free pool's lists, in order.
    pub(super) fn pool_fill(&mut self, pool: PoolId, count: usize) {
        self.pool_clear(pool);
        let mut j = 0;
        for kind in KINDS {
            while j < count {
                let Some(n) = self.pop_back(PoolId::Free, kind) else {
                    break;
                };
                self.push_back(pool, kind, n);
                j += 1;
            }
            if j >= count {
                return;
            }
        }
    }

    /// Notes an opcode the game skips without reading its arguments: a
    /// sequence that runs one reads on out of step.
    pub(super) fn odd(&mut self, what: &str, cmd: u8, at: usize) {
        if self.odd.len() < 16 {
            self.odd
                .push(format!("{what} opcode {cmd:#04x} at {at:#x}"));
        }
    }
}

/// The byte at `at`, or an error past the data.
pub fn at_u8(data: &[u8], at: usize) -> Result<u8> {
    data.get(at)
        .copied()
        .with_context(|| format!("a sequence read past its data at {at:#x}"))
}

/// A sequence copied into a player's data a chunk an update, its port set
/// to 1 the update after the last chunk (`AudioSlowLoad`).
#[derive(Clone, Debug, Default)]
pub(super) struct SlowLoad {
    state: SlowState,
    bytes: Vec<u8>,
    copied: usize,
    player: usize,
    to: usize,
    port: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SlowState {
    #[default]
    Waiting,
    Start,
    Loading,
    Done,
}

/// The bytes a slow load copies an update.
const SLOW_CHUNK: usize = 0x400;

impl Driver<'_> {
    /// Starts a slow load: two at a time, taken in turn.
    fn slow_load(&mut self, p: usize, seq: usize, to: usize, port: usize) -> Result<()> {
        if seq >= self.rom.sequences() {
            self.players[p].io[port] = 0;
            return Ok(());
        }
        let bytes = self.rom.sequence_aligned(seq)?;
        self.slow[self.slow_pos] = SlowLoad {
            state: SlowState::Start,
            bytes,
            copied: 0,
            player: p,
            to,
            port,
        };
        self.slow_pos ^= 1;
        Ok(())
    }

    /// Each slow load's next chunk, before the update's ticks.
    pub(super) fn process_slow_loads(&mut self) {
        for load in &mut self.slow {
            if !matches!(load.state, SlowState::Start | SlowState::Loading) {
                continue;
            }
            load.state = SlowState::Loading;
            let left = load.bytes.len() - load.copied;
            if left == 0 {
                load.state = SlowState::Done;
                self.players[load.player].io[load.port] = 1;
                continue;
            }
            let chunk = &load.bytes[load.copied..load.copied + left.min(SLOW_CHUNK)];
            let player = &mut self.players[load.player];
            let at = load.to + load.copied;
            if player.data.len() < at + chunk.len() {
                player.data.resize(at + chunk.len(), 0);
                player.seen.resize(at + chunk.len(), None);
            }
            player.data[at..at + chunk.len()].copy_from_slice(chunk);
            load.copied += chunk.len();
        }
    }
}
