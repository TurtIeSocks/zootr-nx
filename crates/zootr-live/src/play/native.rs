//! [`Input`] for a target with a bridge, through its control socket: presses,
//! the stick and shots are requests, each answered once it's done.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

use super::input::{check_buttons, gone, stick};
use super::{Boot, Closed, Input, peer};
use crate::config::with_save;
use crate::live::{Bridge, Deadline, PATIENCE, out_of_time};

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

    /// `cmd`, given `held` longer than [`PATIENCE`] to answer. A broken
    /// connection is dropped, so the next request connects again.
    fn send(&mut self, cmd: &str, args: Value, held: Duration) -> Result<Value> {
        let reply = self.bridge()?.ask(cmd, args, PATIENCE + held);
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
            self.fps = Some(fps.map_or(FPS, f64::round));
        }
        Ok(frames(ms, self.fps.unwrap_or(FPS)))
    }
}

impl Native {
    /// End process `pid`, once it is shown to hold the game's socket, and
    /// say so once the game is down.
    fn end(&self, pid: u32) -> Result<Closed> {
        peer::holds(pid, &self.socket)?;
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
        crate::platform::command(&self.app)
            .args(&self.args)
            .envs(with_save(&self.env, save))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("starting {}", self.app.display()))?;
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

    /// Asks the game to quit and waits for it. One still up after the full
    /// wait has the process listening on its socket ended.
    fn quit(&mut self) -> Result<Closed> {
        // A game already gone answers nothing. One still up that didn't take
        // the request won't go, so it says why now.
        if let Err(e) = self.send("quit", Value::Null, Duration::ZERO) {
            return match (self.running(), out_of_time(&e)) {
                (false, _) => Ok(Closed::Already),
                (true, true) => Err(e),
                (true, false) => Err(e).context("asking the game to quit"),
            };
        }
        match gone(self, &self.deadline) {
            Ok(()) => Ok(Closed::Asked),
            Err(e) if out_of_time(&e) => Err(e),
            Err(e) => match peer::peer(&self.socket) {
                Ok(pid) => self.end(pid),
                Err(_) => Err(e),
            },
        }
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
    use crate::known::map;

    /// A game that answers every request with ok, and hands each request
    /// to the test.
    fn fake(name: &str) -> (Native, mpsc::Receiver<Value>, scratch::Scratch) {
        let path = scratch::short(&format!("zootr-native-{name}"));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut out = stream.try_clone().unwrap();
            for line in BufReader::new(stream).lines() {
                let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
                let reply = json!({"id": req["id"], "ok": true, "state": "play", "map": map::KOKIRI_FOREST_CHILD.get()});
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
        // The first hold reads the frame rate: the fake says none, so 60.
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
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let socket = path.to_path_buf();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut out = stream.try_clone().unwrap();
            let mut line = String::new();
            BufReader::new(stream).read_line(&mut line).unwrap();
            let req: Value = serde_json::from_str(&line).unwrap();
            writeln!(out, "{}", json!({"id": req["id"], "ok": true})).unwrap();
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
        let _ = std::fs::remove_file(&path);
        let mut game = Native::new("/none".into(), vec![], vec![], path.to_path_buf());
        assert_eq!(game.quit().unwrap(), Closed::Already);
    }

    #[test]
    fn a_quit_the_game_refuses_fails_at_once() {
        let path = scratch::short("zootr-native-stay");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut out = stream.try_clone().unwrap();
            let mut line = String::new();
            BufReader::new(stream).read_line(&mut line).unwrap();
            let req: Value = serde_json::from_str(&line).unwrap();
            let reply =
                json!({"id": req["id"], "ok": false, "error": "refused", "message": "FakeNo"});
            writeln!(out, "{reply}").unwrap();
            // Still up: the listener lives on with this thread.
            std::thread::sleep(Duration::from_secs(5));
        });
        let mut game = Native::new("/none".into(), vec![], vec![], path.to_path_buf());
        let start = std::time::Instant::now();
        let err = format!("{:#}", game.quit().unwrap_err());
        assert!(err.contains("asking the game to quit"), "{err}");
        assert!(start.elapsed() < Duration::from_secs(3));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_press_the_game_never_answers_ends_at_the_deadline() {
        let path = scratch::short("zootr-native-late");
        let _ = std::fs::remove_file(&path);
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
