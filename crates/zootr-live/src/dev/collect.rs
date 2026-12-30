//! `dev collect`: take a pickup (a silver rupee, a token, a freestanding
//! item) by touching it, as a player does, and say from evidence that it
//! went: its live actor gone, and the flags and counts that changed.
//!
//! A run through it comes first, from a few m off on Link's side of it;
//! then a jump through it, for one floating above his head; then, warped
//! onto it, A, for one that waits to be picked up.

use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use super::evidence::{self, Watch, Which};
use super::warp::Slid;
use super::{Dev, Request, poll};
use crate::live::Memory;
use crate::live::actors::Hidden;
use crate::nav::drive::{Drive, Sense};
use crate::nav::trace::{self, Step};
use crate::play::Input;
use ounce_formats::vec3::dist;
use zootr_game::checks::xyz;
use zootr_game::gamedata::GameData;

/// How far from the pickup each try starts, in m.
const BACK: f32 = 2.5;

/// How long to keep reading after a try, in s.
const SETTLE: f32 = 0.8;

/// How long a pickup gets to show. One just dropped blinks as it spawns: a
/// butterfly's was seen, then hidden at the next look (other machine,
/// 2026-12-30).
const SHOWS: Duration = Duration::from_secs(2);

/// How far from the pickup Link is, in m, once a fall put him back at the
/// room's way in. A try's own run ends within 4.
const SENT_BACK: f32 = 15.0;

/// One way of taking a pickup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Try {
    RunThrough,
    JumpThrough,
    PressA,
}

impl Try {
    const ALL: [Try; 3] = [Try::RunThrough, Try::JumpThrough, Try::PressA];

    /// The tries at `pickup`, first to last. A loose drop may lie under
    /// "Take" until A, and be gone before two runs through it end. The warp
    /// onto it for the A takes one that wants only touching.
    fn order(pickup: &Which) -> [Try; 3] {
        match pickup {
            Which::Loose { .. } => [Try::PressA, Try::RunThrough, Try::JumpThrough],
            Which::Placed(_) => Self::ALL,
        }
    }

    /// Its control steps, Link already facing the pickup.
    fn steps(self) -> Vec<Step> {
        let hold = |b: &str, s| Step::Hold(b.into(), s);
        match self {
            Try::RunThrough => vec![hold("LUp", 1.0)],
            // X with no lock jumps him, and the run carries him through.
            Try::JumpThrough => vec![hold("LUp", 0.3), hold("LUp+X", 0.3), hold("LUp", 0.5)],
            Try::PressA => vec![hold("A", 0.2)],
        }
    }
}

/// Where a try starts: [`BACK`] m from `target` toward `link`, flat, at the
/// target's height. Straight behind +Z when he stands on it.
fn start(target: [f32; 3], link: [f32; 3]) -> [f32; 3] {
    let (dx, dz) = (link[0] - target[0], link[2] - target[2]);
    let len = dx.hypot(dz);
    let (dx, dz) = match len > 0.1 {
        true => (dx / len, dz / len),
        false => (0.0, 1.0),
    };
    [target[0] + dx * BACK, target[1], target[2] + dz * BACK]
}

/// What collecting did.
#[derive(Debug, Serialize)]
pub struct Collected {
    /// Its placement's, `None` for a drop no placement made.
    pub hash: Option<u64>,
    pub name: String,
    pub at: [f32; 3],
    /// The tries made, in order. When it went, it went during the last.
    pub tries: Vec<Try>,
    pub gone: bool,
    /// Why the actor's going says nothing ([`evidence::reloaded`]).
    pub reload: Option<String>,
    pub flags: Vec<String>,
    pub changed: Vec<String>,
    /// The frame saved, by a caller that asked for one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot: Option<PathBuf>,
}

impl fmt::Display for Collected {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let how = match (&self.reload, self.gone, self.tries.last()) {
            (Some(why), ..) => format!("{why}, so nothing says it went"),
            (None, true, Some(last)) => format!("gone after {last:?}"),
            _ => "still there".to_string(),
        };
        let name = evidence::called(&self.name, self.hash);
        write!(f, "{name} at {}: {how}", xyz(self.at))?;
        write!(f, "\ntried {:?}", self.tries)?;
        for line in &self.flags {
            write!(f, "\nflag {line}")?;
        }
        for line in &self.changed {
            write!(f, "\nchanged {line}")?;
        }
        if let Some(shot) = &self.shot {
            write!(f, "\nframe: {}", shot.display())?;
        }
        Ok(())
    }
}

/// How many presses may close a get's text before giving up. At 12, half
/// the texts that beat a `dismiss` closed on the next one (2026-12-23).
const PAGES: usize = 24;

/// How long a chest's close waits for its get window before going ahead:
/// a big chest's lid and the item's rise take about 6 s.
pub const WINDOW: Duration = Duration::from_secs(10);

/// How long the close of any other get waits for its window: the frame of
/// one taken from a pot was saved before its text was up (2026-12-22).
/// Shorter, as a second get of the same item never names another.
pub const GET: Duration = Duration::from_secs(3);

/// How long after each press before the next look.
const PAGE: Duration = Duration::from_millis(600);

/// How long a close may take: the wait for a get window, then every press.
pub const CLOSE: Duration = WINDOW.saturating_add(PAGE.saturating_mul(PAGES as u32));

/// How long between looks for a get window.
const LOOK: Duration = Duration::from_millis(100);

/// The waits of a close: a test's are short.
struct Pace {
    page: Duration,
    look: Duration,
}

const PACE: Pace = Pace {
    page: PAGE,
    look: LOOK,
};

/// What dismissing text did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Dismissed {
    pub presses: usize,
    /// Whether the game was in play again by the last look.
    pub quiet: bool,
    /// B was pressed too, to back out of a shop's shelf.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub backed: bool,
}

impl fmt::Display for Dismissed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let state = match self.quiet {
            true => "quiet",
            false => "still busy",
        };
        let presses = match self.presses {
            1 => "press",
            _ => "presses",
        };
        let buttons = match self.backed {
            true => "A, then B",
            false => "A",
        };
        write!(f, "{state} after {} {presses} of {buttons}", self.presses)
    }
}

/// Press A while an event (a get's fanfare and text) plays, until it ends
/// or [`PAGES`] presses go by. A map that starts loading stops the
/// presses, not quiet yet: A pressed through a load lands in play beyond.
/// At a shop's shelf A buys, and bought again until the presses ran out
/// (2026-12-22): from there on it's B, down to the goodbye. The keeper's
/// menu comes between, where A browses again (Kokiri Shop, 2026-12-23).
pub fn dismiss<S: Sense, I: Input>(game: &S, input: &mut I) -> Result<Dismissed> {
    dismissing(game, input, PACE.page)
}

fn dismissing<S: Sense, I: Input>(game: &S, input: &mut I, page: Duration) -> Result<Dismissed> {
    let mut presses = 0;
    let mut backed = false;
    loop {
        let state = game.state()?;
        let quiet = !state.event && !state.loading;
        if quiet || state.loading || presses == PAGES {
            return Ok(Dismissed {
                presses,
                quiet,
                backed,
            });
        }
        backed = backed || game.browsing()?;
        input.press(if backed { "B" } else { "A" })?;
        presses += 1;
        std::thread::sleep(page);
    }
}

/// While an event plays, give `opened` its turn, then [`dismiss`] it.
/// With `window`, what the last get window named before the use and how
/// long to wait, the turn and the presses wait that long for a get window
/// naming another (a chest's, once its lid is up), then go ahead. `None` when no event
/// played, or a map loads: a load is nothing to close.
pub fn close<S: Sense, I: Input>(
    game: &S,
    input: &mut I,
    opened: &mut impl FnMut(&mut I) -> Result<()>,
    window: Option<(&str, Duration)>,
) -> Result<Option<Dismissed>> {
    closing(game, input, opened, window, &PACE)
}

fn closing<S: Sense, I: Input>(
    game: &S,
    input: &mut I,
    opened: &mut impl FnMut(&mut I) -> Result<()>,
    window: Option<(&str, Duration)>,
    pace: &Pace,
) -> Result<Option<Dismissed>> {
    let from = Instant::now();
    let state = game.state()?;
    if !state.event || state.loading {
        return Ok(None);
    }
    if let Some((before, wait)) = window {
        while from.elapsed() < wait && game.shown()? == before {
            let state = game.state()?;
            if state.loading {
                return Ok(None);
            }
            if !state.event {
                break;
            }
            std::thread::sleep(pace.look);
        }
    }
    opened(input)?;
    dismissing(game, input, pace.page).map(Some)
}

/// Collect `pickup`, trying each way in turn until its live actor is gone.
pub fn collect<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    pickup: &Which,
) -> Result<Collected> {
    Ok(collect_with(dev, gd, input, pickup, |_| Ok(()))?.0)
}

/// [`collect`], giving `opened` its turn while a try's get plays, before
/// it closes, with what the last close took.
pub fn collect_with<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    pickup: &Which,
    mut opened: impl FnMut(&mut I) -> Result<()>,
) -> Result<(Collected, Option<Dismissed>)> {
    let mut found = None;
    poll(SHOWS, SHOWS / 10, || {
        found = pickup.live(dev)?;
        Ok(found.as_ref().is_none_or(|a| a.hidden == Hidden::Shown))
    })?;
    let found = found
        .with_context(|| format!("{pickup} has no live actor: taken already, or not loaded"))?;
    ensure!(
        found.hidden == Hidden::Shown,
        "{pickup} is hidden ({:?}): the game shows it only once its room asks",
        found.hidden
    );
    let link = dev.link()?;
    // A drop still bounces and rolls: each try goes where it is now.
    let mut now = found.pos;
    let shown = dev.shown()?;
    let map = dev.map()?;
    let mut watch = Watch::start(dev, gd)?;
    let mut tries = vec![];
    let mut gone = false;
    let mut reload = None;
    let mut closed = None;
    let mut fell = false;
    for t in Try::order(pickup) {
        // Another run would go over the same edge.
        if fell && t != Try::PressA {
            continue;
        }
        let at = match t {
            Try::PressA => now,
            _ => start(now, link),
        };
        let held = match dev.warp(at) {
            Err(e) if e.is::<Slid>() => false,
            held => held.map(|_| true)?,
        };
        if !held {
            // Zora's River carries him off a rupee, but the warp onto it
            // takes it first (other machine, 2026-12-30).
            if pickup.live(dev)?.is_none() && dist(dev.link()?, now) <= SENT_BACK {
                tries.push(t);
                gone = true;
                break;
            }
            if t != Try::PressA {
                continue;
            }
            // Its stand-in waits for A, pressed before he's carried off.
            dev.ask(&Request::Warp(at, None))?;
        }
        // Back beside it, a pickup he took on the way over the edge stays gone.
        if fell && !poll(SHOWS, SHOWS / 10, || Ok(pickup.live(dev)?.is_some()))? {
            gone = true;
            break;
        }
        if held {
            Drive::new(dev, input).face(now)?;
        }
        trace::trace(dev, input, &t.steps(), SETTLE, None)?;
        tries.push(t);
        // A get holds the pickup over Link's head until its text closes.
        closed = close(dev, input, &mut opened, Some((&shown, GET)))?.or(closed);
        let still = pickup.live(dev)?;
        // A load empties the actors, and another try would warp in its map.
        reload = evidence::reloaded(dev, &map)?;
        if reload.is_some() {
            break;
        }
        // A run off a ledge puts Link back at the room's way in, too far
        // for the pickup to be live (other machine, 2026-12-30).
        fell = dist(dev.link()?, now) > SENT_BACK;
        match still {
            Some(still) => now = still.pos,
            None if fell => {}
            None => {
                gone = true;
                break;
            }
        }
    }
    let changes = watch.changes()?;
    let (flags, changed) = evidence::split(&changes);
    let collected = Collected {
        hash: pickup.hash(),
        name: found.name,
        at: found.pos,
        tries,
        gone,
        reload,
        flags,
        changed,
        shot: None,
    };
    Ok((collected, closed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::sim;

    /// A wait for a get window no test runs out of.
    const LONG: Duration = Duration::from_secs(5);

    /// A close that never waits, with time enough to finish.
    const FAST: Pace = Pace {
        page: Duration::ZERO,
        look: Duration::ZERO,
    };

    #[test]
    fn a_try_starts_a_few_m_off_on_links_side_at_the_pickups_height() {
        let target = [0.0, 5.0, 0.0];
        assert_eq!(start(target, [10.0, 0.0, 0.0]), [BACK, 5.0, 0.0]);
        assert_eq!(start(target, [0.0, 5.0, 0.0]), [0.0, 5.0, BACK]);
    }

    #[test]
    fn a_run_comes_first_then_a_jump_then_a() {
        assert_eq!(Try::ALL[0].steps(), [Step::Hold("LUp".into(), 1.0)]);
        assert!(
            Try::ALL[1]
                .steps()
                .iter()
                .any(|s| s.to_string().contains("+X"))
        );
        assert_eq!(Try::ALL[2].steps(), [Step::Hold("A".into(), 0.2)]);
    }

    #[test]
    fn a_loose_drop_is_taken_with_a_before_it_goes() {
        let name = "Item_FakeRupee".into();
        let loose = Try::order(&Which::Loose { at: 1, name });
        assert_eq!(loose[0], Try::PressA);
        assert_eq!(Try::order(&Which::Placed(7)), Try::ALL);
    }

    /// A game in an event that ends after `after` presses of A, or never.
    fn text(after: Option<usize>) -> (sim::Eyes, sim::Hands) {
        let (eyes, hands) = sim::start([0.0; 3], 0.0);
        let mut world = eyes.0.borrow_mut();
        world.event = after != Some(0);
        world.after_press = Some(Box::new(move |w: &mut sim::World| {
            w.event = Some(w.presses.len()) != after;
        }));
        drop(world);
        (eyes, hands)
    }

    fn dismissed(after: Option<usize>) -> (Dismissed, Vec<String>) {
        let (eyes, mut hands) = text(after);
        let done = dismissing(&eyes, &mut hands, FAST.page).unwrap();
        (done, eyes.0.borrow().presses.clone())
    }

    #[test]
    fn a_quiet_game_needs_no_presses() {
        let (done, presses) = dismissed(Some(0));
        assert_eq!(
            done,
            Dismissed {
                presses: 0,
                quiet: true,
                backed: false,
            }
        );
        assert!(presses.is_empty());
        assert_eq!(done.to_string(), "quiet after 0 presses of A");
    }

    #[test]
    fn one_press_is_one_press() {
        let (done, _) = dismissed(Some(1));
        assert_eq!(done.to_string(), "quiet after 1 press of A");
    }

    #[test]
    fn text_closed_by_the_third_press_is_quiet_after_three() {
        let (done, presses) = dismissed(Some(3));
        assert_eq!(
            done,
            Dismissed {
                presses: 3,
                quiet: true,
                backed: false,
            }
        );
        assert_eq!(presses, ["A"; 3]);
    }

    #[test]
    fn the_caller_gets_its_turn_before_the_close() {
        let (eyes, mut hands) = text(Some(2));
        let mut turns = vec![];
        let mut opened = |hands: &mut sim::Hands| {
            turns.push(hands.0.borrow().presses.len());
            Ok(())
        };
        let closed = closing(&eyes, &mut hands, &mut opened, None, &FAST).unwrap();
        assert_eq!(turns, [0], "once, before any A");
        assert_eq!(
            closed,
            Some(Dismissed {
                presses: 2,
                quiet: true,
                backed: false,
            })
        );
    }

    #[test]
    fn nothing_open_takes_no_turn_and_no_press() {
        let (eyes, mut hands) = text(Some(0));
        let mut turns = 0;
        let mut opened = |_: &mut sim::Hands| {
            turns += 1;
            Ok(())
        };
        let closed = closing(&eyes, &mut hands, &mut opened, None, &FAST).unwrap();
        assert_eq!((closed, turns), (None, 0));
        assert!(eyes.0.borrow().presses.is_empty());
    }

    #[test]
    fn a_load_is_not_something_to_close() {
        for event in [false, true] {
            let (eyes, mut hands) = sim::start([0.0; 3], 0.0);
            let mut world = eyes.0.borrow_mut();
            (world.loading, world.event) = (true, event);
            drop(world);
            let mut turns = 0;
            let mut opened = |_: &mut sim::Hands| {
                turns += 1;
                Ok(())
            };
            let closed = closing(&eyes, &mut hands, &mut opened, None, &FAST).unwrap();
            assert_eq!((closed, turns), (None, 0), "event {event}");
            assert!(eyes.0.borrow().presses.is_empty());
        }
    }

    #[test]
    fn text_that_never_closes_stops_after_every_press() {
        let (done, presses) = dismissed(None);
        assert_eq!(
            done,
            Dismissed {
                presses: PAGES,
                quiet: false,
                backed: false,
            }
        );
        assert_eq!(presses.len(), PAGES);
        assert_eq!(done.to_string(), "still busy after 24 presses of A");
    }

    /// A shop as the Kokiri one plays: its shelf, the keeper's menu, where
    /// A browses again and B leaves, then a goodbye either closes. A at the
    /// shelf buys. The presses a close from the menu (`browsing` false) or
    /// the shelf took.
    fn left_shop(browsing: bool) -> (Dismissed, Vec<String>) {
        let (eyes, mut hands) = text(None);
        let mut goodbye = false;
        eyes.0.borrow_mut().browsing = browsing;
        eyes.0.borrow_mut().after_press = Some(Box::new(move |w: &mut sim::World| {
            let b = w.presses.last().is_some_and(|p| p == "B");
            match (goodbye, w.browsing) {
                (true, _) => w.event = false,
                (_, true) => {
                    assert!(b, "A at the shelf buys");
                    w.browsing = false;
                }
                _ => (goodbye, w.browsing) = (b, !b),
            }
        }));
        let done = dismissing(&eyes, &mut hands, FAST.page).unwrap();
        let presses = eyes.0.borrow().presses.clone();
        (done, presses)
    }

    #[test]
    fn a_shop_is_left_without_buying() {
        let (done, presses) = left_shop(true);
        assert_eq!(presses, ["B"; 3]);
        assert!(done.quiet && done.backed);
        let (done, presses) = left_shop(false);
        assert_eq!(presses, ["A", "B", "B", "B"]);
        assert_eq!(done.to_string(), "quiet after 4 presses of A, then B");
    }

    #[test]
    fn a_load_stops_the_presses() {
        let (eyes, mut hands) = text(None);
        eyes.0.borrow_mut().after_press = Some(Box::new(|w: &mut sim::World| {
            w.loading = w.presses.len() == 2;
        }));
        let done = dismissing(&eyes, &mut hands, FAST.page).unwrap();
        assert_eq!(
            done,
            Dismissed {
                presses: 2,
                quiet: false,
                backed: false,
            }
        );
    }

    /// A chest's event: its get window names `Item_FakeRupee` at the
    /// `at`th look, and its text closes after two presses.
    fn chest(at: Option<usize>) -> (sim::Eyes, sim::Hands) {
        let (eyes, hands) = text(Some(2));
        let mut looks = 0;
        eyes.0.borrow_mut().before_shown = Some(Box::new(move |w: &mut sim::World| {
            looks += 1;
            if Some(looks) == at {
                w.shown = "Item_FakeRupee".into();
            }
        }));
        eyes.0.borrow_mut().shown = "Item_FakeNut".into();
        (eyes, hands)
    }

    #[test]
    fn a_chests_turn_waits_for_its_get_window() {
        let (eyes, mut hands) = chest(Some(4));
        let mut turns = vec![];
        let mut opened = |hands: &mut sim::Hands| {
            let world = hands.0.borrow();
            turns.push((world.shown.clone(), world.presses.len()));
            Ok(())
        };
        let window = Some(("Item_FakeNut", LONG));
        let closed = closing(&eyes, &mut hands, &mut opened, window, &FAST).unwrap();
        assert_eq!(
            turns,
            [("Item_FakeRupee".to_string(), 0)],
            "no A on the lid"
        );
        assert_eq!(
            closed,
            Some(Dismissed {
                presses: 2,
                quiet: true,
                backed: false,
            })
        );
    }

    #[test]
    fn a_load_in_a_chests_wait_closes_nothing_and_takes_no_turn() {
        let (eyes, mut hands) = chest(None);
        let mut looks = 0;
        eyes.0.borrow_mut().before_shown = Some(Box::new(move |w: &mut sim::World| {
            looks += 1;
            w.loading = looks == 3;
        }));
        let mut turns = 0;
        let mut opened = |_: &mut sim::Hands| {
            turns += 1;
            Ok(())
        };
        let window = Some(("Item_FakeNut", LONG));
        let closed = closing(&eyes, &mut hands, &mut opened, window, &FAST).unwrap();
        assert_eq!((closed, turns), (None, 0));
        assert!(eyes.0.borrow().presses.is_empty());
    }

    #[test]
    fn a_talks_close_starts_at_once() {
        let (eyes, mut hands) = chest(Some(1));
        let mut turns = 0;
        let mut opened = |_: &mut sim::Hands| {
            turns += 1;
            Ok(())
        };
        let closed = closing(&eyes, &mut hands, &mut opened, None, &FAST).unwrap();
        assert_eq!(turns, 1);
        assert_eq!(
            eyes.0.borrow().shown,
            "Item_FakeNut",
            "no window looked for"
        );
        assert_eq!(closed.map(|d| d.presses), Some(2));
    }

    #[test]
    fn a_chest_that_shows_no_window_gets_its_turn_once_the_wait_runs_out() {
        let (eyes, mut hands) = chest(None);
        let pace = Pace {
            look: Duration::from_millis(1),
            ..FAST
        };
        let wait = Duration::from_millis(20);
        let mut turns = 0;
        let mut opened = |_: &mut sim::Hands| {
            turns += 1;
            Ok(())
        };
        let from = Instant::now();
        let window = Some(("Item_FakeNut", wait));
        let closed = closing(&eyes, &mut hands, &mut opened, window, &pace).unwrap();
        assert!(from.elapsed() >= wait);
        assert_eq!(turns, 1);
        assert_eq!(closed.map(|d| d.presses), Some(2));
    }

    #[test]
    fn a_pickup_gone_with_its_map_isnt_said_to_be_taken() {
        let collected = Collected {
            hash: Some(7),
            name: "Item_FakeRupee".into(),
            at: [0.0; 3],
            tries: vec![Try::RunThrough],
            gone: false,
            reload: Some("Link went to FakeHill".into()),
            flags: vec![],
            changed: vec![],
            shot: None,
        };
        let said = collected.to_string();
        assert!(
            said.contains("Link went to FakeHill, so nothing says it went"),
            "{said}"
        );
    }
}
