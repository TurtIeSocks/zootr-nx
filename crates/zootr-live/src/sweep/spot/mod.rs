//! Sweeping one spot: set it up, trigger it, see it through (with the
//! judge when it doesn't resolve by itself), and give a verdict.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use super::judge::{Answer, Judge, Look, TURNS};
use super::melody;
use super::plan::{Blow, Planned, Trigger, stand};
use super::ticks::Ticks;
use super::verdict::{Evidence, Kill, Swept, Verdict};
use super::watch::{
    MESSAGE, Watch, got_other, mismatch, named, now, pouch_table, swapped, unfired, wielded,
};
use super::wield::{self, Wield};
use crate::dev::calm::calmly;
use crate::dev::hold::{held, preset};
use crate::dev::{Dev, Place, Quarry, poll};
use crate::gear;
use crate::live;
use crate::nav::act::{Touch, Used};
use crate::nav::drive::Drive;
use crate::nav::{self, here};
use crate::play::Input;
use zootr_derive::nav::{self as graphs, kinds};
use zootr_edits::carpenters::guards;
use zootr_edits::{fairies, fish, shops};
use zootr_game::gamedata::{GameData, got_flag, got_key};
use zootr_game::known::{AreaName, FlagName, ItemName, MapName, flag, item};
use zootr_game::names::slug;
use zootr_game::savefile::Change;
use zootr_logic::holders::signs;

mod arrive;
mod blow;
mod cut;
mod drop;
mod fairy;
mod foe;
mod giver;
mod hive;
mod pond;

pub use arrive::gone;
pub(super) use arrive::{arrival, press_through, quiet, teleport};
use drop::neighbour;
use giver::stopped_at;

/// How long the harness presses through an event by itself before the
/// judge is asked.
pub(super) const ALONE: Duration = Duration::from_secs(12);
/// Link's rupees, and what a spot that sells fills them to: past any
/// wallet's size, which the game lets stand, so the dearest offering, 500,
/// is met without a wallet upgrade.
pub(super) const RUPEES: (&FlagName, &str) = (flag::PLAYER_STATUS_CURRENT_RUPEE, "999");
/// How long an event may run on after the judge's turns before it counts
/// as a stall.
const FINISH: Duration = Duration::from_secs(90);
/// How long a spot with no event may go before it counts as not started.
const IDLE: Duration = Duration::from_secs(3);
/// How long the game gets to calm down before a spot starts.
const CALM: Duration = Duration::from_secs(15);
pub(super) const BEAT: Duration = Duration::from_millis(1000);
/// Between a song's notes: a lesson takes them at this pace.
const NOTE: Duration = Duration::from_millis(600);
/// How long an event takes to bring the ocarina out before it takes notes.
const OCARINA: Duration = Duration::from_millis(3000);
/// How long an event its sensor starts gets to begin once Link steps in.
const STEP_IN: Duration = Duration::from_secs(5);
/// How many beats of A `finish` presses between songs.
const ENCORE: usize = 5;
/// How many still beats end an event: one that goes on in another map leaves
/// a gap before its load and after.
const STILL: usize = 5;
/// How far from the holder a spot's foes are looked for, and how long
/// their latch gets to set once they're beaten.
const FOES_WITHIN: f32 = 60.0;
const LATCH: Duration = Duration::from_secs(10);
/// How pressing through a spot's event went. It isn't the verdict, which
/// comes from what changed in GameData: only a broken event stands over
/// that.
pub(super) enum Step {
    /// The event ended, by landing the item or otherwise.
    Ended,
    /// The event broke: a stall, or a bug the judge named.
    Broke(Verdict),
    /// Still going: the judge takes over.
    Unresolved,
}

impl Step {
    /// Broke as a stall when the event `still` plays once pressed
    /// through, else ended.
    pub(super) fn stalled(still: bool) -> Self {
        match still {
            true => Step::Broke(Verdict::Stall),
            false => Step::Ended,
        }
    }
}

/// What a spot is swept with.
pub struct Sweeper<'a, I, J> {
    pub dev: &'a Dev,
    pub romfs: &'a Romfs,
    pub gd: &'a GameData,
    pub input: &'a mut I,
    pub judge: &'a mut J,
    pub places: &'a BTreeSet<Place>,
    /// Where this spot's shots go.
    pub dir: &'a Path,
    /// What ticks each of the seed's checks, for a sweep that judges them.
    pub(super) ticks: Option<&'a Ticks>,
    /// The holder has given its item already, and should give nothing.
    pub spent: bool,
}

/// The GameData values a spot holds through its teleport's load: its
/// trigger's ready values, then each quest step it needs, as the step's save
/// copy `Step_<challenge>`. Gates read that copy (a keeper's presence). The
/// copy is one write held through the load, where a step run through the
/// quest system is an event of its own.
pub(super) fn presets(p: &Planned) -> Vec<String> {
    let saved = (p.trigger.steps().iter()).map(|(c, s)| zootr_ids::steps::at(c, s));
    p.trigger.ready().iter().cloned().chain(saved).collect()
}

/// How far from the holder a warp beside it can leave Link: farther, with
/// nothing started and no step taken, and the warp voided him out.
const VOIDED: f32 = 6.0;

/// Whether `use` gave up because its warp didn't hold: Link fell and came
/// back where he entered the map, tens of metres off.
fn voided(used: &Used) -> bool {
    matches!(used.result, Touch::Nothing)
        && used.went.legs == 0
        && used.went.left.is_some_and(|left| left > VOIDED)
}

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Sweep `p`, named `name` in the report.
    pub fn sweep(&mut self, p: &Planned, name: &str) -> Swept {
        let mut evidence = Evidence::default();
        // The `IsGet` flags Link held, taken away for the spot.
        let mut taken = Vec::new();
        let verdict = match &p.trigger {
            Trigger::Skip(why) => Verdict::NotSwept(why.clone()),
            _ => self
                .run(p, name, &mut taken, &mut evidence)
                .unwrap_or_else(|e| match gone(&e) {
                    true => Verdict::Crash(format!("{e:#}")),
                    false => Verdict::SetupFailed(format!("{e:#}")),
                }),
        };
        if !matches!(
            verdict,
            Verdict::Pass | Verdict::NotSwept(_) | Verdict::Crash(_)
        ) {
            self.shot(p, name, "end", &mut evidence);
            // A spot that failed may have given nothing back.
            for flag in taken {
                if let Err(e) = self.dev.game().set(flag, "true") {
                    let note = format!("an item's flag wasn't put back: {e:#}");
                    evidence.notes.push(note);
                }
            }
        }
        if fish::is_holder(&p.spot.holder)
            && !matches!(verdict, Verdict::NotSwept(_) | Verdict::Crash(_))
            && let Err(e) = self.hand_back()
        {
            evidence.notes.push(format!("{e:#}"));
        }
        Swept { verdict, evidence }
    }

    fn run(
        &mut self,
        p: &Planned,
        name: &str,
        taken: &mut Vec<u32>,
        evidence: &mut Evidence,
    ) -> Result<Verdict> {
        let item = ItemName::of(&p.spot.item);
        let watch = Watch::new(self.gd, &pouch_table(self.romfs)?, &item)?;
        self.calm()?;
        // A holder under water leaves the Iron Boots on while its event plays.
        // Off now, before setup can make Link a child, who can't change them.
        gear::wear(self.dev, self.gd, &mut *self.input, false)?;
        if let Trigger::Open { steps, .. } = &p.trigger {
            for (challenge, step) in steps {
                self.calmly(|dev| dev.step(challenge, step))?;
            }
        }
        // Held through the teleport's load, which clears them, and not a
        // moment before: Link still stands by the last spot, where they can
        // start a scene. Once more after, naming any the load still cleared.
        super::clock::set(self.dev, p)?;
        let unset = !self.latched(&presets(p))?;
        self.setup(p, self.spent || unset)?;
        let cleared = self.ready(p)?;
        self.calm()?;
        if let Some(way) = stand::by_way_of(p.spot.hash) {
            self.calmly(|dev| dev.warp(way))?;
        }
        if let Trigger::Open {
            first: Some(event), ..
        } = &p.trigger
        {
            self.play(event, evidence)?;
            self.calm()?;
        }
        if let Trigger::Open {
            map,
            at,
            foes,
            latch,
            ..
        } = &p.trigger
            && !foes.is_empty()
            && let Some(verdict) = self.beat(p, map, *at, foes, latch, evidence)?
        {
            return Ok(verdict);
        }
        let dev = self.dev;
        let game = dev.game();
        if pays(p) {
            game.set(live::hash(RUPEES.0)?, RUPEES.1)?;
        }
        // Before the watch, so what he's handed or pays for it never reads
        // as what landed.
        self.arm(p)?;
        // Link may own it from an earlier spot or round: take it away.
        for &flag in &watch.flags {
            match now(dev, self.gd, flag)?.as_str() {
                "true" => taken.push(flag),
                "?" => continue,
                _ => {}
            }
            game.set(flag, "false")?;
        }
        game.set(watch.message, "")?;
        let was = live::snapshot(game, dev.global())?;
        let ticks = self.ticks;
        let got = |values: &[_]| ticks.map(|t| t.got(dev, values)).transpose();
        let was_got = got(&was)?;
        let before = watch.read(self.dev, self.gd)?;
        let landed = |s: &Self| Ok::<_, anyhow::Error>(watch.read(s.dev, s.gd)? != before);
        let dropped = match p.trigger {
            Trigger::Open {
                beat: Some(Blow::Shot),
                face,
                ..
            } => {
                let under = self.shoot(p, face, name, evidence)?;
                Some((under, drop::DROPPED))
            }
            Trigger::Open {
                beat: Some(by @ (Blow::Bomb | Blow::Hammer)),
                face,
                ..
            } => {
                self.shatter(p, by, face, name, evidence)?;
                Some((face, drop::DROPPED))
            }
            Trigger::Open {
                beat: Some(Blow::Lift),
                face,
                ..
            } => {
                self.lift(p, face, name, evidence)?;
                Some((face, drop::DROPPED))
            }
            Trigger::Open {
                beat: Some(Blow::Stick),
                face,
                ..
            } => {
                self.lure(p, face, name, evidence)?;
                Some((face, drop::DROPPED))
            }
            Trigger::Open {
                beat: Some(by),
                at,
                face,
                ..
            } => {
                let fell = self.fight(p, by, (at, face), name, evidence)?;
                Some((fell, foe::reach(&p.spot)))
            }
            Trigger::Open {
                broken: true, face, ..
            } => {
                self.trigger(p, name, evidence)?;
                Some((face, drop::DROPPED))
            }
            _ => {
                self.trigger(p, name, evidence)?;
                None
            }
        };
        if let Some(near) = dropped {
            self.fetch(&p.spot, near, &landed, evidence)?;
        }
        let mut step = match &p.trigger {
            Trigger::Talk { face, .. } if shops::is_holder(&p.spot.holder) => {
                self.buy(&watch, *face, evidence)?
            }
            _ => self.alone(&landed)?,
        };
        // Breaking it can start a talk that isn't the get's, and its item
        // lies where it fell: Goron City's stick pot (other machine,
        // 2026-12-30).
        if let (Step::Unresolved, Some(near)) = (&step, dropped) {
            self.finish("B", None)?;
            self.fetch(&p.spot, near, &landed, evidence)?;
            step = self.alone(&landed)?;
        }
        let mut lesson = None;
        if let Step::Unresolved = step {
            (step, lesson) = self.judged(p, name, &landed, evidence)?;
        }
        let now = live::snapshot(game, dev.global())?;
        let now_got = got(&now)?;
        let mut changes = live::changes(self.gd, &was, &now, |_| true);
        // A shop may sell Blue Fire or a hammer, so only one wielded is ours.
        let lent = match &p.trigger {
            Trigger::Open { wield: Some(w), .. } => Some(w.item),
            t => t.given().filter(|i| !watch.items.contains(i)),
        };
        let dived = (gear::DIVING.into_iter()).filter(|i| !watch.items.contains(i));
        for item in lent.into_iter().chain(dived) {
            changes.retain(|c| !wielded(c, item));
        }
        let cleared_lines = (cleared.iter()).map(|f| format!("{f} cleared by the map load"));
        evidence.changes = cleared_lines
            .chain(changes.iter().map(|c| format!("{} {}", c.name, c.change)))
            .collect();
        let verdict = match self.classify(p, &watch, &changes, step) {
            Verdict::Nothing if ticks.is_some() && self.spare(p, &watch, taken) => Verdict::Pass,
            verdict => verdict,
        };
        // Learned only now: what landed may have been another item.
        if let (Verdict::Pass, Some(lesson)) = (&verdict, lesson)
            && let Err(e) = self.judge.learn(&lesson)
        {
            eprintln!("    {name}: the lesson wasn't kept: {e:#}");
        }
        if let (Verdict::Pass, Trigger::Open { face, .. }) = (&verdict, &p.trigger)
            && signs::is_cut(&p.spot.holder)
            && let Some(why) = self.cut_down(p, name, *face, &watch, evidence)?
        {
            return Ok(Verdict::Bug(why));
        }
        let odd = (ticks.zip(was_got.zip(now_got)))
            .and_then(|(ticks, (was, now))| ticks.odd(p.spot.hash, &was, &now, p.trigger.foes()));
        match (verdict, odd) {
            (Verdict::Pass | Verdict::Substituted(_), Some(odd)) => Ok(odd),
            (verdict, _) => Ok(verdict),
        }
    }

    /// Whether `p` dropped a Zora Tunic and Link had one, whose flag is among
    /// the `taken`: the game shows no window for it, only its check's tick.
    fn spare(&self, p: &Planned, watch: &Watch, taken: &[u32]) -> bool {
        let tunic = item::ARMOR_ADULT_ZORA;
        let had = watch.items.contains(tunic) && taken.contains(&got_key(tunic));
        had && !self.spent && p.trigger.drops()
    }

    /// The spot's verdict, from what `changes` show landed, unless `step`
    /// broke the event.
    fn classify(&self, p: &Planned, watch: &Watch, changes: &[Change], step: Step) -> Verdict {
        let (wanted, items) = (watch.names(self.gd), &watch.items);
        let windowed = !p.trigger.drops();
        let item_named = named(changes);
        let ours = changes
            .iter()
            .any(|c| c.name != MESSAGE && wanted.contains(&c.name))
            || item_named.as_ref().is_some_and(|n| items.contains(n));
        let other = got_other(changes, &wanted, windowed);
        let unfired = || unfired(self.dev, self.gd, &watch.item).unwrap_or(false);
        let swap = item_named.filter(|n| swapped(&watch.item, n) && unfired());
        let next_door = match (&p.trigger, &other) {
            (Trigger::Open { near, .. }, Some(c)) => neighbour(self.romfs, near, c),
            _ => None,
        };
        let substitute = (swap.map(|i| Verdict::Substituted(i.to_string())))
            .or_else(|| next_door.map(|i| Verdict::Neighbour(i.to_string())));
        let odd = windowed
            .then(|| mismatch(watch, &wanted, changes))
            .flatten();
        if !matches!(step, Step::Broke(_))
            && let Some(why) = odd
        {
            return Verdict::Mismatch(why);
        }
        match (step, ours, substitute, other) {
            (Step::Broke(v), ..) => v,
            (_, true, ..) => Verdict::Pass,
            (_, _, Some(v), _) => v,
            (_, _, _, Some(c)) => Verdict::WrongItem(c.to_string()),
            _ => Verdict::Nothing,
        }
    }

    /// [`calmly`] with this spot's game.
    fn calmly<T>(&mut self, ask: impl Fn(&Dev) -> Result<T>) -> Result<T> {
        let dev = self.dev;
        calmly(self, |_| ask(dev), |s| s.calm())
    }

    /// [`quiet`] with this spot's game.
    fn calm(&mut self) -> Result<()> {
        quiet(self.dev, &mut *self.input)
    }

    /// Sets the spot's [`presets`], and names those that weren't set.
    /// A map load clears a scrub's seller flag, and the scrub reads it once,
    /// as it spawns: the Shadow Temple scrub set after the load still shot
    /// Link, and one set all through the load sold (Mac, 2026-11-13).
    fn ready(&self, p: &Planned) -> Result<Vec<String>> {
        self.hold(&presets(p))
    }

    /// Sets each entry, and names those that weren't set.
    fn hold(&self, entries: &[String]) -> Result<Vec<String>> {
        held(self.dev, entries, |entry| Ok(self.differs(entry)?.2))
    }

    /// The hash and value of the preset `entry`, and whether the game
    /// holds another value there.
    fn differs<'e>(&self, entry: &'e str) -> Result<(u32, &'e str, bool)> {
        let (name, value) = preset(entry);
        let hash = live::hash(name)?;
        Ok((hash, value, self.dev.game().get(self.gd, hash)? != value))
    }

    /// Whether Link holds `item`.
    fn holds(&self, item: &ItemName) -> Result<bool> {
        let hash = live::hash(&got_flag(item))?;
        Ok(self.dev.game().get(self.gd, hash)? == "true")
    }

    /// The song a cow wants, the item a giver takes or the card the guards
    /// want, then the map: loaded again when Link is already in it but
    /// `reload`, since a preset that wasn't set yet (a raised chest's flag,
    /// a scrub's seller flag) is read only as the map spawns. Quest
    /// steps are [`presets`].
    fn setup(&mut self, p: &Planned, reload: bool) -> Result<()> {
        // The ocarina plays only the songs in Link's songbook: a cow didn't
        // know Epona's Song until the game granted it (Mac, 2026-11-14). A
        // given item is the game's own grant for the same reason.
        if let Some(item) = p.trigger.given() {
            let gd = self.gd;
            self.calmly(|dev| dev.give_item(gd, item, 1))?;
        }
        // Held before the teleport, so the map change stands the guards
        // down as it would in a seed.
        if let Some(card) = guards::guard_card(&AreaName::of(&p.spot.area), p.trigger.steps())
            && !self.holds(card)?
        {
            let gd = self.gd;
            self.calmly(|dev| dev.give_item(gd, card, 1))?;
        }
        let Some(map) = p.trigger.map() else {
            return Ok(());
        };
        let here = self.dev.state()?;
        if !reload && here.map == *map && p.child.is_none_or(|c| c == here.child) {
            return Ok(());
        }
        self.reload(p, map, &[])
    }

    /// Load `map` from its arrival point, holding the spot's [`presets`]
    /// and `more` through the load. It goes, then lands with its writes,
    /// and writes nothing before the go: a second order to
    /// [`Dev::go_holding`]'s, on purpose.
    fn reload(&mut self, p: &Planned, map: &MapName, more: &[String]) -> Result<()> {
        let place =
            arrival(self.places, map).with_context(|| format!("no arrival point in {map}"))?;
        teleport(self.dev, &mut *self.input, &place, p.child)?;
        let held = [presets(p), more.to_vec()].concat();
        let dev = self.dev;
        dev.land_holding(map, || self.hold(&held).map(drop))
    }

    /// Beat the spot's `foes` for real from `at` beside its holder, so
    /// their own deaths run, then wait for `latch`. When a kill doesn't
    /// take, `latch` is written and the map loaded again, as before real
    /// kills.
    fn beat(
        &mut self,
        p: &Planned,
        map: &MapName,
        at: [f32; 3],
        foes: &[u64],
        latch: &[String],
        evidence: &mut Evidence,
    ) -> Result<Option<Verdict>> {
        self.calmly(|dev| dev.warp(at))?;
        let mut died = true;
        for &foe in foes {
            match self.dev.slay(
                self.romfs,
                &Quarry::Placement(foe),
                FOES_WITHIN,
                crate::dev::BUDGET,
            ) {
                Ok(slain) => died &= slain.0.iter().all(|s| s.fate.beaten()),
                Err(e) if gone(&e) => return Err(e),
                Err(e) => {
                    evidence.notes.push(format!("beating {foe}: {e:#}"));
                    died = false;
                }
            }
        }
        self.calm()?;
        if !died {
            evidence.kill = Some(Kill::LatchedNotKilled);
            self.reload(p, map, latch)?;
            return Ok(None);
        }
        if poll(LATCH, BEAT, || self.latched(latch))? {
            evidence.kill = Some(Kill::Killed);
            return Ok(None);
        }
        Ok(Some(Verdict::DiedNoLatch(latch.join(", "))))
    }

    /// Whether every entry already holds its value.
    fn latched(&self, entries: &[String]) -> Result<bool> {
        for entry in entries {
            if self.differs(entry)?.2 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Where a shot of the try `name` tagged `tag` goes: `NAME-TAG.png`
    /// beside the spot's other shots, so a second try keeps the first's.
    /// Spots can share a name (a field's pots are all "Blue Rupee"), so the
    /// placement's hash keeps each one's frames apart.
    fn frame(&self, p: &Planned, name: &str, tag: impl std::fmt::Display) -> PathBuf {
        self.dir
            .join(format!("{}-{}-{tag}.png", slug(name), p.spot.hash))
    }

    /// Save a shot of the game as [`Self::frame`], when the game gives one.
    fn shot(&mut self, p: &Planned, name: &str, tag: &str, evidence: &mut Evidence) {
        let shot = self.frame(p, name, tag);
        if self.input.shot(&shot).is_ok() {
            evidence.shots.push(shot);
        }
    }

    /// Open, talk or play: whatever starts the spot's event. A holder is
    /// used as `zootr dev use` does, from a warp near it.
    fn trigger(&mut self, p: &Planned, name: &str, evidence: &mut Evidence) -> Result<()> {
        let (at, face, here, halt, sides) = match &p.trigger {
            Trigger::Open {
                at, face, sides, ..
            } => (*at, *face, false, None, sides.as_slice()),
            Trigger::Talk {
                at,
                face,
                counter,
                halt,
                ..
            } => (*at, *face, *counter || halt.is_some(), *halt, &[][..]),
            Trigger::Play {
                event, melody, at, ..
            } => {
                let at = stand::at(p.spot.hash).or(*at);
                return self.start_play(event, *melody, at, evidence);
            }
            Trigger::Skip(_) => return Ok(()),
        };
        if let Some(halt) = &halt {
            // He only comes to his spot while Link is by it.
            self.calmly(|dev| dev.warp(at))?;
            self.halt(halt)?;
        }
        if fish::is_holder(&p.spot.holder) {
            self.fish(evidence)?;
            self.shot(p, name, "use", evidence);
            return Ok(());
        }
        if fairies::is_holder(&p.spot.holder) {
            self.calmly(|dev| dev.warp(at))?;
            self.touch(p.spot.hash, evidence)?;
            self.shot(p, name, "use", evidence);
            return Ok(());
        }
        // A rupee or a heart lying out has no way of its own to be used.
        let lying = kinds::kind_of(&p.spot.holder).is_none() && kinds::is_pickup(&p.spot.holder);
        if lying {
            let at = stand::at(p.spot.hash).unwrap_or(at);
            self.calmly(|dev| dev.warp(at))?;
            self.pick_up(&p.spot, face, evidence)?;
            self.shot(p, name, "use", evidence);
            return Ok(());
        }
        let level = here::level(self.dev, self.romfs)?;
        let graph = level.graph();
        let holder = match &halt {
            Some(halt) => stopped_at(&level, halt, face)?,
            None => level.standing_at(face)?.clone(),
        };
        let picked = stand::at(p.spot.hash);
        let ((holder, at), here) = match picked {
            Some(at) => ((holder, at), true),
            None => (self.strayed(p, &graph, holder, at)?, here),
        };
        let holder = &holder;
        // Up on a pillar: stand on it and take it from there.
        let aloft = graphs::aloft(&graph, holder);
        let spots = match (aloft, here) {
            (true, _) => vec![holder.pose.at],
            (false, true) => vec![at],
            (false, false) => graphs::landings(&graph, holder, at, p.side, sides),
        };
        let stay = here || aloft;
        for (i, &at) in spots.iter().enumerate() {
            // Under water, Link uses it from the surface over it: a plane's,
            // or wherever a warp into water put him back up.
            let drained = matches!(&p.trigger, Trigger::Open { first: Some(_), .. });
            let over = graph.above(at).filter(|_| !drained);
            self.calmly(|dev| dev.warp(over.unwrap_or(at)))?;
            let under = over.is_some() || arrive::floats(self.dev, at, drained)?;
            if let Trigger::Open { wield: Some(w), .. } = &p.trigger {
                self.wield(w, p, name, evidence)?;
            }
            // After a warp the game's heading can say he faces a giver while
            // his back is to them: the carpet merchant (other machine,
            // 2026-12-30).
            if picked.is_some() || halt.is_some() {
                nav::act::square_up(self.dev, &mut *self.input, holder.pose.at)?;
            }
            let shot = self.frame(p, name, "use");
            let mut drive = Drive::new(self.dev, &mut *self.input);
            drive.side = p.side;
            drive.then = sides.to_vec();
            drive.here = stay;
            let used = match under {
                true => nav::sink::touch_under(&mut drive, self.gd, &graph, holder, shot)?,
                false => drive.touch(&graph, holder, shot)?,
            };
            evidence.shots.extend(used.shot.clone());
            let again = match &used.result {
                _ if voided(&used) => Some("the warp beside it didn't hold"),
                Touch::Nothing if !self.answered(p)? && self.untouched(p, holder, face)? => {
                    Some("nothing came of it")
                }
                _ => None,
            };
            evidence.used = Some(used);
            let Some(why) = again.filter(|_| i + 1 < spots.len()) else {
                break;
            };
            eprintln!("    {name}: {why}, another side");
        }
        if let Trigger::Talk {
            then: Some(button), ..
        } = &p.trigger
        {
            self.after_talk(button)?;
        }
        Ok(())
    }

    /// Start a play spot's `event`, by Link's step at `at` when it starts
    /// it, then play its `melody` once the ocarina is out.
    fn start_play(
        &mut self,
        event: &str,
        melody: Option<&ItemName>,
        at: Option<[f32; 3]>,
        evidence: &mut Evidence,
    ) -> Result<()> {
        if !self.step_in(at)? {
            self.play(event, evidence)?;
        }
        if let Some(song) = melody {
            sleep(OCARINA);
            self.perform(song)?;
        }
        Ok(())
    }

    /// Wield `w`: give its item, put it on ZR from the Items screen, face
    /// what it acts on and press ZR, then stand on the switch it frees.
    /// Out of reach of that, Link warps beside it first, and back after.
    fn wield(&mut self, w: &Wield, p: &Planned, name: &str, evidence: &mut Evidence) -> Result<()> {
        self.equip(w.item)?;
        let here = self.dev.link()?;
        let far = dist(here, w.on) > wield::REACH;
        if far {
            self.calmly(|dev| dev.warp(wield::beside(w.on, here)))?;
        }
        // A pour facing away empties the bottle and leaves the ice.
        Drive::new(self.dev, &mut *self.input).face(w.on)?;
        self.input.press("ZR")?;
        sleep(w.after);
        self.shot(p, name, "wield", evidence);
        if let Some(switch) = w.press {
            self.calmly(|dev| dev.warp(switch))?;
            sleep(wield::PRESSED);
        }
        if far || w.press.is_some() {
            self.calmly(|dev| dev.warp(here))?;
        }
        Ok(())
    }

    /// Give `item` and press it in the menu, once no event plays.
    fn equip(&mut self, item: &'static ItemName) -> Result<()> {
        self.calm()?;
        gear::equip(self.dev, self.gd, &mut *self.input, item)
    }

    /// Talk, A through it, then press `button`: what the giver waits for
    /// once the talk ends. `use` can stop short of a giver up on a step,
    /// "A Talk" showing, so A opens the talk when it hasn't started.
    fn after_talk(&mut self, button: &str) -> Result<()> {
        if !self.dev.state()?.event {
            self.input.press("A")?;
            sleep(BEAT);
        }
        self.finish("A", None)?;
        self.input.press(button)
    }

    /// Press A through the event alone, for [`ALONE`]: ended when it lands
    /// and the event ends, else unresolved for the judge to go on.
    fn alone(&mut self, landed: &impl Fn(&Self) -> Result<bool>) -> Result<Step> {
        let start = Instant::now();
        while start.elapsed() < ALONE {
            let s = self.dev.state()?;
            if !s.event && !s.loading && landed(self)? {
                return Ok(Step::Ended);
            }
            if !s.event && start.elapsed() > IDLE {
                return Ok(Step::Unresolved);
            }
            if s.event {
                self.input.press("A")?;
            }
            sleep(BEAT);
        }
        Ok(Step::Unresolved)
    }

    /// The judge's turns: broke for a bug it names or an event that plays
    /// on after them, else ended. With what its answers teach, when they
    /// landed something.
    fn judged(
        &mut self,
        p: &Planned,
        name: &str,
        landed: &impl Fn(&Self) -> Result<bool>,
        evidence: &mut Evidence,
    ) -> Result<(Step, Option<String>)> {
        let mut tried: Vec<String> = Vec::new();
        for turn in 0..TURNS {
            let s = self.dev.state()?;
            if self.spent && !s.event && !s.loading {
                return Ok((Step::Ended, None));
            }
            let shot = self.frame(p, name, turn);
            self.input.shot(&shot)?;
            evidence.shots.push(shot.clone());
            let look = Look {
                spot: name,
                expected: &p.spot.item_name,
                map: &s.map,
                event: s.event,
                tried: &tried,
                shot: &shot,
            };
            let answer = self.judge.look(&look)?;
            evidence.judge.push(answer.line());
            match &answer {
                Answer::Press { button, .. } => self.input.press(button)?,
                Answer::Stick { direction, ms, .. } => self.input.stick(direction, *ms)?,
                Answer::Wait { .. } => sleep(BEAT * 2),
                Answer::Play { .. } => self.perform(&song(p))?,
                Answer::Bug { why } => {
                    return Ok((Step::Broke(Verdict::Bug(why.clone())), None));
                }
                Answer::Unreadable(_) => {}
            }
            tried.push(answer.line());
            sleep(BEAT * 2);
            let s = self.dev.state()?;
            if !s.event && !s.loading && landed(self)? {
                let how = tried.join(", then ");
                let lesson = format!("{name} ({}): {how} got it", s.map);
                return Ok((Step::Ended, Some(lesson)));
            }
        }
        Ok((Step::stalled(self.finish("A", Some(&song(p)))?), None))
    }

    /// Start the event `event`, asking again until it plays: right after a
    /// map loads the game ignores the request, and a cow's event never
    /// started (Mac, 2026-11-14). One never seen to start is noted, not an
    /// error: it may have ended before a look.
    fn play(&mut self, event: &str, evidence: &mut Evidence) -> Result<()> {
        let start = Instant::now();
        while start.elapsed() < CALM {
            self.calm()?;
            if self.dev.start(event)? {
                return Ok(());
            }
        }
        evidence.notes.push(format!("{event} wasn't seen to start"));
        Ok(())
    }

    /// Warp Link to `at`, where his step starts the event, and say whether
    /// it did within `STEP_IN`.
    fn step_in(&mut self, at: Option<[f32; 3]>) -> Result<bool> {
        let Some(at) = at else {
            return Ok(false);
        };
        self.calmly(|dev| dev.warp(at))?;
        poll(STEP_IN, BEAT, || Ok(self.dev.state()?.event))
    }

    /// Play the song `item` teaches, note by note: nothing for an item
    /// that isn't a song.
    fn perform(&mut self, item: &ItemName) -> Result<()> {
        for note in melody::notes(item).into_iter().flatten() {
            self.input.press(note)?;
            sleep(NOTE);
        }
        Ok(())
    }

    /// Press `button` through an event still playing after the judge's
    /// turns, for [`FINISH`]: a Great Fairy's scene grants partway and runs
    /// on for over a minute. Every [`ENCORE`] beats, play `song` instead: a
    /// lesson's "Play a note" prompt outlasts the judge's turns, and A is
    /// a note. An event that goes on in another map gets the time again
    /// there: the Master Sword's gift comes a map after the pull. Whether it
    /// still plays after.
    pub(super) fn finish(&mut self, button: &str, song: Option<&ItemName>) -> Result<bool> {
        let (mut start, mut loading) = (Instant::now(), false);
        let mut still = 0;
        for beat in 1.. {
            let state = self.dev.state()?;
            if state.loading && !loading {
                start = Instant::now();
            }
            loading = state.loading;
            if !state.event && !loading {
                still += 1;
                if still >= STILL {
                    break;
                }
                sleep(BEAT);
                continue;
            }
            still = 0;
            if start.elapsed() > FINISH {
                return Ok(true);
            }
            let encore = song.filter(|s| melody::notes(s).is_some());
            match encore {
                Some(song) if beat % ENCORE == 0 => self.perform(song)?,
                _ => self.input.press(button)?,
            }
            sleep(BEAT);
        }
        Ok(false)
    }
}

/// The song to play when the judge sees a prompt for one: the trigger's own,
/// else the one the spot's vanilla item teaches.
fn song(p: &Planned) -> ItemName {
    match &p.trigger {
        Trigger::Play {
            melody: Some(song), ..
        } => **song,
        _ => ItemName::of(&p.spot.vanilla),
    }
}

/// Whether Link may have to pay at the spot: a scrub or a shop sells, and
/// each Great Fairy asks an offering, up to 500 rupees, before her gift. A
/// fish takes a rented rod.
fn pays(p: &Planned) -> bool {
    matches!(p.trigger, Trigger::Talk { .. } | Trigger::Play { .. })
        || fish::is_holder(&p.spot.holder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sweep::plan::Steps;
    use oot_api::{SageOfSpirit, SubEventGetSwordBigGoron};
    use zootr_game::known::{actor, area, scene};

    #[test]
    fn a_use_that_never_left_a_far_landing_voided() {
        use crate::nav::went::{Done, Reason, Went};
        let used = |result, legs, left| Used {
            name: actor::ENEMY_SCRUB_BUSINESS.to_string(),
            hash: None,
            result,
            went: Went {
                result: Done::GaveUp,
                reason: Some(Reason::NoRoute),
                secs: 0.8,
                legs,
                left,
            },
            hurt: None,
            side: None,
            shot: None,
            reached: false,
        };
        // The sticks scrub's sweep rows: no route, 87.7 m off, no step.
        assert!(voided(&used(Touch::Nothing, 0, Some(87.7))));
        assert!(!voided(&used(Touch::Nothing, 0, Some(1.5))), "beside it");
        assert!(!voided(&used(Touch::Nothing, 3, Some(87.7))), "it walked");
        assert!(!voided(&used(Touch::Event, 0, Some(87.7))), "it started");
        assert!(!voided(&used(Touch::Nothing, 0, None)), "left the map");
    }

    #[test]
    fn quest_steps_are_written_as_their_save_copies() {
        needs_names!();
        let at = |area: &str, steps: Steps| Planned {
            spot: zootr_seed::generate::Spot {
                area: area.into(),
                ..Default::default()
            },
            ..Planned::with(Trigger::Talk {
                map: MapName::of(""),
                at: [0.0; 3],
                face: [0.0; 3],
                steps,
                ready: vec!["Flag".into()],
                then: None,
                give: None,
                counter: false,
                halt: None,
            })
        };
        let last = SubEventGetSwordBigGoron::Step11;
        let biggoron = vec![zootr_ids::steps::named(last)];
        assert_eq!(
            presets(&at(area::DEATH_MOUNTAIN_TRAIL, biggoron)),
            ["Flag".to_owned(), zootr_ids::steps::saving(last)]
        );
        // The guards never read the save copy: the card stands them down.
        assert_eq!(presets(&at(area::GERUDO_FORTRESS, vec![])), ["Flag"]);
        let step04 = SageOfSpirit::Step04;
        let named = vec![zootr_ids::steps::named(step04)];
        assert_eq!(
            presets(&at(area::GERUDO_FORTRESS, named)),
            ["Flag", &zootr_ids::steps::saving(step04)]
        );
    }

    #[test]
    fn link_pays_at_a_talk_or_a_play_spot() {
        let play = Trigger::Play {
            map: None,
            event: scene::FAIRY_FOUNTAIN_FRORE.to_string(),
            steps: vec![],
            ready: vec![],
            give: None,
            melody: None,
            at: None,
        };
        assert!(pays(&Planned::with(play)));
        assert!(!pays(&Planned::open(&MapName::of(""))));
    }
}
