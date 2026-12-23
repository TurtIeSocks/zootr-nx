//! `dev aim`: shoot an item on ZR at a target above, below or level with
//! Link. He turns to it, the right stick turns the camera until its look
//! passes through the target (read from the camera actor's rotation, so
//! the loop closes on what the game holds), then ZR aims along that look
//! and the item fires. Says what came of it from evidence: the flags that
//! changed, how far a hook pulled Link, and whether the target is still
//! there.
//!
//! The aim takes the camera's pitch as it enters, and keeps it after: the
//! stick turns the camera 2 degrees a frame (60 a second) in or out of aim
//! (other machine, 2026-12-01). A hook stays in aim once ZR is let go
//! after the turns, the screen showing "Fire X", and fires on a ZR tap:
//! three runs' hooks never fired until one (2026-12-07). The Bow and the
//! Slingshot fire on X with ZR held. Din's Fire aims at nothing: Link
//! faces the target and a ZR tap casts it.

use std::fmt;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::Dev;
use super::evidence::{self, Watch, Which};
use crate::gear;
use crate::live::{self, Memory, actors};
use crate::nav::drive::{Drive, TAP_MS};
use crate::nav::trace::{self, Step};
use crate::play::Input;
use crate::target::Target;
use zootr_derive::nav::flat_dir;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ActorName, ItemName, actor, item};

/// The camera's turn per millisecond of a full stick, in degrees, as first
/// guessed: each axis learns its own from the turns it makes.
const RATE: f32 = 0.06;
/// How near the target's bearing the camera's look must come, in degrees:
/// over half the 2 degrees a frame's push turns it, or it swings past.
const NEAR: f32 = 1.2;
/// How many stick turns the camera gets. It orbits Link as it turns, so
/// the target's bearing moves too, and a turn or two more go to that.
const TURNS: usize = 16;
/// The shortest and longest stick turn, in ms.
const SHORTEST: u64 = 34;
const LONGEST: u64 = 1500;
/// How long ZR is held to enter aim, and X to fire, in s.
const ENTER: f32 = 0.8;
const FIRE: f32 = 0.2;
/// How near the target a placed thing that moved counts, in m.
const NEARBY: f32 = 8.0;
/// The least turn, in degrees, that teaches an axis its rate.
const LEARN: f32 = 1.0;
/// How far off the camera a look along Link's bearing aims, in m: far
/// enough that the camera's offset from him turns it by nothing.
const FAR: f32 = 1000.0;
/// How long a hook's tip is looked for once ZR lets it go, in s: it flies
/// out and back within about a second.
const TIP: f32 = 0.5;

/// An item that fires on ZR, or a spell cast on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Weapon {
    Bow,
    Hookshot,
    Longshot,
    Slingshot,
    Boomerang,
    #[serde(rename = "dins-fire")]
    DinsFire,
}

impl Weapon {
    pub(crate) const ALL: [Weapon; 6] = [
        Weapon::Bow,
        Weapon::Hookshot,
        Weapon::Longshot,
        Weapon::Slingshot,
        Weapon::Boomerang,
        Weapon::DinsFire,
    ];

    /// Its name in the ZR item's Enum ([`gear::on_zr`]).
    fn ring(self) -> &'static str {
        match self {
            Weapon::Bow => "Bow",
            Weapon::Hookshot => "Hookshot",
            Weapon::Longshot => "Longshot",
            Weapon::Slingshot => "SlingShot",
            Weapon::Boomerang => "Boomerang",
            Weapon::DinsFire => "DinFire",
        }
    }

    /// The one the ZR item's Enum names `name`.
    pub(crate) fn on_ring(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.ring() == name)
    }

    /// The item to give and equip it by.
    pub fn item(self) -> &'static ItemName {
        match self {
            Weapon::Bow => item::WEAPON_RANGE_BOW,
            Weapon::Hookshot => item::HOOKSHOT,
            Weapon::Longshot => item::LONGSHOT,
            Weapon::Slingshot => item::WEAPON_RANGE_SLING_SHOT,
            Weapon::Boomerang => item::BOOMERANG,
            Weapon::DinsFire => item::DIN_FIRE,
        }
    }

    /// What each shot spends: arrows or seeds. A hook, the Boomerang and
    /// a spell (its magic isn't counted) spend nothing.
    pub fn ammo(self) -> Option<&'static ItemName> {
        match self {
            Weapon::Bow => Some(item::ARROW_NORMAL),
            Weapon::Slingshot => Some(item::DEKU_SEED),
            Weapon::Hookshot | Weapon::Longshot | Weapon::Boomerang | Weapon::DinsFire => None,
        }
    }

    pub fn hook(self) -> bool {
        matches!(self, Weapon::Hookshot | Weapon::Longshot)
    }

    /// A hook's tip, the live actor it fires: what says it fired, as it
    /// spends no ammo.
    pub fn tip(self) -> Option<&'static ActorName> {
        match self {
            Weapon::Hookshot => Some(actor::SHOOTABLE_HOOK),
            Weapon::Longshot => Some(actor::SHOOTABLE_HOOK_LONG),
            _ => None,
        }
    }

    /// Whether it's a spell, cast where Link stands with no aim.
    pub fn cast(self) -> bool {
        self == Weapon::DinsFire
    }

    /// The control steps that fire it, in aim with the camera turned: X
    /// with ZR held, or for a hook a ZR tap, as it stays in aim once ZR
    /// is let go. A spell casts on the same tap, out of aim.
    pub fn steps(self) -> Vec<Step> {
        match self.hook() || self.cast() {
            true => vec![Step::Hold("ZR".into(), FIRE)],
            // ZR held on as the shot flies, so letting go doesn't cancel it.
            false => vec![
                Step::Hold("ZR+X".into(), FIRE),
                Step::Hold("ZR".into(), 0.5),
            ],
        }
    }

    /// How long the shot and what follows it take, in s: a hook's flight
    /// there and back or its pull.
    fn flight(self) -> f32 {
        match self {
            Weapon::Longshot => 3.0,
            Weapon::Hookshot | Weapon::Boomerang | Weapon::DinsFire => 2.5,
            Weapon::Bow | Weapon::Slingshot => 1.5,
        }
    }
}

/// Where the camera is and where it looks, from its pose
/// ([`actors::pose`]): the look is minus the rotation's third column.
/// Pitch and yaw in radians, pitch up from level, yaw as Link's (he faces
/// `(sin, 0, cos)` of it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub at: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
}

impl View {
    pub fn of(pose: [f32; 12]) -> Self {
        let look = [-pose[5], -pose[8], -pose[11]];
        Self {
            at: [pose[0], pose[1], pose[2]],
            pitch: look[1].clamp(-1.0, 1.0).asin(),
            yaw: look[0].atan2(look[2]),
        }
    }

    /// The pitch and yaw a look from here at `target` has.
    pub fn toward(&self, target: [f32; 3]) -> (f32, f32) {
        let [dx, dy, dz] = [0, 1, 2].map(|k| target[k] - self.at[k]);
        (dy.atan2(dx.hypot(dz)), dx.atan2(dz))
    }

    /// How far the look is off `target`, pitch and yaw, in degrees: what
    /// to turn by. Yaw wraps to the short way round.
    pub fn off(&self, target: [f32; 3]) -> (f32, f32) {
        let (pitch, yaw) = self.toward(target);
        (
            (pitch - self.pitch).to_degrees(),
            wrap(yaw - self.yaw).to_degrees(),
        )
    }
}

/// An angle in radians, the short way round: -PI to PI.
fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// One axis of the right stick: its two directions and what a millisecond
/// turns the camera, in degrees, toward the first. Learned as it turns.
struct Axis {
    more: &'static str,
    less: &'static str,
    rate: f32,
}

impl Axis {
    /// The stick and how long to push it to turn `by` degrees, or `None`
    /// when it's near enough.
    fn turn(&self, by: f32) -> Option<(&'static str, u64)> {
        if by.abs() <= NEAR {
            return None;
        }
        let ms = (by / self.rate).abs().round() as u64;
        let side = if (by > 0.0) == (self.rate > 0.0) {
            self.more
        } else {
            self.less
        };
        Some((side, ms.clamp(SHORTEST, LONGEST)))
    }

    /// Learn from a push of `ms` toward `side` that turned the camera
    /// `turned` degrees.
    fn learn(&mut self, side: &str, ms: u64, turned: f32) {
        if turned.abs() < LEARN {
            return;
        }
        let toward = if side == self.more { 1.0 } else { -1.0 };
        self.rate = toward * turned / ms as f32;
    }
}

/// The right stick's axes: up raises the look (other machine, 2026-12-01).
/// Which way right turns the yaw is learned at the first turn.
fn axes() -> [Axis; 2] {
    [
        Axis {
            more: "RUp",
            less: "RDown",
            rate: RATE,
        },
        Axis {
            more: "RLeft",
            less: "RRight",
            rate: RATE,
        },
    ]
}

/// The reticle on screen (an Enum no name table names).
const RETICLE: u32 = 0x3e89_ea29;
/// Its value out of aim.
const NO_RETICLE: &str = "None";
/// Its value for a hook in aim on nothing it can catch: open air, and bare
/// stone 4 m off, alike (2026-12-23).
const NOTHING: &str = "HookshotInvalid";

/// The reticle now.
fn reticle<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<String> {
    live::read(dev.game(), gd, dev.global(), RETICLE)
}

/// Put a weapon still in aim away with B, which fires nothing. A hook goes
/// back in aim after its shot, and a shot that never left stays in it.
fn lower<M: Memory, I: Input>(dev: &Dev<M>, gd: &GameData, input: &mut I) -> Result<()> {
    if reticle(dev, gd)? != NO_RETICLE {
        input.press("B")?;
    }
    Ok(())
}

/// What an aim did.
#[derive(Debug, Serialize)]
pub struct Aimed {
    pub item: Weapon,
    pub target: [f32; 3],
    /// How far off the target the camera looked when it fired, pitch and
    /// yaw in degrees, and after how many turns.
    pub off: (f32, f32),
    pub turns: usize,
    /// The look's pitch at the shot, in degrees.
    pub pitch: f32,
    /// The game's reticle as it fired. Absent for a spell, cast with none.
    pub reticle: Option<String>,
    /// The flags that changed, and every other value that did.
    pub flags: Vec<String>,
    pub changed: Vec<String>,
    /// How much nearer the target Link came, height included: a hook's
    /// pull, which can be mostly upward (onto a roof, up a shaft).
    pub pulled: f32,
    /// Whether the target's live actor was there after, for a placement.
    pub there: Option<bool>,
    /// The placed things near the target that moved (a shutter opening),
    /// and whether an event started (a switch's camera).
    pub moved: Vec<String>,
    pub event: bool,
    /// The ammo spent across the aim, from entering it to the end: the
    /// shots fired, less what the shot picked up (a pot of seeds it broke).
    /// A hook's is 1 when its tip was seen in flight, else 0. Absent when it
    /// can't be known: a weapon that spends none, ammo with no count, or the
    /// resources switch keeping it full.
    pub fired: Option<i32>,
}

impl Aimed {
    /// Whether the evidence says it hit: a flag changed, a hook pulled Link
    /// a metre or more, the target is gone, something near it moved or an
    /// event started. A hook hits only by what it latched onto: a pull, the
    /// target gone or something near it moved. A flag or an event alone
    /// was another thing's: a guard's flag flipped as a hook fired that
    /// never pulled Link (2026-12-06).
    pub fn hit(&self) -> bool {
        let latched = self.pulled >= 1.0 || self.there == Some(false) || !self.moved.is_empty();
        latched || (!self.item.hook() && (self.event || !self.flags.is_empty()))
    }

    /// Why it came to nothing, where the game's reticle said so as it fired.
    pub fn why(&self) -> Option<&'static str> {
        let nothing = !self.hit() && self.reticle.as_deref() == Some(NOTHING);
        nothing
            .then_some("the reticle was on nothing a hook catches: out of its reach, or no target")
    }
}

impl fmt::Display for Aimed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = if self.hit() {
            "hit"
        } else {
            "no sign of a hit"
        };
        let [x, y, z] = self.target;
        writeln!(f, "aim {:?} at {x:.1},{y:.1},{z:.1}: {word}", self.item)?;
        write!(
            f,
            "look {:.1} deg up, {:.1} deg off in pitch and {:.1} in yaw after {} turns",
            self.pitch, self.off.0, self.off.1, self.turns
        )?;
        if let Some(why) = self.why() {
            write!(f, "\n{why}")?;
        }
        if self.pulled.abs() >= 0.1 {
            write!(f, "\npulled {:.1} m nearer", self.pulled)?;
        }
        if let Some(there) = self.there {
            write!(f, "\ntarget {}", if there { "still there" } else { "gone" })?;
        }
        if self.event {
            write!(f, "\nan event started")?;
        }
        if let Some(n) = self.fired {
            write!(f, "\nfired {n}")?;
        }
        for line in &self.moved {
            write!(f, "\n{line}")?;
        }
        for line in &self.flags {
            write!(f, "\nflag {line}")?;
        }
        for line in &self.changed {
            write!(f, "\nchanged {line}")?;
        }
        Ok(())
    }
}

/// Whether `tip` is among the live actors of `scene`: a hook in flight.
fn flew(tip: &ActorName, scene: &[actors::Actor]) -> bool {
    scene.iter().any(|a| a.name == tip.get())
}

/// The camera actor's look now.
fn view<M: Memory>(dev: &Dev<M>, camera: u64) -> Result<View> {
    Ok(View::of(actors::pose(dev.game(), camera)?))
}

/// The next push that brings the look nearer a target `off` it (pitch and
/// yaw, in degrees): the axis, the stick and how long. The two take turns,
/// the one not pushed `last` first, as one may never get there: the pitch
/// stuck at its limit a few degrees short took every push, and the yaw
/// was left up to 171 degrees off (2026-12-22).
fn next_push(
    axes: &[Axis; 2],
    off: (f32, f32),
    last: Option<usize>,
) -> Option<(usize, (&'static str, u64))> {
    let order = match last {
        Some(0) => [1, 0],
        _ => [0, 1],
    };
    let off = [off.0, off.1];
    (order.into_iter()).find_map(|i| Some((i, axes[i].turn(off[i])?)))
}

/// Turn the camera until its look passes within [`NEAR`] of `target`, or
/// [`TURNS`] pushes are spent, each push with `held` held too (ZR, to
/// stay in aim: pushes back to back leave no frame between them, so a
/// hook doesn't fire). The look it ended on and the pushes made.
fn turn_to<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    (camera, held): (u64, Option<&str>),
    target: [f32; 3],
) -> Result<(View, usize)> {
    let mut axes = axes();
    let mut look = view(dev, camera)?;
    let mut last = None;
    for turn in 0..TURNS {
        let Some((i, (side, ms))) = next_push(&axes, look.off(target), last) else {
            return Ok((look, turn));
        };
        last = Some(i);
        match held {
            Some(held) => input.hold(&format!("{held}+{side}"), ms)?,
            None => input.hold(side, ms)?,
        }
        let now = view(dev, camera)?;
        let turned = match i {
            0 => (now.pitch - look.pitch).to_degrees(),
            _ => wrap(now.yaw - look.yaw).to_degrees(),
        };
        axes[i].learn(side, ms, turned);
        look = now;
    }
    Ok((look, TURNS))
}

/// A point [`FAR`] from the camera at `eye` along Link's bearing from
/// `link` to `at`, at the look's `pitch`: a look at it runs the way he
/// should face, its pitch kept.
fn along(eye: [f32; 3], pitch: f32, link: [f32; 3], at: [f32; 3]) -> [f32; 3] {
    let [ux, uz] = flat_dir(link, at);
    [
        eye[0] + ux * FAR,
        eye[1] + FAR * pitch.tan(),
        eye[2] + uz * FAR,
    ]
}

/// Turn Link to face `at` finer than the stick's eighths can: the right
/// stick turns the camera to look along his bearing to `at`, then a tap
/// ahead turns him the way it looks, as the stick goes by the camera.
pub fn face_fine<M: Memory, I: Input>(dev: &Dev<M>, input: &mut I, at: [f32; 3]) -> Result<()> {
    let camera = evidence::named(dev, actor::PLAYER_CAMERA)?
        .context("no camera actor in the game")?
        .at;
    let look = view(dev, camera)?;
    let ahead = along(look.at, look.pitch, dev.link()?, at);
    turn_to(dev, input, (camera, None), ahead)?;
    input.stick("up", TAP_MS)
}

/// Put `want` on ZR through the menu, a second time if the first missed:
/// the Longshot given over the Hookshot left the Items page's cursor on
/// the Deku Nuts, and the next give moved it to the Longshot (other
/// machine, 2026-12-02).
pub fn equip<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    want: Weapon,
) -> Result<()> {
    equip_with(dev, gd, input, want, false)
}

/// [`equip`], each give leaving Link's count as it was when `keep`.
pub(crate) fn equip_with<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    want: Weapon,
    keep: bool,
) -> Result<()> {
    for _ in 0..2 {
        gear::put_on(dev, gd, input, want.item(), keep)?;
        if gear::on_zr(dev, gd)? == want.ring() {
            return Ok(());
        }
    }
    let now = gear::on_zr(dev, gd)?;
    bail!("the menu put {now} on ZR, not {}", want.ring())
}

/// The weapon `item` (a name `give` or `--start` takes) is, if any.
pub fn weapon(item: &str) -> Option<Weapon> {
    let item = gear::named(item);
    Weapon::ALL.into_iter().find(|w| w.item().get() == item)
}

/// Aim `item` at `target` and fire, with the item put on ZR first unless
/// it's there, or without `item` whatever ZR holds.
pub fn aim<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
    target: &Target,
    item: Option<Weapon>,
) -> Result<Aimed> {
    let picked = target.picked(dev, romfs)?;
    let placed = picked.spot(dev, romfs, game)?;
    let which = picked.which();
    // Where it stands live when loaded: Morpha's nucleus moves, and every
    // aim at her placement shot at the same empty point (2026-12-07).
    let live = || -> Result<[f32; 3]> {
        let actor = (which.as_ref().map(|w| w.live(dev))).transpose()?.flatten();
        Ok(actor.map_or(placed, |a| a.pos))
    };
    let at = live()?;
    let held = Weapon::on_ring(&gear::on_zr(dev, gd)?);
    let item = match (item, held) {
        (Some(want), Some(held)) if want == held => want,
        (Some(want), _) => {
            equip(dev, gd, input, want)?;
            want
        }
        (None, Some(held)) => held,
        (None, None) => bail!("ZR holds nothing that fires: put a weapon on it first"),
    };
    let camera = evidence::named(dev, actor::PLAYER_CAMERA)?
        .context("no camera actor in the game")?
        .at;
    // Facing it first: the aim turns Link to the camera's yaw, and a big
    // turn by the stick alone swings the camera round him. A spell needs
    // no more.
    Drive::new(dev, input).face(at)?;
    input.press("ZL")?;
    // Near first, out of aim, where a gap between pushes costs nothing.
    if !item.cast() {
        turn_to(dev, input, (camera, None), at)?;
    }
    let at = live()?;
    // The evidence's first looks before aiming: in aim, a hook fires the
    // moment ZR is let go.
    let before = dev.link()?;
    let still = evidence::scene(dev)?;
    let mut watch = Watch::start(dev, gd)?;
    let scene = evidence::scene(dev)?;
    // What moves on its own (a rolling rock, an enemy) isn't the shot's.
    let busy = evidence::moved(&still, &scene, at, NEARBY);
    let ammo = |dev| {
        (item.ammo())
            .and_then(|a| gear::count(dev, gd, a.get()).transpose())
            .transpose()
    };
    let stocked = ammo(dev)?;
    // Then in aim, whose camera sits over Link's shoulder.
    let (look, turns) = match item.cast() {
        true => (view(dev, camera)?, 0),
        false => {
            input.hold("ZR", (ENTER * 1000.0) as u64)?;
            turn_to(dev, input, (camera, Some("ZR")), at)?
        }
    };
    let off = look.off(at);
    let reticle = match item.cast() {
        true => None,
        false => Some(reticle(dev, gd)?),
    };
    // A hook's tip is looked for between the tap and the flight.
    let (samples, flown) = match item.tip() {
        None => {
            let traced = trace::trace(dev, input, &item.steps(), item.flight(), None)?;
            (traced.samples, None)
        }
        Some(tip) => {
            let fire = trace::trace(dev, input, &item.steps(), 0.0, None)?;
            let looked = Instant::now();
            let mut seen = false;
            while !seen && looked.elapsed().as_secs_f32() < TIP {
                seen = flew(tip, &evidence::scene(dev)?);
            }
            let flight = [Step::Wait(item.flight())];
            let rest = trace::trace(dev, input, &flight, 0.0, None)?;
            (
                fire.samples.into_iter().chain(rest.samples).collect(),
                Some(seen),
            )
        }
    };
    let event = dev.busy()?;
    let fired = match flown {
        Some(seen) => Some(i32::from(seen)),
        // The switch fills the count back up, so it says nothing.
        None if dev.switches()?.resources => None,
        None => stocked.zip(ammo(dev)?).map(|(was, now)| was - now),
    };
    let changes = watch.changes()?;
    let after = evidence::scene(dev)?;
    let moved = (evidence::moved(&scene, &after, at, NEARBY).into_iter())
        .filter(|m| !busy.iter().any(|b| b.hash == m.hash))
        .map(|m| m.to_string())
        .collect();
    ensure!(!samples.is_empty(), "Link's position was never read");
    let nearest = (samples.iter())
        .map(|s| dist(s.at, at))
        .fold(f32::MAX, f32::min);
    // A target with no live actor of its own (a hook target is part of the
    // room) says nothing by being absent after.
    let seen = |w: &Which, all: &[actors::Actor]| all.iter().any(|a| w.is(a));
    let there = (which.filter(|w| seen(w, &scene))).map(|w| seen(&w, &after));
    let (flags, changed) = evidence::split(&changes);
    lower(dev, gd, input)?;
    Ok(Aimed {
        item,
        target: at,
        off,
        turns,
        pitch: look.pitch.to_degrees(),
        reticle,
        flags,
        changed,
        pulled: dist(before, at) - nearest,
        there,
        moved,
        event,
        fired,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapon_reads_as_the_command_line_writes_it() {
        zootr_game::world::same_words::<Weapon>();
    }

    /// A camera at `at` looking along `look` (a unit vector), with an
    /// upright frame round it.
    fn pose(at: [f32; 3], look: [f32; 3]) -> [f32; 12] {
        // Only the third column is read: minus the look.
        let mut p = [0.0; 12];
        p[..3].copy_from_slice(&at);
        p[5] = -look[0];
        p[8] = -look[1];
        p[11] = -look[2];
        p
    }

    #[test]
    fn the_look_is_minus_the_third_column() {
        // As read live: the camera above Link looking 70 degrees down, +Z.
        let raw = [
            -1.376, 104.923, -1.924, -1.0, 0.006, -0.002, 0.0, 0.342, 0.940, 0.006, 0.940, -0.342,
        ];
        let v = View::of(raw);
        assert!((v.pitch.to_degrees() + 70.0).abs() < 0.5, "{v:?}");
        assert!(v.yaw.to_degrees().abs() < 1.0, "{v:?}");
    }

    #[test]
    fn a_target_up_and_ahead_wants_the_look_raised() {
        let level = View::of(pose([0.0, 100.0, 0.0], [0.0, 0.0, 1.0]));
        let (up, side) = level.off([0.0, 110.0, 10.0]);
        assert!((up - 45.0).abs() < 0.01);
        assert!(side.abs() < 0.01);
        // To +X is a positive yaw, as Link's.
        let (_, side) = level.off([10.0, 100.0, 0.0]);
        assert!((side - 90.0).abs() < 0.01);
        // The short way round across the back.
        let back = View::of(pose([0.0; 3], [0.1f32.sin(), 0.0, -(0.1f32.cos())]));
        let (_, side) = back.off([-(0.1f32.sin()), 0.0, -(0.1f32.cos())]);
        assert!(side.abs() < 12.0, "{side}");
    }

    #[test]
    fn a_look_along_links_bearing_keeps_its_pitch() {
        // The camera behind and above Link, looking 20 degrees down.
        let (link, at) = ([0.0, 0.0, 0.0], [3.0, 1.0, 4.0]);
        let pitch = -20f32.to_radians();
        let eye = [0.5, 2.0, -3.0];
        let look = View {
            at: eye,
            pitch,
            yaw: 3f32.atan2(4.0),
        };
        let (up, side) = look.off(along(eye, pitch, link, at));
        assert!(up.abs() < 0.01 && side.abs() < 0.01, "{up} {side}");
    }

    #[test]
    fn an_axis_pushes_toward_the_turn_for_as_long_as_its_rate_says() {
        let [pitch, _] = axes();
        assert_eq!(pitch.turn(1.0), None);
        assert_eq!(pitch.turn(30.0), Some(("RUp", 500)));
        assert_eq!(pitch.turn(-30.0), Some(("RDown", 500)));
        assert_eq!(pitch.turn(1.5), Some(("RUp", SHORTEST)));
        assert_eq!(pitch.turn(200.0), Some(("RUp", LONGEST)));
    }

    #[test]
    fn a_stuck_pitch_leaves_the_yaw_its_turns() {
        let axes = axes();
        let behind = (4.7, -171.9);
        let first = next_push(&axes, behind, None).unwrap();
        assert_eq!(first.0, 0);
        let second = next_push(&axes, behind, Some(0)).unwrap();
        assert_eq!(second.0, 1, "the pitch had its turn");
        assert_eq!(next_push(&axes, behind, Some(1)).unwrap().0, 0);
        // One near enough takes no turn from the other.
        assert_eq!(next_push(&axes, (4.7, 0.5), Some(0)).unwrap().0, 0);
        assert_eq!(next_push(&axes, (0.5, 9.0), Some(1)).unwrap().0, 1);
        assert_eq!(next_push(&axes, (0.5, 0.5), None), None);
    }

    #[test]
    fn an_axis_learns_which_way_and_how_fast_it_turns() {
        let [_, mut yaw] = axes();
        // RLeft turned the yaw down 12 degrees in 200 ms: left is less.
        yaw.learn("RLeft", 200, -12.0);
        assert_eq!(yaw.turn(30.0), Some(("RRight", 500)));
        // Too small a turn to learn from.
        yaw.learn("RRight", 34, 0.2);
        assert_eq!(yaw.turn(-6.0), Some(("RLeft", 100)));
    }

    #[test]
    fn a_weapon_is_named_as_give_or_start_names_it() {
        assert_eq!(weapon("slingshot"), Some(Weapon::Slingshot));
        assert_eq!(weapon(item::LONGSHOT.get()), Some(Weapon::Longshot));
        assert_eq!(weapon("bow"), Some(Weapon::Bow));
        assert_eq!(weapon("dins-fire"), Some(Weapon::DinsFire));
        assert_eq!(weapon("deku-shield"), None);
    }

    #[test]
    fn each_weapon_is_known_by_its_ring_name() {
        for w in Weapon::ALL {
            assert_eq!(Weapon::on_ring(w.ring()), Some(w));
        }
        assert_eq!(Weapon::on_ring("Empty"), None);
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let names = gd.info("#bc32ce24").unwrap().choices;
        for w in Weapon::ALL {
            assert!(names.iter().any(|n| n == w.ring()), "{w:?}");
        }
    }

    #[test]
    fn a_hook_and_a_spell_fire_on_a_zr_tap_and_the_bow_on_x() {
        let hold = |b: &str, s| Step::Hold(b.into(), s);
        assert_eq!(Weapon::Longshot.steps(), [hold("ZR", FIRE)]);
        assert_eq!(Weapon::DinsFire.steps(), [hold("ZR", FIRE)]);
        assert_eq!(Weapon::Bow.steps(), [hold("ZR+X", FIRE), hold("ZR", 0.5)]);
    }

    /// Three runs read a hook's `fired` as null, whether or not it flew
    /// (2026-12-07): its tip, a live actor of its own, says.
    #[test]
    fn a_hook_is_seen_to_fire_by_its_tip_in_flight() {
        assert_eq!(Weapon::Hookshot.tip(), Some(actor::SHOOTABLE_HOOK));
        assert_eq!(Weapon::Longshot.tip(), Some(actor::SHOOTABLE_HOOK_LONG));
        for w in [Weapon::Bow, Weapon::Slingshot, Weapon::DinsFire] {
            assert_eq!(w.tip(), None, "{w:?}");
        }
        let tip = |name: &str| actors::Actor {
            at: 1,
            name: name.into(),
            pos: [0.0; 3],
            hash: None,
            model: None,
            hidden: Default::default(),
        };
        let flying = [tip("FakeEffect"), tip(actor::SHOOTABLE_HOOK.get())];
        assert!(flew(actor::SHOOTABLE_HOOK, &flying));
        assert!(!flew(actor::SHOOTABLE_HOOK_LONG, &flying));
        assert!(!flew(actor::SHOOTABLE_HOOK, &flying[..1]));
    }

    #[test]
    fn the_bow_and_the_slingshot_spend_ammo_the_others_none() {
        assert_eq!(Weapon::Bow.ammo(), Some(item::ARROW_NORMAL));
        assert_eq!(Weapon::Slingshot.ammo(), Some(item::DEKU_SEED));
        for w in [
            Weapon::Hookshot,
            Weapon::Longshot,
            Weapon::Boomerang,
            Weapon::DinsFire,
        ] {
            assert_eq!(w.ammo(), None, "{w:?}");
        }
    }

    #[test]
    fn a_pull_or_a_flag_or_a_gone_target_is_a_hit() {
        let aimed = |flags: Vec<String>, pulled, there| Aimed {
            item: Weapon::Bow,
            target: [0.0; 3],
            off: (0.0, 0.0),
            turns: 0,
            pitch: 0.0,
            reticle: Some("Bow".into()),
            flags,
            changed: vec![],
            pulled,
            there,
            moved: vec![],
            event: false,
            fired: None,
        };
        assert!(!aimed(vec![], 0.2, Some(true)).hit());
        assert!(aimed(vec!["FakeEye true".into()], 0.0, None).hit());
        assert!(aimed(vec![], 6.0, None).hit());
        assert!(aimed(vec![], 0.0, Some(false)).hit());
        let twice = Aimed {
            fired: Some(2),
            ..aimed(vec![], 0.0, None)
        };
        assert!(twice.to_string().contains("\nfired 2"));
        assert!(!aimed(vec![], 0.0, None).to_string().contains("fired"));
    }
}
