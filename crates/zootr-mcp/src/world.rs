//! What a run does outside the server: the queue, the seed, the boot, the
//! setup and the game. Tests fill it with fakes.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use zootr_game::gamedata::GameData;
use zootr_game::progress::Stopper;
use zootr_live::dev::Place;
use zootr_live::play::Input;
use zootr_live::play::boot::Unbooted;
use zootr_services::config::TestSetup;
use zootr_services::turn::held::Kept;

use crate::build::Build;
use crate::check::Checked;
use crate::frame::Reach;

/// What becomes of a turn the queue handed out and a run never gave back.
pub const LAPSES: &str = "it lapses by itself";

/// The queue, the slot it grants and the game on it. With no queue set,
/// the local turn and this machine's own game.
pub trait World: Send + Sync + 'static {
    /// Why no run can start here, when none can.
    fn refuses(&self) -> Option<&'static str> {
        None
    }

    /// The start `NAME`, read, refused with a `WrongBuild` when it is
    /// for another build than `build`, and only then checked.
    fn read(&self, name: &str, build: &Build) -> Result<Checked>;

    /// Join the line for game `on`, else the server's, else any, saying
    /// `note`. Its place.
    fn join(&self, note: &str, on: Option<&str>) -> Result<usize>;

    /// Wait for a slot: the granted game's name.
    fn wait(&self) -> Result<String>;

    /// The place in line now, `None` out of it.
    fn place(&self) -> Result<Option<usize>>;

    /// Give back the turn, or the place in line.
    fn free(&self) -> Result<()>;

    /// Play `game` from now on and keep its hold renewed with the queue.
    fn keep(&self, game: &str) -> Result<Kept>;

    /// What becomes of a turn that's kept because its game may still be up.
    fn unfreed(&self) -> String {
        LAPSES.into()
    }

    /// The granted game's input.
    fn input(&self) -> Result<Box<dyn Input>>;

    /// Build `checked`'s seed and install it on the slot this run holds,
    /// handing `stopper` what stops the build before it installs.
    fn seed(&self, checked: &Checked, stopper: &dyn Fn(Stopper)) -> Result<Seeded>;

    /// Rebuild the game when the installed hook needs it, on the slot
    /// this run holds.
    fn bake(&self) -> Result<()>;

    /// Start the game on the kept save `save`, or a new file, into play,
    /// on the slot this run holds. The process serving it, once read.
    fn boot(&self, input: &mut Box<dyn Input>, save: Option<&str>)
    -> Result<Option<u32>, Unbooted>;

    /// Switch on `checked`'s switches, then apply its age and the setup
    /// applied live. What it did.
    fn setup(&self, checked: &Checked) -> Result<Vec<String>>;

    /// How the tools reach the game, and what they check their arguments
    /// by before they do.
    fn reach(&self) -> Result<(Reach, Arc<Known>)>;

    /// The time now, by which the run's minutes are counted.
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// Where a setup's `near` puts Link, `None` without one.
pub type Near = Box<dyn Fn(&TestSetup) -> Result<Option<[f32; 3]>> + Send + Sync>;

/// What a run's calls check their arguments by before they reach its
/// game, built once with its reach.
pub struct Known {
    /// The installed seed's GameData, with the names the game's maps and
    /// flows spell.
    pub gd: Arc<GameData>,
    /// The map spots a warp arrives at.
    pub places: BTreeSet<Place>,
    /// The item names `item` takes, as `find` lists them.
    pub items: Vec<String>,
    /// The enemies `slay` takes by name: every one the game has.
    pub enemies: Vec<String>,
    /// The events `play` takes: the installed seed's game's.
    pub events: Arc<BTreeSet<String>>,
    /// Finds a setup's spot, before its game is reached.
    pub near: Near,
}

/// A seed built and installed: its number, and what of it the run must
/// say without failing (the builds behind its hook, a record that failed).
#[derive(Debug, Default)]
pub struct Seeded {
    pub number: u64,
    pub warnings: Vec<String>,
}

/// The run's named times. Tests shorten them.
#[derive(Clone, Copy, Debug)]
pub struct Times {
    /// Between progress notes while `start` waits.
    pub note: Duration,
    /// A minute of the run's clock and its box.
    pub minute: Duration,
    /// Past the box, with no `finish`, before the server finishes the run.
    pub past: Duration,
    /// What an end gives a call still on the line, short of a step that
    /// writes to the slot.
    pub line: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            note: Duration::from_secs(15),
            minute: Duration::from_secs(60),
            past: Duration::from_secs(10 * 60),
            line: Duration::from_secs(5),
        }
    }
}
