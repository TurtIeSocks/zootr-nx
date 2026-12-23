//! [`Input`] for a target with a bridge, through its control socket: presses,
//! the stick and shots are requests, each answered once it's done.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

use super::input::{QUIT, check_buttons, gone, stick};
use super::{Boot, Closed, Input, peer};
use crate::live::{Bridge, Deadline, OutOfTime, PATIENCE};
use zootr_services::config::{Target, with_save};

/// The game's frames a second when its status doesn't say: a hold's
/// milliseconds are turned into its frames.
const FPS: f64 = 60.0;

/// How long the game gets to be down once its process was ended.
const DOWN: Duration = Duration::from_secs(2);

/// The target's game started from `app` with `args` and `env`, driven
/// through the socket at `socket`.
pub struct Native {
    app: PathBuf,
    args: Vec<String>,
    env: Vec<(String, String)>,
    socket: PathBuf,
    bridge: Option<Bridge>,
    /// The game's frame rate, read once: a low-heat run plays at 30.
    fps: Option<f64>,
    deadline: Deadline,
    /// The target whose settings lines this writes before each launch.
    claims: Option<Target>,
}

impl Native {
    pub fn new(
        app: PathBuf,
        args: Vec<String>,
        env: Vec<(String, String)>,
        socket: PathBuf,
    ) -> Self {
        Self {
            app,
            args,
            env,
            socket,
            bridge: None,
            fps: None,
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

    /// The connection, made on first use and kept.
    fn bridge(&mut self) -> Result<&Bridge> {
        if self.bridge.is_none() {
            let bridge = Bridge::connect(&self.socket)?;
            self.bridge = Some(bridge.obeying(self.deadline.clone()));
        }
        Ok(self.bridge.as_ref().unwrap())
    }

    /// `cmd`, given `held` longer than [`PATIENCE`] to answer.
    fn send(&mut self, cmd: &str, args: Value, held: Duration) -> Result<Value> {
        self.ask(cmd, args, PATIENCE + held)
    }

    /// `cmd`, answered within `within`. A broken connection is dropped, so
    /// the next request connects again.
    fn ask(&mut self, cmd: &str, args: Value, within: Duration) -> Result<Value> {
        let reply = self.bridge()?.ask(cmd, args, within);
        if reply.is_err() {
            self.bridge = None;
        }
        reply
    }

    /// The game's state, map, whether an event plays or a map loads, and
    /// Link's age, as `status` gives them.
    pub fn status(&mut self) -> Result<Value> {
        self.send("status", Value::Null, Duration::ZERO)
    }

    /// `ms` as the game's frames at its own rate.
    fn frames(&mut self, ms: u64) -> Result<u64> {
        if self.fps.is_none() {
            let fps = self.status()?["fps"].as_f64().filter(|f| *f >= 1.0);
            self.fps = fps.map(f64::round);
        }
        Ok(frames(ms, self.fps.unwrap_or(FPS)))
    }

    /// Ask the game to quit and wait for it to go, `within` for both. One
    /// still up after, whether it answered, refused or never answered the
    /// ask, has the process listening on its socket ended: `process` when
    /// it was read before, and then only while it holds the socket, the ask
    /// included. Out of time from the deadline ends nothing.
    fn quitting(&mut self, process: Option<u32>, within: Duration) -> Result<Closed> {
        let start = Instant::now();
        if let Some(pid) = process
            && !peer::holds(pid, &self.socket)?
        {
            return Ok(Closed::Already);
        }
        // Read first: once a frozen game's queue is full no connect gets through.
        let pid = process.map_or_else(|| peer::peer(&self.socket), Ok);
        if pid.is_err() && !self.running() {
            return Ok(Closed::Already);
        }
        if let Err(e) = self.ask("quit", Value::Null, within.saturating_sub(start.elapsed())) {
            if e.is::<OutOfTime>() {
                return Err(e);
            }
            // A game already gone answers nothing.
            if !self.running() {
                return Ok(Closed::Already);
            }
        }
        match gone(self, &self.deadline, within.saturating_sub(start.elapsed())) {
            Ok(()) => Ok(Closed::Asked),
            Err(e) if e.is::<OutOfTime>() => Err(e),
            Err(e) => {
                let ended = match pid {
                    // A game that went just as the time ran out took its socket.
                    _ if !self.running() => return Ok(Closed::Asked),
                    Ok(pid) => self.end(pid),
                    Err(why) => Err(why.context("nothing was ended")),
                };
                ended.context(e.to_string())
            }
        }
    }

    /// End process `pid`, once it is shown to hold the game's socket, and
    /// say so once the game is down.
    fn end(&self, pid: u32) -> Result<Closed> {
        ensure!(
            peer::holds(pid, &self.socket)?,
            "process {pid} doesn't hold the socket listening on {}",
            self.socket.display()
        );
        peer::end(pid)?;
        let start = Instant::now();
        while self.running() {
            ensure!(
                start.elapsed() < DOWN,
                "ended process {pid}, and a game still answers on {}",
                self.socket.display()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(Closed::Ended)
    }
}

/// `ms` as frames at `fps`, at least one.
fn frames(ms: u64, fps: f64) -> u64 {
    ((ms as f64 * fps / 1000.0).ceil() as u64).max(1)
}

/// Our button names as the socket spells them: `A+LUp` is `A+LUP`.
fn buttons(names: &str) -> Result<String> {
    check_buttons(names)?;
    Ok(names.to_uppercase())
}

impl Input for Native {
    fn running(&self) -> bool {
        Bridge::listening(&self.socket)
    }

    fn launch(&mut self, save: Option<&Path>) -> Result<()> {
        if let Some(t) = &self.claims {
            t.claim_settings()?;
        }
        // The last game's.
        (self.fps, self.bridge) = (None, None);
        let mut game = zootr_game::platform::command(&self.app)
            .args(&self.args)
            .envs(with_save(&self.env, save))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("starting {}", self.app.display()))?;
        // Waited on, or a game that exits stays a zombie for as long as this
        // process runs.
        std::thread::spawn(move || game.wait());
        Ok(())
    }

    fn keys(&self) -> Result<()> {
        Ok(())
    }

    fn hold(&mut self, button: &str, ms: u64) -> Result<()> {
        let args = json!({"buttons": buttons(button)?, "frames": self.frames(ms)?});
        self.send("press", args, Duration::from_millis(ms))
            .map(drop)
    }

    fn stick(&mut self, direction: &str, ms: u64) -> Result<()> {
        self.hold(&stick(direction), ms)
    }

    fn shot(&mut self, to: &Path) -> Result<()> {
        let to = std::path::absolute(to)?;
        self.send("shot", json!({"path": to}), Duration::ZERO)
            .map(drop)
    }

    fn queue(&mut self, line: &str) -> Result<()> {
        if let Some(to) = line.strip_prefix("shot ") {
            return self.shot(Path::new(to));
        }
        let (names, secs) = line.split_once('~').unwrap_or((line, "0.15"));
        let secs: f64 = secs.parse().with_context(|| format!("{line}: no hold"))?;
        let frames = self.frames((secs * 1000.0) as u64)?;
        let args = json!({"buttons": buttons(names)?, "frames": frames, "wait": false});
        self.send("press", args, Duration::ZERO).map(drop)
    }

    fn quit(&mut self) -> Result<Closed> {
        self.quitting(None, QUIT)
    }

    fn process(&self) -> Result<Option<u32>> {
        peer::peer(&self.socket).map(Some)
    }

    fn quit_known(&mut self, process: u32) -> Result<Closed> {
        self.quitting(Some(process), QUIT)
    }

    fn boot(&mut self) -> Result<Option<Boot>> {
        let status = self.status()?;
        let game = &status["game"];
        Ok(Some(
            if status["state"] == "play" && game["loading"] == false && game["event"] == false {
                Boot::Play
            } else if status["frame"].as_u64().unwrap_or(0) > 0 {
                Boot::Menus
            } else {
                Boot::Starting
            },
        ))
    }

    fn obey(&mut self, deadline: Deadline) {
        self.bridge = (self.bridge.take()).map(|b| b.obeying(deadline.clone()));
        self.deadline = deadline;
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::sync::mpsc;

    use super::*;
    use zootr_game::known::map;

    /// A game at 60 frames a second that answers every request with ok, and
    /// hands each request to the test.
    fn fake(name: &str) -> (Native, mpsc::Receiver<Value>, scratch::Scratch) {
        at_rate(name, json!(60.0))
    }

    /// [`fake`], saying `fps` for its frame rate.
    fn at_rate(name: &str, fps: Value) -> (Native, mpsc::Receiver<Value>, scratch::Scratch) {
        let path = scratch::short(&format!("zootr-native-{name}"));
        let listener = UnixListener::bind(&path).unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut out = stream.try_clone().unwrap();
            for line in BufReader::new(stream).lines() {
                let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
                let reply = json!({"id": req["id"], "ok": true, "state": "play", "fps": fps, "map": map::KOKIRI_FOREST_CHILD.get()});
                tx.send(req).unwrap();
                writeln!(out, "{reply}").unwrap();
            }
        });
        (
            Native::new("/none".into(), vec![], vec![], path.to_path_buf()),
            rx,
            path,
        )
    }

    #[test]
    fn steps_map_to_requests() {
        let (mut game, sent, _socket) = fake("steps");
        let next = || {
            let mut req = sent.recv().unwrap();
            req.as_object_mut().unwrap().remove("id");
            req
        };
        game.press("A").unwrap();
        // The first hold reads the frame rate, the rest go by it.
        assert_eq!(next(), json!({"cmd": "status"}));
        assert_eq!(next(), json!({"cmd": "press", "buttons": "A", "frames": 9}));
        game.hold("ZL+A", 1000).unwrap();
        assert_eq!(
            next(),
            json!({"cmd": "press", "buttons": "ZL+A", "frames": 60})
        );
        game.stick("down-left", 500).unwrap();
        assert_eq!(
            next(),
            json!({"cmd": "press", "buttons": "LDOWN+LLEFT", "frames": 30})
        );
        game.queue("LUp+A~0.5").unwrap();
        assert_eq!(
            next(),
            json!({"cmd": "press", "buttons": "LUP+A", "frames": 30, "wait": false})
        );
        game.shot(Path::new("/s/one.png")).unwrap();
        assert_eq!(next(), json!({"cmd": "shot", "path": "/s/one.png"}));
        assert_eq!(
            game.status().unwrap()["map"],
            map::KOKIRI_FOREST_CHILD.get()
        );
        assert_eq!(next(), json!({"cmd": "status"}));
    }

    /// A hold goes by 60 meanwhile.
    #[test]
    fn a_frame_rate_the_game_does_not_say_is_asked_for_again() {
        let (mut game, sent, _socket) = at_rate("no-rate", Value::Null);
        for _ in 0..2 {
            game.hold("A", 1000).unwrap();
            assert_eq!(sent.recv().unwrap()["cmd"], "status");
            assert_eq!(sent.recv().unwrap()["frames"], 60);
        }
    }

    #[test]
    fn a_bad_button_is_caught_before_sending() {
        let (mut game, _, _socket) = fake("bad");
        assert!(
            game.press("Q")
                .unwrap_err()
                .to_string()
                .contains("isn't a button")
        );
    }

    /// Quit waits for the game to go, as on the Mac: here its socket goes
    /// a moment after it answers.
    #[test]
    fn quit_returns_once_the_game_is_gone() {
        let path = scratch::short("zootr-native-quit");
        let listener = UnixListener::bind(&path).unwrap();
        let socket = path.to_path_buf();
        std::thread::spawn(move || {
            // The quit may connect first only to read who listens.
            for stream in listener.incoming() {
                let stream = stream.unwrap();
                let mut out = stream.try_clone().unwrap();
                let mut line = String::new();
                if BufReader::new(stream).read_line(&mut line).unwrap() == 0 {
                    continue;
                }
                let req: Value = serde_json::from_str(&line).unwrap();
                writeln!(out, "{}", json!({"id": req["id"], "ok": true})).unwrap();
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
            std::fs::remove_file(&socket).unwrap();
        });
        let mut game = Native::new("/none".into(), vec![], vec![], path.to_path_buf());
        assert_eq!(game.quit().unwrap(), Closed::Asked);
        assert!(!path.exists());
        assert!(!game.running());
    }

    #[test]
    fn a_quit_with_no_game_up_says_so() {
        let path = scratch::short("zootr-native-none");
        let mut game = Native::new("/none".into(), vec![], vec![], path.to_path_buf());
        assert_eq!(game.quit().unwrap(), Closed::Already);
    }

    /// A refused ask doesn't end the quit: once the time is up the game
    /// still up is ended.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_quit_the_game_refuses_goes_on_to_end_it() {
        let (stays, socket) = super::peer::kids::refusing("zootr-native-stay");
        let mut game = Native::new("/none".into(), vec![], vec![], socket);
        let closed = game.quitting(None, Duration::from_millis(300)).unwrap();
        assert_eq!(closed, Closed::Ended);
        assert!(stays.gone(), "ended");
    }

    /// Its queue is full after one connect, so the quit reads its process
    /// before it asks.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_game_that_never_answers_the_quit_is_ended() {
        let (frozen, socket) = super::peer::kids::frozen("zootr-native-frozen", 0);
        let mut game = Native::new("/none".into(), vec![], vec![], socket);
        let closed = game.quitting(None, Duration::from_millis(300)).unwrap();
        assert_eq!(closed, Closed::Ended);
        assert!(frozen.gone(), "ended");
        assert!(!game.running());
    }

    /// Its queue is full before the quit starts, so the quit finds it by
    /// the socket it holds.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_frozen_game_with_its_queue_full_is_ended() {
        let (frozen, socket) = super::peer::kids::frozen("zootr-native-full", 0);
        let _queued = super::peer::kids::fill(&socket);
        let mut game = Native::new("/none".into(), vec![], vec![], socket);
        let closed = game.quitting(None, Duration::from_millis(300)).unwrap();
        assert_eq!(closed, Closed::Ended);
        assert!(frozen.gone(), "ended");
    }

    /// Its process read while it still answered, the quit ends it within
    /// the time it was given.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_game_whose_process_was_read_before_is_ended_within_the_time_given() {
        let (frozen, socket) = super::peer::kids::frozen("zootr-native-read", 64);
        let mut game = Native::new("/none".into(), vec![], vec![], socket);
        let process = game.process().unwrap();
        assert_eq!(process, Some(frozen.id()));
        let start = Instant::now();
        let closed = game.quitting(process, Duration::from_millis(300));
        assert_eq!(closed.unwrap(), Closed::Ended);
        assert!(start.elapsed() < QUIT, "{:?}", start.elapsed());
        assert!(frozen.gone(), "ended");
    }

    /// A process read before that no longer serves the game: the game now
    /// on its socket is another's, so it is neither asked nor ended.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_stale_process_and_another_game_on_the_socket_send_no_ask() {
        let (mut game, sent, _socket) = fake("zootr-native-moved");
        let idle = super::peer::kids::sleeping();
        assert_eq!(game.quit_known(idle.id()).unwrap(), Closed::Already);
        assert!(sent.try_recv().is_err(), "an ask was sent");
        assert!(game.running(), "the other game stays up");
        assert!(!idle.gone(), "still up");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_socket_two_processes_hold_ends_neither() {
        let (both, socket) = super::peer::kids::forked("zootr-native-two");
        let _queued = super::peer::kids::fill(&socket);
        let (one, two) = (both.id(), both.forked.unwrap());
        let mut game = Native::new("/none".into(), vec![], vec![], socket.clone());
        let err = format!(
            "{:#}",
            game.quitting(None, Duration::from_millis(300)).unwrap_err()
        );
        let mut pids = [one, two];
        pids.sort_unstable();
        assert!(
            err.contains(&format!("processes {pids:?} all hold")),
            "{err}"
        );
        assert!(!both.gone(), "still up");
        assert!(super::peer::holds(two, &socket).unwrap());
        // Dropping `both` ends its process group, the forked one included.
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_quit_past_its_deadline_is_out_of_time_and_ends_nothing() {
        let (frozen, socket) = super::peer::kids::frozen("zootr-native-late-quit", 64);
        let mut game = Native::new("/none".into(), vec![], vec![], socket);
        let deadline = Deadline::default();
        game.obey(deadline.clone());
        deadline.within(Duration::from_millis(200));
        let start = std::time::Instant::now();
        let err = game.quit().unwrap_err();
        assert!(err.is::<OutOfTime>(), "{err:#}");
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
        assert!(!frozen.gone(), "still up");
    }

    #[test]
    fn a_press_the_game_never_answers_ends_at_the_deadline() {
        let path = scratch::short("zootr-native-late");
        let listener = UnixListener::bind(&path).unwrap();
        // A game that hears every request and answers none.
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            for _ in BufReader::new(stream).lines() {}
        });
        let mut game = Native::new("/none".into(), vec![], vec![], path.to_path_buf());
        let deadline = Deadline::default();
        game.obey(deadline.clone());
        deadline.within(Duration::from_millis(200));
        let start = std::time::Instant::now();
        let err = game.press("A").unwrap_err();
        assert!(err.is::<crate::live::OutOfTime>(), "{err:#}");
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn holds_round_up_to_whole_frames() {
        let at60 = |ms| frames(ms, 60.0);
        assert_eq!((at60(0), at60(16), at60(17), at60(150)), (1, 1, 2, 9));
        assert_eq!((frames(150, 30.0), frames(2000, 30.0)), (5, 60));
    }
}
