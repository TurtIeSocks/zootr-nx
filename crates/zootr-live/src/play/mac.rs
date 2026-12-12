//! [`Input`] for a game on the Mac. With a control file, buttons, the stick
//! and screenshots are lines appended to it, which the game polls. Without
//! one there are no keys, and screenshots come from `screencapture`.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};

use super::input::{QUIT, check_buttons, gone, stick};
use super::{Closed, Input};
use crate::config::{HARNESS, Target, with_save};
use crate::live::{self, Deadline, OutOfTime};
use crate::platform;

/// How long the game gets to write a screenshot.
const SHOT: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_millis(100);

/// A game started from `app` with `args` and the harness's `env`, taking
/// input from `control`.
pub struct Mac {
    app: PathBuf,
    args: Vec<String>,
    env: Vec<(String, String)>,
    control: Option<PathBuf>,
    /// The game's own log, where it writes how a run ended.
    log: Option<PathBuf>,
    deadline: Deadline,
    /// The target whose settings lines this writes before each launch.
    claims: Option<Target>,
}

impl Mac {
    pub fn new(
        app: PathBuf,
        args: Vec<String>,
        env: Vec<(String, String)>,
        control: Option<PathBuf>,
    ) -> Self {
        Self {
            app,
            args,
            env,
            control,
            log: None,
            deadline: Deadline::default(),
            claims: None,
        }
    }

    /// This game, writing `target`'s settings lines before each launch:
    /// another target may share its settings file.
    pub fn claiming(self, target: &Target) -> Self {
        Self {
            claims: Some(target.clone()),
            ..self
        }
    }

    /// This game, reading how a run ended from `log`.
    pub fn logging(self, log: Option<PathBuf>) -> Self {
        Self { log, ..self }
    }

    fn control(&self) -> Result<&Path> {
        (self.control.as_deref()).context(
            "the target has no control file, so it takes no keys. Set control on the target",
        )
    }

    fn send(&self, line: &str) -> Result<()> {
        self.deadline.left()?;
        let path = self.control()?;
        let mut file = (OpenOptions::new().create(true).append(true))
            .open(path)
            .with_context(|| format!("opening {}", path.display()))?;
        writeln!(file, "{line}").with_context(|| format!("writing {}", path.display()))
    }

    /// The window number of the game's main window.
    fn window(&self) -> Result<String> {
        let pids = live::pids(&self.app)?;
        ensure!(!pids.is_empty(), "the game isn't running");
        let window = crate::game_window::main_window(&pids)?.context("the game has no window")?;
        Ok(window.id.to_string())
    }
}

/// A control line pressing `buttons` (joined with `+`) for `ms`, or for
/// the game's default when `None`.
pub fn line(buttons: &str, ms: Option<u64>) -> Result<String> {
    check_buttons(buttons)?;
    Ok(match ms {
        Some(ms) => format!("{buttons}~{}", ms as f64 / 1000.0),
        None => buttons.into(),
    })
}

/// The log a Mac app keeps beside the game's saves at `save`
/// (`Library/Application Support/<app>/<title>/save`): by the platform's
/// layout, `Library/Logs/<app>/<title>.log`.
pub fn log_beside(save: &Path) -> Option<PathBuf> {
    let title = save.parent()?;
    let app = title.parent()?;
    let support = app.parent()?;
    if support.file_name()? != "Application Support" {
        return None;
    }
    let name = format!("{}.log", title.file_name()?.to_str()?);
    Some(
        support
            .parent()?
            .join("Logs")
            .join(app.file_name()?)
            .join(name),
    )
}

/// The lines of the game's log that say how its run ended: its
/// crash line, then the launcher's exit code.
fn crash_lines(log: &str) -> Option<String> {
    let last = |text| log.lines().rev().find(|l| l.contains(text));
    let (crash, exit) = (last("] CRASH "), last("host exited"));
    let lines: Vec<_> = [crash, exit].into_iter().flatten().map(str::trim).collect();
    (!lines.is_empty()).then(|| lines.join("; "))
}

impl Input for Mac {
    fn running(&self) -> bool {
        platform::running(&self.app)
    }

    fn crash(&self) -> Option<String> {
        let log = self.log.as_ref()?;
        // The host flushes its log as it goes, a moment after it's gone.
        let found = (0..10).find_map(|try_| {
            std::thread::sleep(Duration::from_millis(500 * u64::from(try_ > 0)));
            crash_lines(&String::from_utf8_lossy(&std::fs::read(log).ok()?))
        })?;
        Some(format!("{found} (log: {})", log.display()))
    }

    fn launch(&mut self, save: Option<&Path>) -> Result<()> {
        if let Some(t) = &self.claims {
            t.claim_settings()?;
        }
        let mut env = with_save(&self.env, save);
        env.push((HARNESS.0.into(), HARNESS.1.into()));
        platform::open_game(&self.app, &self.args, &env, self.control.as_deref())
    }

    /// Every process of the app, the game and its host alike: a host left
    /// behind makes the next install say the game still runs.
    fn quit(&mut self) -> Result<Closed> {
        let pids = live::pids(&self.app)?;
        if !pids.is_empty() {
            Command::new("kill")
                .arg("-TERM")
                .args(pids.iter().map(i32::to_string))
                .status()?;
        }
        gone(self, &self.deadline, QUIT)?;
        Ok(match pids.is_empty() {
            true => Closed::Already,
            false => Closed::Asked,
        })
    }

    /// The app's lowest process: the host, which starts the game and
    /// outlives it.
    fn process(&self) -> Result<Option<u32>> {
        let pids = live::pids(&self.app)?;
        Ok(pids.iter().min().and_then(|&p| u32::try_from(p).ok()))
    }

    /// [`Input::quit`], only while `process` still serves the app: a game
    /// of the app launched since, by someone else, is left alone.
    fn quit_known(&mut self, process: u32) -> Result<Closed> {
        let serves = (live::pids(&self.app)?.iter()).any(|&p| u32::try_from(p) == Ok(process));
        match serves {
            true => self.quit(),
            false => Ok(Closed::Already),
        }
    }

    fn keys(&self) -> Result<()> {
        self.control().map(drop)
    }

    fn press(&mut self, button: &str) -> Result<()> {
        self.send(&line(button, None)?)
    }

    fn hold(&mut self, button: &str, ms: u64) -> Result<()> {
        self.send(&line(button, Some(ms))?)?;
        let hold = Duration::from_millis(ms);
        match self.deadline.left()? {
            Some(left) if left < hold => {
                std::thread::sleep(left);
                Err(OutOfTime.into())
            }
            _ => {
                std::thread::sleep(hold);
                Ok(())
            }
        }
    }

    fn stick(&mut self, direction: &str, ms: u64) -> Result<()> {
        self.hold(&stick(direction), ms)
    }

    fn shot(&mut self, to: &Path) -> Result<()> {
        if self.control.is_none() {
            let window = self.window()?;
            let status = (Command::new("screencapture"))
                .args([format!("-l{window}"), "-x".into()])
                .arg(to)
                .status()?;
            ensure!(status.success(), "screencapture exited with {status}");
            return Ok(());
        }
        let _ = std::fs::remove_file(to);
        let to = std::path::absolute(to)?;
        self.send(&format!("shot {}", to.display()))?;
        let start = Instant::now();
        // The game may still be writing the file when it appears.
        let mut size = None;
        loop {
            let now = std::fs::metadata(&to)
                .ok()
                .map(|m| m.len())
                .filter(|&n| n > 0);
            if now.is_some() && now == size {
                return Ok(());
            }
            self.deadline.left()?;
            if start.elapsed() > SHOT {
                bail!("the game wrote no screenshot in {} s", SHOT.as_secs());
            }
            size = now;
            std::thread::sleep(LOOK);
        }
    }

    fn queue(&mut self, line: &str) -> Result<()> {
        self.send(line)
    }

    fn dump(&mut self) -> Result<()> {
        match self.control {
            Some(_) => self.send("dump"),
            None => Ok(()),
        }
    }

    fn obey(&mut self, deadline: Deadline) {
        self.deadline = deadline;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_sits_in_logs_beside_the_saves() {
        let save = Path::new("/h/Library/Application Support/FakeRunner/0100/save");
        assert_eq!(
            log_beside(save).unwrap(),
            Path::new("/h/Library/Logs/FakeRunner/0100.log")
        );
        assert_eq!(log_beside(Path::new("/h/Games/FakeRunner/0100/save")), None);
    }

    #[test]
    fn a_crash_reads_as_its_crash_line_and_exit() {
        let log = "[dm] frame\n[dm] CRASH sig=11 addr=0 pc=main+0x10\nx0=1\nlauncher: the host exited with 139\n";
        assert_eq!(
            crash_lines(log).unwrap(),
            "[dm] CRASH sig=11 addr=0 pc=main+0x10; launcher: the host exited with 139"
        );
        assert_eq!(crash_lines("[dm] frame\n"), None);
    }

    fn scratch(name: &str) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-play-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn each_step_appends_its_line_to_the_control_file() {
        let dir = scratch("control");
        let control = dir.join("input.txt");
        let mut game = Mac::new(dir.join("none.app"), vec![], vec![], Some(control.clone()));
        game.keys().unwrap();
        game.press("A").unwrap();
        game.press("A+B").unwrap();
        game.hold("ZL", 800).unwrap();
        game.stick("up", 150).unwrap();
        game.stick("down-left", 1000).unwrap();
        game.stick("RUp", 250).unwrap();
        game.dump().unwrap();
        let shot = dir.join("one.png");
        // The game's side: write the frame the line asks for.
        let writer = std::thread::spawn({
            let (control, shot) = (control.clone(), shot.clone());
            move || {
                while !std::fs::read_to_string(&control).unwrap().contains("shot ") {
                    std::thread::sleep(LOOK);
                }
                std::fs::write(shot, b"png").unwrap();
            }
        });
        game.shot(&shot).unwrap();
        writer.join().unwrap();
        let lines = std::fs::read_to_string(&control).unwrap();
        let shot = std::path::absolute(&shot).unwrap();
        assert_eq!(
            lines,
            format!(
                "A\nA+B\nZL~0.8\nLUp~0.15\nLDown+LLeft~1\nRUp~0.25\ndump\nshot {}\n",
                shot.display()
            )
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_game_that_isnt_running_has_no_process() {
        let mac = Mac::new("/FakeApp.app".into(), vec![], vec![], None);
        assert_eq!(mac.process().unwrap(), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_quit_of_a_process_gone_leaves_a_new_game_of_the_app_alone() {
        let mut kid = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let mut mac = Mac::new("/bin/sleep".into(), vec![], vec![], None);
        // A process of the run's game that serves no more, the app running again.
        let gone = u32::MAX;
        let closed = mac.quit_known(gone);
        let alive = kid.try_wait().unwrap().is_none();
        kid.kill().unwrap();
        kid.wait().unwrap();
        assert_eq!(closed.unwrap(), Closed::Already);
        assert!(alive, "the other game was ended");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_running_app_is_its_process() {
        let mut kid = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let mac = Mac::new("/bin/sleep".into(), vec![], vec![], None);
        let found = mac.process();
        kid.kill().unwrap();
        kid.wait().unwrap();
        assert!(found.unwrap().is_some());
    }

    #[test]
    fn a_bad_button_or_no_control_file_is_refused() {
        let dir = scratch("bad");
        let control = dir.join("input.txt");
        let mut game = Mac::new(dir.join("none.app"), vec![], vec![], Some(control.clone()));
        let err = game.press("Start").unwrap_err().to_string();
        assert!(err.contains("Start isn't a button"), "{err}");
        assert!(!control.exists());
        let mut bare = Mac::new(dir.join("none.app"), vec![], vec![], None);
        assert!(bare.keys().unwrap_err().to_string().contains("control"));
        assert!(bare.press("A").is_err());
        bare.dump().unwrap();
    }

    #[test]
    fn a_hold_ends_at_the_deadline_and_nothing_is_sent_past_it() {
        let dir = scratch("late");
        let control = dir.join("input.txt");
        let mut game = Mac::new(dir.join("none.app"), vec![], vec![], Some(control.clone()));
        let deadline = Deadline::default();
        game.obey(deadline.clone());
        deadline.within(Duration::from_millis(200));
        let start = Instant::now();
        assert!(game.hold("A", 5000).unwrap_err().is::<OutOfTime>());
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
        assert!(game.press("B").unwrap_err().is::<OutOfTime>());
        // The hold's line went out before the deadline, the press's didn't.
        assert_eq!(std::fs::read_to_string(&control).unwrap(), "A~5\n");
    }
}
