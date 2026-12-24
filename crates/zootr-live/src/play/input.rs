//! How the harness drives the game besides its memory: buttons, the stick,
//! screenshots and starting it. The game on the Mac is one backend.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, bail, ensure};
use serde::Serialize;

use crate::live::Deadline;
pub use zootr_derive::nav::kinds::PRESS;

/// The names a button press takes, joined with `+`.
const BUTTONS: [&str; 24] = [
    "A", "B", "X", "Y", "L", "R", "ZL", "ZR", "Plus", "Minus", "Left", "Up", "Right", "Down", "LS",
    "RS", "LLeft", "LUp", "LRight", "LDown", "RLeft", "RUp", "RRight", "RDown",
];
/// How long the game gets to quit.
pub(super) const QUIT: Duration = Duration::from_secs(30);

/// One control line, left for the game without waiting out its hold.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// Buttons joined with `+`, held this long.
    Press { buttons: String, ms: u64 },
    /// A PNG of the game's picture, written here.
    Shot(PathBuf),
}

impl Line {
    /// `buttons` held `secs`, refused unless each is a button.
    pub fn press(buttons: &str, secs: f32) -> Result<Self> {
        check_buttons(buttons)?;
        Ok(Line::Press {
            buttons: buttons.into(),
            ms: (secs * 1000.0).round() as u64,
        })
    }
}

/// The line as the game's control file takes it.
impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Line::Press { buttons, ms } => write!(f, "{buttons}~{}", *ms as f64 / 1000.0),
            Line::Shot(to) => write!(f, "shot {}", to.display()),
        }
    }
}

/// Refuse `buttons` (names joined with `+`) unless each is a button.
pub fn check_buttons(buttons: &str) -> Result<()> {
    for b in buttons.split('+') {
        ensure!(
            BUTTONS.contains(&b),
            "{b} isn't a button. Buttons are {}",
            BUTTONS.join(" ")
        );
    }
    Ok(())
}

/// The left stick's buttons for a direction like `up` or `down-left`.
/// Other names, like `RUp`, pass through.
pub fn stick(direction: &str) -> String {
    let parts = direction.split(['-', '+']).map(|d| match d {
        "up" => "LUp",
        "down" => "LDown",
        "left" => "LLeft",
        "right" => "LRight",
        other => other,
    });
    parts.collect::<Vec<_>>().join("+")
}

/// Wait up to `within` for `input`'s game to be gone, after asking it to
/// quit, unless `deadline` ends the wait first.
pub(super) fn gone(
    input: &(impl Input + ?Sized),
    deadline: &Deadline,
    within: Duration,
) -> Result<()> {
    let start = Instant::now();
    while input.running() {
        deadline.left()?;
        ensure!(start.elapsed() < within, "the game didn't quit");
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}

/// How a quit went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Closed {
    /// No game was running.
    Already,
    /// The game quit when asked.
    Asked,
    /// The game stayed up after it was asked, so its process was ended.
    Ended,
}

impl std::fmt::Display for Closed {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Closed::Already => "no game was running",
            Closed::Asked => "the game quit when asked",
            Closed::Ended => "the game didn't quit when asked, so its process was ended",
        })
    }
}

/// How far a start has got.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Boot {
    /// Not taking buttons yet.
    Starting,
    /// Menus or an event: A moves it on.
    Menus,
    /// In play, with no event and no load.
    Play,
}

pub trait Input {
    /// Whether the game is running already.
    fn running(&self) -> bool;

    /// Start the game with the installed seed, playing from the save
    /// folder `save` when given (the target's `{save}` harness line).
    fn launch(&mut self, save: Option<&Path>) -> Result<()>;

    /// Whether this game takes buttons and the stick, or why not.
    fn keys(&self) -> Result<()>;

    /// Hold `button` (buttons joined with `+`) for `ms`.
    fn hold(&mut self, button: &str, ms: u64) -> Result<()>;

    fn press(&mut self, button: &str) -> Result<()> {
        self.hold(button, PRESS)
    }

    /// Push the stick toward `direction` (`up`, `down-left` and so on) for
    /// `ms`.
    fn stick(&mut self, direction: &str, ms: u64) -> Result<()>;

    /// A PNG of the game's picture, written to `to`.
    fn shot(&mut self, to: &Path) -> Result<()>;

    /// Leave one control line and return at once, without waiting out its
    /// hold.
    fn queue(&mut self, line: &Line) -> Result<()> {
        bail!("this game takes no control lines, so can't take {line}")
    }

    /// Ask the game to log what it's stuck on, after a stall.
    fn dump(&mut self) -> Result<()> {
        Ok(())
    }

    /// What the game's own log says ended its last run (a crash line),
    /// when this input keeps one.
    fn crash(&self) -> Option<String> {
        None
    }

    /// Quit the game, if it runs, and return once it's gone. An input that
    /// can't quit its game has none to quit.
    fn quit(&mut self) -> Result<Closed> {
        Ok(Closed::Already)
    }

    /// The process serving the game, read now, so a later quit needn't
    /// find it then. `None` when this input can't tell.
    fn process(&self) -> Result<Option<u32>> {
        Ok(None)
    }

    /// [`Input::quit`] of the game `process` serves (read before by
    /// [`Input::process`]): nothing is asked or ended once it serves no more.
    fn quit_known(&mut self, _process: u32) -> Result<Closed> {
        self.quit()
    }

    /// How far a start has got, `None` when this input can't tell and the
    /// game's memory must.
    fn boot(&mut self) -> Result<Option<Boot>> {
        Ok(None)
    }

    /// End presses and waits on the game at `deadline`: the
    /// [`Game`](crate::live::Game)'s, so one setting cuts both. An input
    /// that never waits on the game ignores it.
    fn obey(&mut self, _deadline: Deadline) {}
}

impl<I: Input + ?Sized> Input for Box<I> {
    fn running(&self) -> bool {
        (**self).running()
    }

    fn launch(&mut self, save: Option<&Path>) -> Result<()> {
        (**self).launch(save)
    }

    fn keys(&self) -> Result<()> {
        (**self).keys()
    }

    fn hold(&mut self, button: &str, ms: u64) -> Result<()> {
        (**self).hold(button, ms)
    }

    fn press(&mut self, button: &str) -> Result<()> {
        (**self).press(button)
    }

    fn stick(&mut self, direction: &str, ms: u64) -> Result<()> {
        (**self).stick(direction, ms)
    }

    fn shot(&mut self, to: &Path) -> Result<()> {
        (**self).shot(to)
    }

    fn queue(&mut self, line: &Line) -> Result<()> {
        (**self).queue(line)
    }

    fn dump(&mut self) -> Result<()> {
        (**self).dump()
    }

    fn crash(&self) -> Option<String> {
        (**self).crash()
    }

    fn quit(&mut self) -> Result<Closed> {
        (**self).quit()
    }

    fn process(&self) -> Result<Option<u32>> {
        (**self).process()
    }

    fn quit_known(&mut self, process: u32) -> Result<Closed> {
        (**self).quit_known(process)
    }

    fn boot(&mut self) -> Result<Option<Boot>> {
        (**self).boot()
    }

    fn obey(&mut self, deadline: Deadline) {
        (**self).obey(deadline)
    }
}
