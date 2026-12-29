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

mod miss;

use std::fmt;
use std::thread::sleep;
use std::time::Instant;

use anyhow::{Result, bail, ensure};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::Dev;
use super::camera::{camera, turn_to, view};
use super::evidence::{self, Watch, Which};
use crate::gear;
use crate::live::{Memory, actors};
use crate::nav::drive::Drive;
use crate::nav::trace::{self, Step};
use crate::play::Input;
use crate::target::Target;
pub use miss::Miss;
use zootr_game::checks::xyz;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ActorName, ItemName, actor, item};
use zootr_game::saved::RETICLE;
use zootr_game::worded::Worded;

/// How long ZR is held to enter aim, and X to fire, in s.
const ENTER: f32 = 0.8;
const FIRE: f32 = 0.2;
/// How near the target a placed thing that moved counts, in m.
const NEARBY: f32 = 8.0;
/// How long a hook's tip is looked for once ZR lets it go, in s: it flies
/// out and back within about a second.
const TIP: f32 = 0.5;

zootr_game::worded! {
    /// An item that fires on ZR, or a spell cast on it.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum Weapon {
        Bow = "bow";
        Hookshot = "hookshot";
        Longshot = "longshot";
        Slingshot = "slingshot";
        Boomerang = "boomerang";
        #[serde(rename = "dins-fire")]
        DinsFire = "dins-fire";
        #[serde(rename = "light-arrows")]
        LightArrows = "light-arrows";
    }
}

impl Weapon {
    /// Its name in the ZR item's Enum ([`gear::on_zr`]).
    fn ring(self) -> &'static str {
        match self {
            Weapon::Bow => "Bow",
            Weapon::Hookshot => "Hookshot",
            Weapon::Longshot => "Longshot",
            Weapon::Slingshot => "SlingShot",
            Weapon::Boomerang => "Boomerang",
            Weapon::DinsFire => "DinFire",
            Weapon::LightArrows => "LightArrow",
        }
    }

    /// The one the ZR item's Enum names `name`.
    pub(crate) fn on_ring(name: &str) -> Option<Self> {
        let mut all = Self::ALL.iter().copied();
        all.find(|w| w.ring() == name)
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
            Weapon::LightArrows => item::ARROW_LIGHT,
        }
    }

    /// What each shot spends: arrows or seeds. A hook, the Boomerang and
    /// a spell (its magic isn't counted) spend nothing.
    pub fn ammo(self) -> Option<&'static ItemName> {
        match self {
            Weapon::Bow | Weapon::LightArrows => Some(item::ARROW_NORMAL),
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
            Weapon::Bow | Weapon::Slingshot | Weapon::LightArrows => 1.5,
        }
    }
}

/// [`RETICLE`]'s value out of aim.
const NO_RETICLE: &str = "None";

/// The reticle now.
fn reticle<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<String> {
    Ok(gd.name(dev.read(RETICLE)?))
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
    /// Why the actors' going says nothing ([`evidence::reloaded`]).
    pub reload: Option<String>,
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
    /// Why a hook caught nothing. None for a hit, and for any other weapon.
    pub miss: Option<Miss>,
}

impl Aimed {
    /// Whether the evidence says it hit: a flag changed, a hook pulled Link
    /// a metre or more, the target is gone, something near it moved or an
    /// event started. A hook hits only by what it latched onto: a pull, the
    /// target gone or something near it moved. A flag or an event alone
    /// was another thing's: a guard's flag flipped as a hook fired that
    /// never pulled Link (2026-12-06).
    pub fn hit(&self) -> bool {
        if self.reload.is_some() {
            return false;
        }
        let latched = self.pulled >= 1.0 || self.there == Some(false) || !self.moved.is_empty();
        latched || (!self.item.hook() && (self.event || !self.flags.is_empty()))
    }

    /// Why nothing says it hit after a map load, else why a hook caught
    /// nothing.
    pub fn why(&self) -> Option<String> {
        self.reload.clone().or_else(|| self.miss.map(Miss::said))
    }
}

impl fmt::Display for Aimed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = match (&self.reload, self.hit()) {
            (Some(_), _) => "can't tell",
            (None, true) => "hit",
            (None, false) => "no sign of a hit",
        };
        writeln!(f, "aim {:?} at {}: {word}", self.item, xyz(self.target))?;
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

/// Put `want` on ZR through the menu, a second time if the first missed:
/// the Longshot given over the Hookshot left the Items page's cursor on
/// the Deku Nuts, and the next give moved it to the Longshot (other
/// machine, 2026-12-02).
fn equip<M: Memory, I: Input>(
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

/// The weapon `item` is, if any.
pub fn weapon(item: &ItemName) -> Option<Weapon> {
    let mut all = Weapon::ALL.iter().copied();
    all.find(|w| w.item() == item)
}

/// Aim `item` at `target` and fire, with the item put on ZR first unless
/// it's there, or without `item` whatever ZR holds.
pub fn aim<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    romfs: &Romfs,
    target: &Target,
    item: Option<Weapon>,
) -> Result<Aimed> {
    let picked = target.picked(dev, romfs)?;
    let placed = picked.spot(dev, romfs)?;
    let which = picked.which();
    let live = || picked.now(dev, placed);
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
    let camera = camera(dev)?;
    // Facing it first: the aim turns Link to the camera's yaw, and a big
    // turn by the stick alone swings the camera round him. A spell needs
    // no more.
    Drive::new(dev, input).face(at)?;
    input.press("ZL")?;
    // Near first, out of aim, where a gap between pushes costs nothing.
    if !item.cast() {
        turn_to(&|| view(dev, camera), input, None, at, &sleep)?;
    }
    let at = live()?;
    // The evidence's first looks before aiming: in aim, a hook fires the
    // moment ZR is let go.
    let before = dev.link()?;
    let map = dev.map()?;
    let still = evidence::scene(dev)?;
    let mut watch = Watch::start(dev, gd)?;
    let scene = evidence::scene(dev)?;
    // What moves on its own (a rolling rock, an enemy) isn't the shot's.
    let busy = evidence::moved(&still, &scene, at, NEARBY);
    let ammo = |dev| {
        (item.ammo())
            .and_then(|a| gear::count(dev, gd, a).transpose())
            .transpose()
    };
    let stocked = ammo(dev)?;
    // Then in aim, whose camera sits over Link's shoulder.
    let (look, turns) = match item.cast() {
        true => (view(dev, camera)?, 0),
        false => {
            input.hold("ZR", (ENTER * 1000.0) as u64)?;
            turn_to(&|| view(dev, camera), input, Some("ZR"), at, &sleep)?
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
    let reload = evidence::reloaded(dev, &map)?;
    let moved = (evidence::moved(&scene, &after, at, NEARBY).into_iter())
        .filter(|m| reload.is_none() && !busy.iter().any(|b| b.hash == m.hash))
        .map(|m| m.to_string())
        .collect();
    ensure!(!samples.is_empty(), "Link's position was never read");
    let nearest = (samples.iter())
        .map(|s| dist(s.at, at))
        .fold(f32::MAX, f32::min);
    // A target with no live actor of its own (a hook target is part of the
    // room) says nothing by being absent after.
    let seen = |w: &Which, all: &[actors::Actor]| all.iter().any(|a| w.is(a));
    let there = (which.filter(|w| reload.is_none() && seen(w, &scene))).map(|w| seen(&w, &after));
    let (flags, changed) = evidence::split(&changes);
    lower(dev, gd, input)?;
    let mut aimed = Aimed {
        item,
        target: at,
        off,
        turns,
        pitch: look.pitch.to_degrees(),
        reticle,
        flags,
        changed,
        // Positions in another map's frame measure no pull.
        pulled: match reload {
            None => dist(before, at) - nearest,
            Some(_) => 0.0,
        },
        there,
        reload,
        moved,
        event,
        fired,
        miss: None,
    };
    if item.hook() && aimed.reload.is_none() && !aimed.hit() {
        let shot = (before, &picked, at);
        aimed.miss = Some(miss::read(dev, romfs, shot, item == Weapon::Longshot)?);
    }
    Ok(aimed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapon_reads_as_the_command_line_writes_it() {
        zootr_game::world::same_words::<Weapon>();
    }

    #[test]
    fn a_weapon_is_named_as_give_or_start_names_it() {
        assert_eq!(weapon(&gear::named("slingshot")), Some(Weapon::Slingshot));
        assert_eq!(weapon(item::LONGSHOT), Some(Weapon::Longshot));
        assert_eq!(weapon(&gear::named("bow")), Some(Weapon::Bow));
        assert_eq!(
            weapon(&gear::named("light-arrows")),
            Some(Weapon::LightArrows)
        );
        assert_eq!(weapon(&gear::named("dins-fire")), Some(Weapon::DinsFire));
        assert_eq!(weapon(item::WEAPON_SHIELD_DEKU), None);
    }

    #[test]
    fn each_weapon_is_known_by_its_ring_name() {
        for &w in Weapon::ALL {
            assert_eq!(Weapon::on_ring(w.ring()), Some(w));
        }
        assert_eq!(Weapon::on_ring("Empty"), None);
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let names = gd
            .info(&zootr_game::saved::ZR_ADULT.to_string())
            .unwrap()
            .choices;
        for &w in Weapon::ALL {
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
            reload: None,
            moved: vec![],
            event: false,
            fired: None,
            miss: None,
        };
        assert!(!aimed(vec![], 0.2, Some(true)).hit());
        assert!(aimed(vec!["FakeEye true".into()], 0.0, None).hit());
        assert!(aimed(vec![], 6.0, None).hit());
        assert!(aimed(vec![], 0.0, Some(false)).hit());
        let left = Aimed {
            reload: Some("Link went to FakeHill".into()),
            ..aimed(vec!["FakeEye true".into()], 6.0, None)
        };
        assert!(!left.hit(), "a map load is no hit");
        assert!(left.to_string().contains("Link went to FakeHill"), "{left}");
        let twice = Aimed {
            fired: Some(2),
            ..aimed(vec![], 0.0, None)
        };
        assert!(twice.to_string().contains("\nfired 2"));
        assert!(!aimed(vec![], 0.0, None).to_string().contains("fired"));
    }
}
