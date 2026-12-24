//! A game for the tests: it answers, fails, hangs until its deadline,
//! waits to be let go, or panics, call by call as its script says.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Result, anyhow, bail, ensure};
use tokio::sync::mpsc;
use zootr_game::gamedata::GameData;
use zootr_game::gamedata::givable;
use zootr_game::known::ItemName;
use zootr_live::dev::arrive;
use zootr_live::dev::collect::Dismissed;
use zootr_live::dev::status::Stated;
use zootr_live::dev::{EventPlaying, Goal, Halted, NoSpot, Place, State, Switches, climb, slay};
use zootr_live::gear;
use zootr_live::live::Deadline;
use zootr_services::config::TestSetup;

use zootr_derive::nav::bounds::{Under, Verdict, Where};
use zootr_live::target;

use crate::frame::{Play, Reach, Run};
use crate::slot::Reached;
use crate::world::Known;

/// The fake game's names: one Bool, `FakeFlag_Done`, one map spot,
/// `FakeHill_Child/FakeSpot`, one item to give and wield, `FakeSling`, one enemy,
/// `Enemy_FakeFoe`, and one event, `FakeFlow`. No game files: its map
/// places one thing to land beside, `FakeSign`.
pub fn known() -> Arc<Known> {
    let spot = Place::parse("FakeHill_Child/FakeSpot").expect("a map spot");
    Arc::new(Known {
        gd: Arc::new(givable(
            GameData::default().with_bool("FakeFlag_Done"),
            &[&ItemName::of("FakeSling")],
        )),
        places: [spot].into(),
        items: vec!["FakeSling".into()],
        enemies: vec!["Enemy_FakeFoe".into()],
        events: Arc::new(["FakeFlow".to_owned()].into()),
        near: Box::new(|setup| match &setup.near {
            None => Ok(None),
            Some(near) => {
                anyhow::bail!("the game's files aren't here to find a spot beside {near}")
            }
        }),
    })
}

/// Where the fake map's `FakeSign` puts Link.
pub const SIGN: [f32; 3] = [4.0, 5.0, 6.0];

/// A typed refusal of `zootr-live`'s, or an apply it halted part way.
#[derive(Clone)]
pub enum Refusal {
    Target(target::Refused),
    Warp(arrive::Refused),
    Gear(gear::Refused),
    Slay(slay::Refused),
    Climb(climb::Refused),
    Halted(Halted),
    /// An apply halted because an event is playing.
    Playing(Halted),
}

impl From<slay::Refused> for Refusal {
    fn from(refused: slay::Refused) -> Self {
        Self::Slay(refused)
    }
}

impl From<climb::Refused> for Refusal {
    fn from(refused: climb::Refused) -> Self {
        Self::Climb(refused)
    }
}

impl From<Halted> for Refusal {
    fn from(halted: Halted) -> Self {
        Self::Halted(halted)
    }
}

impl From<target::Refused> for Refusal {
    fn from(refused: target::Refused) -> Self {
        Self::Target(refused)
    }
}

impl From<gear::Refused> for Refusal {
    fn from(refused: gear::Refused) -> Self {
        Self::Gear(refused)
    }
}

impl From<arrive::Refused> for Refusal {
    fn from(refused: arrive::Refused) -> Self {
        Self::Warp(refused)
    }
}

/// What the fake game does on a call. Past its script, it answers.
#[derive(Clone, Copy)]
pub enum Act {
    Fails,
    Hangs,
    /// Answers once [`Fakes::release`] lets it go, or is out of time.
    Waits,
    Panics,
    /// Answers once [`Fakes::release`] lets it go, whatever its deadline.
    Stuck,
}

/// The fake games one run reaches, and what they saw.
#[derive(Clone)]
pub struct Fakes {
    script: Arc<Mutex<VecDeque<Act>>>,
    /// Connections opened.
    pub reached: Arc<AtomicUsize>,
    /// Calls begun.
    pub called: Arc<AtomicUsize>,
    /// Times the state was read, by a call or for where Link stands.
    pub states: Arc<AtomicUsize>,
    /// Times a verb asked for the game's parts, which a fake has none of.
    pub reaches: Arc<AtomicUsize>,
    /// What `zootr-live` refuses a verb that asks for the game's parts.
    refused: Arc<Mutex<Option<Refusal>>>,
    /// The map Link is on.
    map: Arc<Mutex<String>>,
    /// The map Link's settle ends on, once.
    moves_to: Arc<Mutex<Option<String>>>,
    busy: Arc<AtomicBool>,
    /// The screen is busy: an event plays.
    open: Arc<AtomicBool>,
    /// Link is dead.
    dead: Arc<AtomicBool>,
    /// A dismiss leaves the screen busy.
    sticky: Arc<AtomicBool>,
    /// The game has quit: nothing in it answers.
    quit: Arc<AtomicBool>,
    /// A shot saves nothing.
    blind: Arc<AtomicBool>,
    /// The goals can't be read.
    unread: Arc<AtomicBool>,
    /// The map Link is on can't be read.
    lost: Arc<AtomicBool>,
    released: Arc<AtomicBool>,
    enters: mpsc::UnboundedSender<usize>,
    entered: Arc<tokio::sync::Mutex<mpsc::UnboundedReceiver<usize>>>,
}

impl Fakes {
    /// A run whose game does `acts`, one a call.
    pub fn run(acts: impl IntoIterator<Item = Act>) -> (Run, Fakes) {
        let (enters, entered) = mpsc::unbounded_channel();
        let fakes = Fakes {
            script: Arc::new(Mutex::new(acts.into_iter().collect())),
            reached: Arc::default(),
            called: Arc::default(),
            states: Arc::default(),
            reaches: Arc::default(),
            refused: Arc::default(),
            map: Arc::new(Mutex::new("FakeHill_Child".into())),
            moves_to: Arc::default(),
            busy: Arc::default(),
            open: Arc::default(),
            dead: Arc::default(),
            sticky: Arc::default(),
            quit: Arc::default(),
            blind: Arc::default(),
            unread: Arc::default(),
            lost: Arc::default(),
            released: Arc::default(),
            enters,
            entered: Arc::new(tokio::sync::Mutex::new(entered)),
        };
        (Run::new(fakes.reach(), known()), fakes)
    }

    /// The next calls do `acts`, one each.
    pub fn acting(&self, acts: impl IntoIterator<Item = Act>) {
        self.script.lock().unwrap().extend(acts);
    }

    /// How a run reaches these games.
    pub fn reach(&self) -> Reach {
        let reach = self.clone();
        Box::new(move |deadline: &Deadline| {
            ensure!(!reach.quit.load(Ordering::SeqCst), "no fake game runs");
            reach.reached.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(Fake {
                fakes: reach.clone(),
                deadline: deadline.clone(),
            }) as Box<dyn Play>)
        })
    }

    /// Wait for the next call to enter the game, and say which it was
    /// (the first is 0).
    pub async fn entered(&self) -> usize {
        let mut entered = self.entered.lock().await;
        let next = tokio::time::timeout(Duration::from_secs(10), entered.recv());
        let next = next.await.expect("no call entered the game within 10 s");
        next.unwrap()
    }

    /// Link's next settle ends on `map`.
    pub fn moving_to(&self, map: &str) {
        *self.moves_to.lock().unwrap() = Some(map.into());
    }

    /// An event plays on the screen from now on, or none.
    pub fn opening(&self, open: bool) {
        self.open.store(open, Ordering::SeqCst);
    }

    /// A dismiss leaves the screen busy from now on.
    pub fn sticking(&self) {
        self.sticky.store(true, Ordering::SeqCst);
    }

    /// Link is dead, or back.
    pub fn killing(&self, dead: bool) {
        self.dead.store(dead, Ordering::SeqCst);
    }

    /// The game quits, or is up again.
    pub fn quitting(&self, quit: bool) {
        self.quit.store(quit, Ordering::SeqCst);
    }

    /// Every shot from now on saves nothing, or saves again.
    pub fn blinding(&self, blind: bool) {
        self.blind.store(blind, Ordering::SeqCst);
    }

    /// The goals can't be read from now on.
    pub fn failing_goals(&self) {
        self.unread.store(true, Ordering::SeqCst);
    }

    /// The map Link is on can't be read from now on.
    pub fn losing_the_map(&self) {
        self.lost.store(true, Ordering::SeqCst);
    }

    /// A verb that asks for the game's parts is refused `refused` from now
    /// on, as `zootr-live` refuses a target or a warp.
    pub fn refusing(&self, refused: impl Into<Refusal>) {
        *self.refused.lock().unwrap() = Some(refused.into());
    }

    /// Let a call that [`Act::Waits`] answer.
    pub fn release(&self) {
        self.released.store(true, Ordering::SeqCst);
    }
}

struct Fake {
    fakes: Fakes,
    deadline: Deadline,
}

/// Marks the game busy until dropped, a panic's unwind included.
struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Fake {
    /// The game answers: it hasn't quit.
    fn alive(&self) -> Result<()> {
        ensure!(!self.fakes.quit.load(Ordering::SeqCst), "no fake game runs");
        Ok(())
    }

    /// Until `released`, or out of time.
    fn wait(&self, released: impl Fn() -> bool) -> Result<()> {
        while !released() {
            self.deadline.left()?;
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

impl Play for Fake {
    fn settled(&mut self) -> Result<[f32; 3]> {
        self.alive()?;
        self.deadline.left()?;
        if let Some(map) = self.fakes.moves_to.lock().unwrap().take() {
            *self.fakes.map.lock().unwrap() = map;
        }
        Ok([1.0, 2.0, 3.0])
    }

    fn judged(&mut self, at: [f32; 3], state: Option<&State>) -> Result<Where> {
        self.alive()?;
        let fakes = &self.fakes;
        let (map, child) = match state {
            Some(state) => (state.map.clone(), state.child),
            None => {
                fakes.states.fetch_add(1, Ordering::SeqCst);
                let map = fakes.map.lock().unwrap().clone();
                (map, fakes.called.load(Ordering::SeqCst) <= 1)
            }
        };
        Ok(Where {
            map,
            at: format!("{:.1},{:.1},{:.1}", at[0], at[1], at[2]),
            child,
            under: Under::Navmesh,
            part: None,
            reach: None,
            abyss: None,
            verdict: Verdict::InBounds,
        })
    }

    fn busy(&mut self) -> Result<bool> {
        self.alive()?;
        Ok(self.fakes.open.load(Ordering::SeqCst))
    }

    fn hearts(&mut self) -> Result<i32> {
        self.alive()?;
        Ok(12)
    }

    fn died(&mut self) -> Result<bool> {
        self.alive()?;
        Ok(self.fakes.dead.load(Ordering::SeqCst))
    }

    fn zr(&mut self) -> Result<String> {
        self.alive()?;
        Ok("FakeSling".into())
    }

    fn shot(&mut self, to: &Path) -> Result<()> {
        self.alive()?;
        ensure!(
            !self.fakes.blind.load(Ordering::SeqCst),
            "the fake game shows nothing"
        );
        let picture = image::RgbImage::from_pixel(1280, 720, image::Rgb([20, 120, 40]));
        picture.save_with_format(to, image::ImageFormat::Png)?;
        Ok(())
    }

    fn goals(&mut self, lines: &[String]) -> Result<Vec<Goal>> {
        self.alive()?;
        ensure!(
            !self.fakes.unread.load(Ordering::SeqCst),
            "the fake goals can't be read"
        );
        let goal = |line: &String| {
            let (name, want) = line.split_once('=').unwrap_or((line, ""));
            Goal {
                name: name.into(),
                want: want.into(),
                now: Some("true".into()),
                met: want == "true",
                error: None,
            }
        };
        Ok(lines.iter().map(goal).collect())
    }

    fn beside(&mut self, setup: &TestSetup) -> Result<Option<[f32; 3]>> {
        self.alive()?;
        let Some(near) = &setup.near else {
            return Ok(None);
        };
        let map = match &setup.spawn {
            Some(spawn) => Place::parse(spawn)?.map,
            None => {
                self.fakes.states.fetch_add(1, Ordering::SeqCst);
                ensure!(
                    !self.fakes.lost.load(Ordering::SeqCst),
                    "the fake map was lost"
                );
                self.fakes.map.lock().unwrap().clone()
            }
        };
        match near == "FakeSign" {
            true => Ok(Some(SIGN)),
            false => Err(NoSpot(format!("{map} places no {near}. Nearest: FakeSign")).into()),
        }
    }

    fn dismiss(&mut self) -> Result<Dismissed> {
        self.alive()?;
        let fakes = &self.fakes;
        if !fakes.open.load(Ordering::SeqCst) {
            return Ok(Dismissed {
                presses: 0,
                quiet: true,
                backed: false,
            });
        }
        if fakes.sticky.load(Ordering::SeqCst) {
            return Ok(Dismissed {
                presses: 24,
                quiet: false,
                backed: false,
            });
        }
        fakes.open.store(false, Ordering::SeqCst);
        Ok(Dismissed {
            presses: 2,
            quiet: true,
            backed: false,
        })
    }

    fn reached(&mut self) -> Result<Reached<'_>> {
        self.alive()?;
        self.fakes.reaches.fetch_add(1, Ordering::SeqCst);
        match self.fakes.refused.lock().unwrap().clone() {
            Some(Refusal::Target(refused)) => return Err(refused.into()),
            Some(Refusal::Warp(refused)) => return Err(refused.into()),
            Some(Refusal::Gear(refused)) => return Err(refused.into()),
            Some(Refusal::Slay(refused)) => return Err(refused.into()),
            Some(Refusal::Climb(refused)) => return Err(refused.into()),
            Some(Refusal::Halted(halted)) => {
                return Err(anyhow!("the fake grant was lost").context(halted));
            }
            Some(Refusal::Playing(halted)) => {
                return Err(anyhow::Error::new(EventPlaying).context(halted));
            }
            None => {}
        }
        bail!("the fake game has no parts a verb takes")
    }

    fn stated(&mut self) -> Result<Stated> {
        self.alive()?;
        let fakes = &self.fakes;
        let busy = fakes.busy.swap(true, Ordering::SeqCst);
        assert!(!busy, "two calls at once");
        let _busy = Busy(&fakes.busy);
        let call = fakes.called.fetch_add(1, Ordering::SeqCst);
        fakes.states.fetch_add(1, Ordering::SeqCst);
        let _ = fakes.enters.send(call);
        let act = fakes.script.lock().unwrap().pop_front();
        std::thread::sleep(Duration::from_millis(50));
        match act {
            None => {}
            Some(Act::Fails) => bail!("the fake game failed"),
            Some(Act::Hangs) => self.wait(|| false)?,
            Some(Act::Waits) => self.wait(|| fakes.released.load(Ordering::SeqCst))?,
            Some(Act::Panics) => panic!("the fake game panicked"),
            Some(Act::Stuck) => {
                while !fakes.released.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
        let state = State {
            map: fakes.map.lock().unwrap().clone(),
            child: call == 0,
            loading: false,
            event: true,
            switches: Switches::default(),
        };
        Ok(Stated {
            state,
            dead: fakes.dead.load(Ordering::SeqCst),
            rescue: None,
        })
    }
}
