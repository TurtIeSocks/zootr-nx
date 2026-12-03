//! What a run does outside the server: the queue, the seed, the boot, the
//! setup and the game. Tests fill it with fakes.

use std::time::Duration;

use anyhow::Result;
use zootr::play::Input;
use zootr::play::boot::Unbooted;
use zootr::progress::Stopper;
use zootr::turn::held::Kept;

use crate::check::Checked;
use crate::frame::Reach;

/// The queue, the slot it grants and the game on it.
pub trait World: Send + Sync + 'static {
    /// The start `NAME`, read and checked.
    fn read(&self, name: &str) -> Result<Checked>;

    /// Join the line for any slot, saying `note`. Its place.
    fn join(&self, note: &str) -> Result<usize>;

    /// Wait for a slot: the granted game's name.
    fn wait(&self) -> Result<String>;

    /// The place in line now, `None` out of it.
    fn place(&self) -> Result<Option<usize>>;

    /// Give back the turn, or the place in line.
    fn free(&self) -> Result<()>;

    /// Play `game` from now on and keep its hold renewed with the queue.
    fn keep(&self, game: &str) -> Result<Kept>;

    /// The granted game's input.
    fn input(&self) -> Result<Box<dyn Input>>;

    /// Build `checked`'s seed and install it on the slot this run holds,
    /// handing `stopper` what stops the build before it installs. Its
    /// number.
    fn seed(&self, checked: &Checked, stopper: &dyn Fn(Stopper)) -> Result<u64>;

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

    /// How the tools reach the game.
    fn reach(&self) -> Result<Reach>;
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
    /// What an end gives a call still on the line, short of a bake.
    pub line: Duration,
    /// The line's time on SIGINT, which the client follows with a kill.
    pub brief: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            note: Duration::from_secs(15),
            minute: Duration::from_secs(60),
            past: Duration::from_secs(10 * 60),
            line: Duration::from_secs(5),
            brief: Duration::from_millis(200),
        }
    }
}
