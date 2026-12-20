//! What shapes a note over time: its envelope, vibrato and portamento
//! (`effects.c`).

use anyhow::{Result, bail};

use super::{ChannelId, Driver, Env, TICKS};

/// An envelope's states (`ADSR_STATE_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AdsrState {
    #[default]
    Disabled,
    Initial,
    Loop,
    Fade,
    Hang,
    Decay,
    Release,
    Sustain,
}

/// Envelope point delays that aren't delays.
const DISABLE: i16 = 0;
const HANG: i16 = -1;
const GOTO: i16 = -2;
const RESTART: i16 = -3;

/// A note's envelope as it runs (`AdsrState`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Adsr {
    pub state: AdsrState,
    pub hang: bool,
    pub decay: bool,
    pub release: bool,
    env_index: u8,
    delay: i16,
    pub sustain: f32,
    velocity: f32,
    pub fade_out_vel: f32,
    pub current: f32,
    target: f32,
    envelope: Env,
}

impl Adsr {
    /// An envelope starting at `envelope`.
    pub fn init(&mut self, envelope: Env) {
        self.state = AdsrState::Disabled;
        self.hang = false;
        self.decay = false;
        self.release = false;
        self.delay = 0;
        self.envelope = envelope;
        self.sustain = 0.0;
        self.current = 0.0;
    }
}

/// A slide from one note to another (`Portamento`): bit 0x80 of `mode`
/// times it by the beat.
#[derive(Clone, Copy, Debug, Default)]
pub struct Portamento {
    pub mode: u8,
    pub cur: u16,
    pub speed: u16,
    pub extent: f32,
}

impl Portamento {
    pub fn kind(self) -> u8 {
        self.mode & !0x80
    }

    pub fn special(self) -> bool {
        self.mode & 0x80 != 0
    }
}

/// A note's vibrato (`VibratoState`), steered by its channel's.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vibrato {
    channel: Option<ChannelId>,
    time: u32,
    depth: f32,
    rate: f32,
    pub active: bool,
    rate_timer: u16,
    depth_timer: u16,
    delay: u16,
}

/// Ticks an envelope point's delay counts in, scaled to the update's.
const TICKS_SCALED: f32 = TICKS as f32 / 4.0;

impl Driver<'_> {
    /// One tick of a note's envelope: its level, 0 to 1.
    pub(super) fn adsr_update(&self, adsr: &mut Adsr) -> Result<f32> {
        let state = adsr.state;
        match state {
            AdsrState::Disabled => return Ok(0.0),
            AdsrState::Initial if adsr.hang => adsr.state = AdsrState::Hang,
            AdsrState::Initial | AdsrState::Loop | AdsrState::Fade => {
                if state != AdsrState::Fade {
                    if state != AdsrState::Loop {
                        adsr.env_index = 0;
                        adsr.state = AdsrState::Loop;
                    }
                    self.adsr_point(adsr)?;
                }
                if adsr.state == AdsrState::Fade {
                    adsr.current += adsr.velocity;
                    adsr.delay -= 1;
                    if adsr.delay <= 0 {
                        adsr.state = AdsrState::Loop;
                    }
                }
            }
            AdsrState::Hang => {}
            AdsrState::Decay | AdsrState::Release => {
                adsr.current -= adsr.fade_out_vel;
                if adsr.sustain != 0.0 && state == AdsrState::Decay {
                    if adsr.current < adsr.sustain {
                        adsr.current = adsr.sustain;
                        adsr.delay = 128;
                        adsr.state = AdsrState::Sustain;
                    }
                } else if adsr.current < 0.00001 {
                    adsr.current = 0.0;
                    adsr.state = AdsrState::Disabled;
                }
            }
            AdsrState::Sustain => {
                adsr.delay -= 1;
                if adsr.delay == 0 {
                    adsr.state = AdsrState::Release;
                }
            }
        }
        if adsr.decay {
            adsr.state = AdsrState::Decay;
            adsr.decay = false;
        }
        if adsr.release {
            adsr.state = AdsrState::Release;
            adsr.release = false;
        }
        Ok(adsr.current.clamp(0.0, 1.0))
    }

    /// Reads envelope points until one fades, hangs or stops.
    fn adsr_point(&self, adsr: &mut Adsr) -> Result<()> {
        for _ in 0..=u8::MAX as usize {
            let (delay, arg) = self.envelope_point(adsr.envelope, adsr.env_index);
            adsr.delay = delay;
            match delay {
                DISABLE => adsr.state = AdsrState::Disabled,
                HANG => adsr.state = AdsrState::Hang,
                GOTO => {
                    adsr.env_index = arg as u8;
                    continue;
                }
                RESTART => adsr.state = AdsrState::Initial,
                _ => {
                    adsr.delay = (f32::from(adsr.delay) * TICKS_SCALED) as i16;
                    if adsr.delay == 0 {
                        adsr.delay = 1;
                    }
                    let target = f32::from(arg) / 32767.0;
                    adsr.target = target * target;
                    adsr.velocity = (adsr.target - adsr.current) / f32::from(adsr.delay);
                    adsr.state = AdsrState::Fade;
                    adsr.env_index = adsr.env_index.wrapping_add(1);
                }
            }
            return Ok(());
        }
        bail!("an envelope whose points only go to each other")
    }

    /// Starts a note's vibrato from its layer's channel.
    pub(super) fn vibrato_init(&self, vib: &mut Vibrato, channel: ChannelId) {
        let c = self.channel_ref(channel);
        vib.active = true;
        vib.time = 0;
        vib.channel = Some(channel);
        vib.depth_timer = c.vibrato_depth_change_delay;
        vib.depth = if vib.depth_timer == 0 {
            f32::from(c.vibrato_depth_target)
        } else {
            f32::from(c.vibrato_depth_start)
        };
        vib.rate_timer = c.vibrato_rate_change_delay;
        vib.rate = if vib.rate_timer == 0 {
            f32::from(c.vibrato_rate_target)
        } else {
            f32::from(c.vibrato_rate_start)
        };
        vib.delay = c.vibrato_delay;
    }

    /// One tick of vibrato: the note's pitch ratio.
    pub(super) fn vibrato_scale(&self, vib: &mut Vibrato) -> f32 {
        if vib.delay != 0 {
            vib.delay -= 1;
            return 1.0;
        }
        if let Some(channel) = vib.channel {
            let c = self.channel_ref(channel);
            let (depth, depth_delay) = (
                i32::from(c.vibrato_depth_target),
                c.vibrato_depth_change_delay,
            );
            let (rate, rate_delay) = (
                i32::from(c.vibrato_rate_target),
                c.vibrato_rate_change_delay,
            );
            glide(&mut vib.depth, &mut vib.depth_timer, depth, depth_delay);
            glide(&mut vib.rate, &mut vib.rate_timer, rate, rate_delay);
        }
        if vib.depth == 0.0 {
            return 1.0;
        }
        vib.time = vib.time.wrapping_add(vib.rate as i32 as u32);
        let index = (vib.time >> 10) as usize & 0x3F;
        let pitch_change = f32::from(self.tables.wave(SINE, 0)[index]) + 32768.0;
        let depth = vib.depth / 4096.0 + 1.0;
        let inv_depth = 1.0 / depth;
        1.0 / ((depth - inv_depth) * pitch_change / 65536.0 + inv_depth)
    }

    /// One tick of a slide: the note's pitch ratio.
    pub(super) fn portamento_scale(&self, p: &mut Portamento) -> f32 {
        p.cur = p.cur.wrapping_add(p.speed);
        let mut at = usize::from(p.cur >> 8);
        if at >= 127 {
            at = 127;
            p.mode = 0;
        }
        1.0 + p.extent * (self.tables.bend_octave[at + 128] - 1.0)
    }
}

/// The sine wave, which vibrato follows.
const SINE: usize = 2;

/// Moves a vibrato's depth or rate toward its channel's target over the
/// channel's delay.
fn glide(value: &mut f32, timer: &mut u16, target: i32, delay: u16) {
    if *timer != 0 {
        if *timer == 1 {
            *value = target as f32;
        } else {
            *value += (target as f32 - *value) / i32::from(*timer) as f32;
        }
        *timer -= 1;
    } else if target != *value as i32 {
        *timer = delay;
        if delay == 0 {
            *value = target as f32;
        }
    }
}
