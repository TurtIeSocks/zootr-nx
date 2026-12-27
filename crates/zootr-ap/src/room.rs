//! A local Archipelago room for tests: a two-slot multiworld (Link and
//! Zelda) generated from a preset, hosted by `MultiServer.py` with a FIFO
//! on its stdin, so the server's cheat console can send items.
//!
//! The room runs in its own detached worktree of the Archipelago checkout,
//! whose `worlds/znx` points at the calling checkout's world: the
//! checkout's own link stays as other sessions left it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use zootr_game::zip;

use super::presets::{options, player_yaml};
use super::there::{Pipe, There};

/// The two slots every room holds, Link's first.
pub const SLOTS: [&str; 2] = ["Link", "Zelda"];

/// Archipelago's default port.
pub const PORT: u16 = 38281;

/// The seed rooms and bench runs generate with unless told otherwise.
pub const SEED: u64 = 4646;

/// Where the checkout is, when `--archipelago` isn't given.
pub const ENV: &str = "ZOOTR_ARCHIPELAGO";

/// The server says this once it takes connections.
const LISTENING: &str = "server listening on";

/// The commands a room hosted on another machine is asked with there.
const STATUS: [&str; 3] = ["ap", "room", "status"];
const DOWN: [&str; 3] = ["ap", "room", "down"];

/// How [`Room::status`] starts for a room that's up.
const UP: &str = "up";

/// The Archipelago checkout and the room's own worktree of it.
pub struct Archipelago {
    pub checkout: PathBuf,
    pub worktree: PathBuf,
}

impl Archipelago {
    /// `given`, else [`ENV`]. The worktree lives in `home`.
    pub fn find(given: Option<PathBuf>, home: &Path) -> Result<Self> {
        let checkout = given
            .or_else(|| std::env::var_os(ENV).map(PathBuf::from))
            .with_context(|| format!("where's the Archipelago checkout? --archipelago or {ENV}"))?;
        ensure!(
            checkout.join("Generate.py").exists(),
            "{} isn't an Archipelago checkout",
            checkout.display()
        );
        Ok(Self {
            checkout,
            worktree: home.join("archipelago"),
        })
    }

    fn python(&self) -> PathBuf {
        self.checkout.join(".venv/bin/python")
    }

    /// The worktree at the checkout's HEAD, its `worlds/znx` pointing at
    /// `world`.
    pub fn prepare(&self, world: &Path) -> Result<()> {
        let wt = self.worktree.to_string_lossy();
        match self.worktree.join(".git").exists() {
            false => git(
                &self.checkout,
                &["worktree", "add", "-q", "--detach", &wt, "HEAD"],
            )?,
            true => {
                let head = git(&self.checkout, &["rev-parse", "HEAD"])?;
                git(&self.worktree, &["checkout", "-q", "--detach", &head])?
            }
        };
        let host = self.checkout.join("host.yaml");
        if host.exists() && !self.worktree.join("host.yaml").exists() {
            std::fs::copy(&host, self.worktree.join("host.yaml"))?;
        }
        let link = self.worktree.join("worlds/znx");
        if link.symlink_metadata().is_ok() {
            std::fs::remove_file(&link).or_else(|_| std::fs::remove_dir_all(&link))?;
        }
        let world = world
            .canonicalize()
            .with_context(|| format!("{}", world.display()))?;
        symlink(&world, &link)
    }

    /// Generates both slots from `preset` into `out`, emptied first.
    pub fn generate(&self, preset: &str, seed: u64, out: &Path) -> Result<Generated> {
        let options = options(preset)?;
        let players = self.worktree.join("Players");
        std::fs::remove_dir_all(&players).ok();
        std::fs::create_dir_all(&players)?;
        for slot in SLOTS {
            let file = players.join(format!("{}.yaml", slot.to_lowercase()));
            std::fs::write(file, player_yaml(slot, &options))?;
        }
        std::fs::remove_dir_all(out).ok();
        std::fs::create_dir_all(out)?;
        let mut cmd = Command::new(self.python());
        cmd.current_dir(&self.worktree).arg("Generate.py");
        cmd.arg("--seed").arg(seed.to_string());
        cmd.arg("--player_files_path").arg(&players);
        cmd.arg("--outputpath").arg(out);
        run(&mut cmd).context("Generate.py")?;
        Generated::unpack(out)
    }
}

/// What a generation wrote: the server's file and each slot's.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Generated {
    pub multi: PathBuf,
    /// In [`SLOTS`] order.
    pub slots: [PathBuf; SLOTS.len()],
}

impl Generated {
    /// Opens the zip Archipelago wrote in `out` beside it.
    fn unpack(out: &Path) -> Result<Self> {
        let zip = only(out, |n| n.starts_with("AP_") && n.ends_with(".zip"))?;
        for (name, data) in zip::files(&std::fs::read(&zip)?)? {
            let name = Path::new(&name)
                .file_name()
                .context("a zip entry with no name")?;
            std::fs::write(out.join(name), data)?;
        }
        Self::find(out)
    }

    fn find(out: &Path) -> Result<Self> {
        let multi = only(out, |n| n.ends_with(".archipelago"))?;
        let slot = |i: usize| {
            let end = format!("_P{}_{}.apznx", i + 1, SLOTS[i]);
            only(out, |n| n.ends_with(&end))
        };
        let slots = [slot(0)?, slot(1)?];
        Ok(Self { multi, slots })
    }
}

/// The one file in `dir` whose name `is`.
fn only(dir: &Path, is: impl Fn(&str) -> bool) -> Result<PathBuf> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let path = e?.path();
        if path.file_name().and_then(|n| n.to_str()).is_some_and(&is) {
            found.push(path);
        }
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        n => bail!("{n} matching files in {}, not 1", dir.display()),
    }
}

/// A room that's up, kept in `room.json` so any shell can reach it.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Room {
    /// The server's process group.
    pub pid: u32,
    pub port: u16,
    pub seed: u64,
    pub preset: String,
    pub generated: Generated,
    pub fifo: PathBuf,
    pub log: PathBuf,
    /// The machine hosting it, when that's not this one: the paths above
    /// are there, and every command goes there over ssh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<There>,
}

/// Where a room's console lines go: its FIFO here, or a pipe kept open to
/// it there, so a timed send costs no new ssh connection.
pub enum Console {
    Here(PathBuf),
    There(Pipe),
}

impl Console {
    pub fn send(&mut self, slot: &str, item: &str) -> Result<()> {
        use std::io::Write;
        let line = send_line(slot, item);
        match self {
            Self::Here(fifo) => Ok(std::fs::OpenOptions::new()
                .append(true)
                .open(fifo)?
                .write_all(line.as_bytes())?),
            Self::There(pipe) => pipe.write(&line),
        }
    }
}

/// The room's folder, beside the app's config.
pub fn home() -> Result<PathBuf> {
    Ok(zootr_game::platform::config_file()?.with_file_name("ap-room"))
}

fn state(home: &Path) -> PathBuf {
    home.join("room.json")
}

impl Room {
    /// The room up in `home`, if one is.
    pub fn load(home: &Path) -> Result<Option<Self>> {
        match std::fs::read_to_string(state(home)) {
            Ok(text) => Ok(Some(serde_json::from_str(&text)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn save(&self, home: &Path) -> Result<()> {
        Ok(std::fs::write(
            state(home),
            serde_json::to_string_pretty(self)?,
        )?)
    }

    pub fn address(&self) -> String {
        let host = self.on.as_ref().map_or("localhost", |t| &t.machine.host);
        format!("{host}:{}", self.port)
    }

    /// Hosts a room of `preset` on `there` and fetches Link's slot into
    /// `home`. Refuses while a room is up.
    pub fn up_there(there: There, home: &Path, preset: &str, seed: u64, port: u16) -> Result<Self> {
        Self::clear(home)?;
        let (seed, port) = (seed.to_string(), port.to_string());
        let up = [
            "ap", "room", "up", "--preset", preset, "--seed", &seed, "--port", &port,
        ];
        there.run(
            &[
                &up[..],
                &[
                    "--no-install",
                    "--name",
                    "AP room",
                    "--note",
                    "Hosted for another machine",
                ],
            ]
            .concat(),
        )?;
        Self::fetch(&there, home).map_err(|e| match there.run(&DOWN) {
            Ok(_) => e,
            Err(_) => e.context(format!("the room is still up on {}", there.name)),
        })
    }

    /// The room up on `there`, kept in `home` with Link's slot.
    fn fetch(there: &There, home: &Path) -> Result<Self> {
        let status = there.run(&[&STATUS[..], &["--json"]].concat())?;
        let mut room: Self = serde_json::from_str(&status)?;
        let out = home.join("out");
        std::fs::create_dir_all(&out)?;
        let link = &room.generated.slots[0];
        let here = out.join(link.file_name().context("Link's slot has no name")?);
        std::fs::write(&here, there.read(&link.to_string_lossy())?)?;
        room.generated.slots[0] = here;
        room.on = Some(there.clone());
        room.save(home)?;
        Ok(room)
    }

    /// Forgets a room that's stopped, and refuses one that's up.
    fn clear(home: &Path) -> Result<()> {
        if let Some(room) = Self::load(home)? {
            ensure!(
                !room.still_up(home)?,
                "a room is up at {}: `ap room down` first",
                room.address()
            );
            std::fs::remove_file(state(home)).ok();
        }
        Ok(())
    }

    /// [`Self::alive`], its error saying what to do about a machine that's
    /// gone for good.
    fn still_up(&self, home: &Path) -> Result<bool> {
        self.alive().with_context(|| {
            format!(
                "is the room at {} still up? Delete {} if that machine is gone",
                self.address(),
                state(home).display()
            )
        })
    }

    /// Generates from `preset` and hosts it. Refuses while a room is up.
    pub fn up(
        ap: &Archipelago,
        home: &Path,
        world: &Path,
        preset: &str,
        seed: u64,
        port: u16,
    ) -> Result<Self> {
        Self::clear(home)?;
        ap.prepare(world)?;
        let out = home.join("out");
        let generated = ap.generate(preset, seed, &out)?;
        let fifo = out.join("server.in");
        let log = out.join("server.log");
        run(Command::new("mkfifo").arg(&fifo))?;
        let pid = serve(ap, &generated.multi, port, &fifo, &log)?;
        let room = Self {
            pid,
            port,
            seed,
            preset: preset.to_owned(),
            generated,
            fifo,
            log,
            on: None,
        };
        room.settle(home)
    }

    /// The room, once its server listens and its file is kept. A server
    /// that can't be both is stopped.
    fn settle(self, home: &Path) -> Result<Self> {
        let listening = self.wait_listening(Duration::from_secs(90));
        if let Err(e) = listening.and_then(|()| self.save(home)) {
            self.stop().ok();
            return Err(e);
        }
        Ok(self)
    }

    fn wait_listening(&self, limit: Duration) -> Result<()> {
        let start = Instant::now();
        while start.elapsed() < limit {
            let log = std::fs::read_to_string(&self.log).unwrap_or_default();
            if log.contains(LISTENING) {
                return Ok(());
            }
            ensure!(self.running()?, "the server stopped:\n{}", tail(&log, 10));
            std::thread::sleep(Duration::from_millis(250));
        }
        bail!("the server didn't listen within {} s", limit.as_secs())
    }

    /// Whether the server is still running, wherever it is. An error when
    /// its machine doesn't answer.
    fn alive(&self) -> Result<bool> {
        match self.on {
            Some(_) => Ok(self.look()?.0),
            None => self.running(),
        }
    }

    /// Whether the server's process runs on this machine. Its command line
    /// says so: after a restart the pid can be another program's.
    fn running(&self) -> Result<bool> {
        let pid = self.pid.to_string();
        named(&self.generated.multi.to_string_lossy(), || {
            let line = Command::new("ps")
                .args(["-ww", "-o", "command=", "-p", &pid])
                .output()
                .context("ps")?;
            Ok(String::from_utf8_lossy(&line.stdout).into_owned())
        })
    }

    /// Whether the server is up, and its log's tail without its public
    /// address.
    fn look(&self) -> Result<(bool, String)> {
        let Some(there) = &self.on else {
            let log = std::fs::read_to_string(&self.log).unwrap_or_default();
            return Ok((self.running()?, tail(&log, 8)));
        };
        let status = there.run(&STATUS)?;
        let (state, log) = status.split_once('\n').unwrap_or((&status, ""));
        Ok((state.starts_with(UP), log.trim_end().to_owned()))
    }

    /// A line on the room's state, then its server log's tail.
    pub fn status(&self) -> Result<String> {
        let (up, log) = self.look()?;
        let state = if up { UP } else { "stopped" };
        let (address, preset, seed) = (self.address(), &self.preset, self.seed);
        Ok(format!(
            "{state} at {address} ({preset}, seed {seed})\n{log}"
        ))
    }

    /// Sends `item` to `slot` through the server's cheat console.
    pub fn send(&self, slot: &str, item: &str) -> Result<()> {
        ensure!(self.alive()?, "the room's server isn't running");
        self.console()?.send(slot, item)
    }

    /// The room's console, to send through again and again.
    pub fn console(&self) -> Result<Console> {
        Ok(match &self.on {
            None => Console::Here(self.fifo.clone()),
            Some(there) => Console::There(there.pipe(&self.fifo.to_string_lossy())?),
        })
    }

    /// Stops the server of a room that's up.
    fn stop(&self) -> Result<()> {
        if let Some(there) = &self.on {
            return there.run(&DOWN).map(drop);
        }
        let group = format!("-{}", self.pid);
        run(Command::new("kill").args(["-TERM", "--", &group]))
    }

    /// Stops the server and forgets the room. One that couldn't be stopped
    /// is kept.
    pub fn down(self, home: &Path) -> Result<()> {
        if self.still_up(home)? {
            self.stop()?;
        }
        std::fs::remove_file(state(home))?;
        Ok(())
    }
}

fn send_line(slot: &str, item: &str) -> String {
    format!("/send {slot} {item}\n")
}

/// The last `n` lines of `log`, leaving out the line naming the public
/// address the server found and Python's warnings.
fn tail(log: &str, n: usize) -> String {
    let noise = |l: &&str| {
        l.starts_with("Hosting game at")
            || l.contains("Warning:")
            || l.starts_with("  import ")
            || l.starts_with("  warnings.warn")
    };
    let lines: Vec<&str> = log.lines().filter(|l| !noise(l)).collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// The longest wait between two reads of a process's command line.
const STARTING: Duration = Duration::from_millis(64);

/// Whether the process whose command line `line` reads names `multi`. One
/// just started shows no arguments until its program is loaded, so a live
/// process that names something else is read again, a little later each
/// time. No line at all is no process.
fn named(multi: &str, mut line: impl FnMut() -> Result<String>) -> Result<bool> {
    let mut wait = Duration::from_millis(1);
    loop {
        let line = line()?;
        if line.contains(multi) {
            return Ok(true);
        }
        if line.trim().is_empty() || wait > STARTING {
            return Ok(false);
        }
        std::thread::sleep(wait);
        wait *= 2;
    }
}

/// The server's shell line: `MultiServer.py` with the FIFO as its stdin and
/// its output to the log. The FIFO is opened to read and write, so a writer
/// closing it is no end of file. No pipeline: the shell waits for every
/// command of one, and would outlive the server.
#[cfg(unix)]
const SERVE: &str = r#"exec "$2" MultiServer.py --port "$3" "$4" > "$5" 2>&1 0<> "$1""#;

/// Starts `MultiServer.py` on `multi` in its own process group, its stdin
/// fed from `fifo`.
#[cfg(unix)]
fn serve(ap: &Archipelago, multi: &Path, port: u16, fifo: &Path, log: &Path) -> Result<u32> {
    use std::os::unix::process::CommandExt;
    let args = [fifo, &ap.python(), Path::new(&port.to_string()), multi, log]
        .map(|p| p.as_os_str().to_owned());
    if cfg!(target_os = "linux")
        && Command::new("systemd-run")
            .arg("--version")
            .output()
            .is_ok()
    {
        return serve_unit(ap, port, &args);
    }
    let child = Command::new("sh")
        .current_dir(&ap.worktree)
        .env("PYTHONUNBUFFERED", "1")
        .args(["-c", SERVE, "sh"])
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .context("starting MultiServer.py")?;
    Ok(child.id())
}

/// The server as a user unit of systemd. Where a session's processes die
/// with it, a room started over ssh would stop as the command returns; a
/// unit outlives it. Its main process leads its own group, as above.
#[cfg(unix)]
fn serve_unit(ap: &Archipelago, port: u16, args: &[std::ffi::OsString]) -> Result<u32> {
    let unit = format!("zootr-ap-room-{port}");
    Command::new("systemctl")
        .args(["--user", "reset-failed", &unit])
        .output()
        .ok();
    run(Command::new("systemd-run")
        .args(["--user", "--quiet", "--collect", &format!("--unit={unit}")])
        .arg("--setenv=PYTHONUNBUFFERED=1")
        .arg(format!("--working-directory={}", ap.worktree.display()))
        .args(["sh", "-c", SERVE, "sh"])
        .args(args))?;
    let pid = output(
        Command::new("systemctl").args(["--user", "show", "-p", "MainPID", "--value", &unit]),
    )?;
    match pid.trim().parse()? {
        0 => bail!("the room's unit {unit} didn't start"),
        pid => Ok(pid),
    }
}

#[cfg(not(unix))]
fn serve(_: &Archipelago, _: &Path, _: u16, _: &Path, _: &Path) -> Result<u32> {
    bail!("rooms run on macOS and Linux")
}

#[cfg(unix)]
fn symlink(from: &Path, to: &Path) -> Result<()> {
    Ok(std::os::unix::fs::symlink(from, to)?)
}

#[cfg(not(unix))]
fn symlink(_: &Path, _: &Path) -> Result<()> {
    bail!("rooms run on macOS and Linux")
}

fn run(cmd: &mut Command) -> Result<()> {
    output(cmd).map(drop)
}

/// Runs `git -C dir args`, its stdout trimmed on success.
pub fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = output(Command::new("git").arg("-C").arg(dir).args(args));
    let out = out.with_context(|| format!("git {args:?} in {}", dir.display()))?;
    Ok(out.trim().to_owned())
}

/// Runs `cmd`, its stdout on success, else its stderr's tail as the error.
fn output(cmd: &mut Command) -> Result<String> {
    let out = cmd
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("{cmd:?}"))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    ensure!(
        out.status.success(),
        "{:?} failed:\n{}",
        cmd.get_program(),
        tail(&text(&out.stderr), 15)
    );
    Ok(text(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_send_is_one_cheat_console_line() {
        assert_eq!(
            send_line("Link", "Forest Medallion"),
            "/send Link Forest Medallion\n"
        );
    }

    #[test]
    fn the_log_tail_leaves_out_the_public_address_and_warnings() {
        let log = "a\nHosting game at 203.0.113.9:38281 (No password)\nb\nx.py:7: UserWarning: old\n  import y\nc";
        assert_eq!(tail(log, 2), "b\nc");
        assert_eq!(tail(log, 9), "a\nb\nc");
    }

    /// What `ps` shows of a process that hasn't loaded its program yet.
    const LOADING: &str = "[sh]\n";
    const MULTI: &str = "/rooms/AP_1.archipelago";

    #[test]
    fn a_process_still_loading_its_program_is_read_again() {
        let server = format!("sh MultiServer.py --port 1 {MULTI}\n");
        let mut lines = [LOADING, LOADING, &server].into_iter();
        assert!(named(MULTI, || Ok(lines.next().unwrap().to_owned())).unwrap());
    }

    #[test]
    fn no_process_is_no_server_at_the_first_read() {
        let mut reads = 0;
        let gone = || {
            reads += 1;
            Ok(String::new())
        };
        assert!(!named(MULTI, gone).unwrap());
        assert_eq!(reads, 1);
    }

    #[test]
    fn a_process_that_never_names_the_multiworld_isnt_the_server() {
        assert!(!named(MULTI, || Ok(LOADING.to_owned())).unwrap());
    }

    /// A room of process `pid` in `home`, not saved.
    fn room(home: &Path, pid: u32) -> Room {
        Room {
            pid,
            port: PORT,
            seed: SEED,
            preset: "defaults".into(),
            generated: Generated {
                multi: home.join("AP_1.archipelago"),
                slots: ["AP_1_P1_Link.apznx".into(), "AP_1_P2_Zelda.apznx".into()],
            },
            fifo: home.join("server.in"),
            log: home.join("server.log"),
            on: None,
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_server_s_process_reads_the_fifo_and_ends_with_the_server() {
        let home = scratch::dir("zootr-serve");
        std::fs::create_dir_all(&home).unwrap();
        // A server that says two lines back and stops.
        let server = r#"read a; echo "$a"; read b; echo "$b""#;
        std::fs::write(home.join("MultiServer.py"), server).unwrap();
        let mut room = room(&home, 0);
        run(Command::new("mkfifo").arg(&room.fifo)).unwrap();
        let mut child = Command::new("sh")
            .current_dir(&home)
            .args(["-c", SERVE, "sh"])
            .args([&room.fifo, Path::new("sh"), Path::new("1")])
            .args([&room.generated.multi, &room.log])
            .spawn()
            .unwrap();
        room.pid = child.id();
        assert!(room.running().unwrap());
        let mut console = room.console().unwrap();
        console.send("Link", "Kokiri Sword").unwrap();
        console.send("Zelda", "Deku Shield").unwrap();
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            assert!(start.elapsed() < Duration::from_secs(20), "it outlives it");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!room.running().unwrap());
        assert_eq!(
            std::fs::read_to_string(&room.log).unwrap(),
            "/send Link Kokiri Sword\n/send Zelda Deku Shield\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn another_program_s_process_isnt_the_server() {
        let home = scratch::dir("zootr-pid");
        assert!(!room(&home, std::process::id()).running().unwrap());
    }

    /// A room nothing records would be left running with no way to it.
    #[cfg(unix)]
    #[test]
    fn a_server_whose_room_file_wont_save_is_stopped() {
        use std::os::unix::process::CommandExt;
        let home = scratch::dir("zootr-unsaved");
        std::fs::create_dir_all(state(&home)).unwrap();
        let mut room = room(&home, 0);
        std::fs::write(&room.log, LISTENING).unwrap();
        // The shell's arguments name the multiworld, as the server's do.
        let mut child = Command::new("sh")
            .args(["-c", "sleep 30; :", "sh"])
            .arg(&room.generated.multi)
            .process_group(0)
            .spawn()
            .unwrap();
        room.pid = child.id();
        assert!(room.settle(&home).is_err());
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            assert!(start.elapsed() < Duration::from_secs(10), "it runs on");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_room_whose_machine_doesnt_answer_is_kept() {
        let home = scratch::dir("zootr-far-room");
        std::fs::create_dir_all(&home).unwrap();
        let mut room = room(&home, 7);
        // No host has a space in its name, so ssh gives up at once.
        let machine = super::super::there::Machine {
            ssh: "no host".into(),
            ..Default::default()
        };
        room.on = Some(There {
            name: "far".into(),
            machine,
        });
        room.save(&home).unwrap();
        assert!(Room::clear(&home).is_err());
        assert!(room.down(&home).is_err());
        assert!(Room::load(&home).unwrap().is_some());
    }

    #[test]
    fn the_room_round_trips_through_its_file() {
        let home = scratch::dir("zootr-room");
        std::fs::create_dir_all(&home).unwrap();
        assert_eq!(Room::load(&home).unwrap(), None);
        let room = room(&home, 7);
        room.save(&home).unwrap();
        assert_eq!(room.address(), "localhost:38281");
        assert_eq!(Room::load(&home).unwrap().as_ref(), Some(&room));
        // Hosted elsewhere: the same file, and the address that machine is
        // reached at.
        let far = There {
            name: "far".into(),
            machine: super::super::there::Machine {
                host: "10.0.0.2".into(),
                ..Default::default()
            },
        };
        let room = Room {
            on: Some(far),
            ..room
        };
        room.save(&home).unwrap();
        assert_eq!(room.address(), "10.0.0.2:38281");
        assert_eq!(Room::load(&home).unwrap(), Some(room));
    }

    #[test]
    fn a_generation_s_files_are_found_by_slot() {
        let out = scratch::dir("zootr-gen");
        std::fs::create_dir_all(&out).unwrap();
        for f in [
            "AP_5.archipelago",
            "AP_5_P1_Link.apznx",
            "AP_5_P2_Zelda.apznx",
            "AP_5_Spoiler.txt",
        ] {
            std::fs::write(out.join(f), "").unwrap();
        }
        let g = Generated::find(&out).unwrap();
        assert_eq!(g.multi, out.join("AP_5.archipelago"));
        assert_eq!(
            g.slots,
            [
                out.join("AP_5_P1_Link.apznx"),
                out.join("AP_5_P2_Zelda.apznx")
            ]
        );
    }
}
