//! One app running out of sight: its folder, its dev server and its socket.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde_json::Value;
use zootr_game::doors::HANDS;
use zootr_game::platform::{Folder, config_file, user_dir};

use super::wire::{Answer, Ask, PORT, SOCKET, State, What};

/// Longer than the app gives a page to answer.
const ANSWER: Duration = Duration::from_secs(20);

/// The app's windows' saved view state, beside its config.
const UI: &str = "ui.json";

/// The pictures taken, which a new start keeps.
const SHOTS: &str = "shots";

/// For another program to take the port between asking for it and using it.
const PORT_TRIES: usize = 3;

pub(super) struct Instance {
    name: String,
    folder: PathBuf,
}

impl Instance {
    pub(super) fn named(name: &str) -> Result<Self> {
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        // A socket's whole path has to fit in 104 bytes.
        ensure!(
            (1..=32).contains(&name.len()) && name.bytes().all(plain),
            "a name is up to 32 lowercase letters, digits and dashes"
        );
        Ok(Self {
            name: name.to_owned(),
            folder: root()?.join(name),
        })
    }

    pub(super) fn running() -> Result<Vec<Self>> {
        let Ok(entries) = std::fs::read_dir(root()?) else {
            return Ok(Vec::new());
        };
        let mut all: Vec<_> = entries
            .flatten()
            .filter_map(|e| Self::named(e.file_name().to_str()?).ok())
            .filter(Self::is_up)
            .collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(all)
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    fn is_up(&self) -> bool {
        UnixStream::connect(self.folder.join(SOCKET)).is_ok()
    }

    pub(super) fn ask(&self, window: &str, what: What) -> Result<Value> {
        let mut stream = UnixStream::connect(self.folder.join(SOCKET))
            .with_context(|| format!("{} isn't running: `zootr app start` it", self.name))?;
        stream.set_read_timeout(Some(ANSWER))?;
        let window = window.to_owned();
        let mut line = serde_json::to_vec(&Ask { window, what })?;
        line.push(b'\n');
        stream.write_all(&line)?;
        let mut answer = String::new();
        BufReader::new(stream)
            .read_line(&mut answer)
            .context("no answer from the app")?;
        serde_json::from_str::<Answer>(&answer)
            .context("the app quit before it answered")?
            .map_err(|e| anyhow!(e))
    }

    /// Whether `path` is in its own folder.
    pub(super) fn holds(&self, path: &str) -> bool {
        zootr_game::doors::is_inside(Path::new(path), &self.folder)
    }

    pub(super) fn state(&self) -> Result<State> {
        Ok(serde_json::from_value(self.ask("main", What::State)?)?)
    }

    /// The app's process, once it's started.
    pub(super) fn pid(&self) -> Option<u32> {
        let text = std::fs::read_to_string(self.folder.join("pid")).ok()?;
        text.parse().ok()
    }

    /// Forgets the last run's process, whose number may be another's by now.
    pub(super) fn forget_pid(&self) {
        _ = std::fs::remove_file(self.folder.join("pid"));
    }

    /// Ends the process this started, without asking it.
    pub(super) fn kill(&self) -> Result<()> {
        let pid = self.pid().context("it never started")?;
        Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status()?;
        Ok(())
    }

    /// Puts `parts` in place of its windows' saved view state.
    pub(super) fn keep_ui(&self, parts: &Value) -> Result<()> {
        let path = self.folder.join(UI);
        std::fs::write(path, serde_json::to_vec(parts)?).context("its view state")
    }

    /// Where the next picture goes.
    pub(super) fn new_shot(&self) -> Result<PathBuf> {
        let shots = self.folder.join(SHOTS);
        std::fs::create_dir_all(&shots)?;
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
        Ok(shots.join(format!("{}.png", now.as_millis())))
    }

    /// Empties the folder but for its pictures, then puts a copy of the
    /// maintainer's data there unless `fresh`.
    fn set_up(&self, fresh: bool) -> Result<()> {
        // Only the owner may reach the socket.
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.folder)?;
        for entry in std::fs::read_dir(&self.folder)? {
            let entry = entry?;
            if entry.file_name() == SHOTS {
                continue;
            }
            match entry.file_type()?.is_dir() {
                true => std::fs::remove_dir_all(entry.path())?,
                false => std::fs::remove_file(entry.path())?,
            }
        }
        if fresh {
            return Ok(());
        }
        zootr_services::copied::copy_into(&self.folder).context("copying the app's data")?;
        let ui = config_file()?.with_file_name(UI);
        if ui.exists() {
            std::fs::copy(ui, self.folder.join(UI))?;
        }
        Ok(())
    }

    /// Builds the app and opens it on a copy of the maintainer's data, or
    /// on none when `fresh`. Back once its page is up.
    pub(super) fn start(&self, fresh: bool) -> Result<()> {
        ensure!(cfg!(target_os = "macos"), "`zootr app` is Mac only for now");
        ensure!(!self.is_up(), "{} is already running", self.name);
        let app = super::checkout()?.join("app");
        self.set_up(fresh)?;
        let (port, mut server) = self.serve(&app)?;
        // The app holds the server's input open: however the app ends, the
        // input closes and the server goes with it.
        let holds = server.stdin.take().context("the server has no input")?;
        let mut child = self
            .command(&app.join("scripts/dev-runner.sh"), "app.log")?
            .args(["run", "--"])
            .current_dir(app.join("src-tauri"))
            .env(PORT, port.to_string())
            .env("ZOOTR_CONFIG", self.folder.join("config.json"))
            .stdin(Stdio::from(holds))
            .spawn()
            .context("starting the app")?;
        // The runner becomes the app, so this is the app's.
        std::fs::write(self.folder.join("pid"), child.id().to_string())?;
        eprintln!(
            "building the app and opening it: {}",
            self.folder.join("app.log").display()
        );
        while !self.is_up() {
            if let Some(ended) = child.try_wait()? {
                bail!("the app ended ({ended}): {}", self.tail("app.log"));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        self.drawn("main")
    }

    /// Waits for `window`'s page to draw, shown, with something to use on
    /// it. The page can load twice, once more when Vite finds a library it
    /// hasn't bundled, so the same load has to be up two looks in a row.
    pub(super) fn drawn(&self, window: &str) -> Result<()> {
        let load = "!document.hidden && document.querySelector('#root button') \
                    ? performance.timeOrigin : null";
        let until = Instant::now() + Duration::from_secs(60);
        let mut last = None;
        while Instant::now() < until {
            // A look during a load fails, as one before it.
            let now = (self.ask(window, What::Eval(load.into())).ok()).filter(|v| !v.is_null());
            if now.is_some() && now == last {
                return Ok(());
            }
            last = now;
            std::thread::sleep(Duration::from_millis(300));
        }
        bail!("the {window} page never drew: {}", self.tail("vite.log"))
    }

    /// The page's dev server, on a port of its own.
    fn serve(&self, app: &Path) -> Result<(u16, Child)> {
        let vite = app.join("node_modules/.bin/vite");
        ensure!(vite.is_file(), "run `pnpm install` in {}", app.display());
        for _ in 0..PORT_TRIES {
            let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
            let mut server = self
                .command(&vite, "vite.log")?
                .current_dir(app)
                .env(PORT, port.to_string())
                // In CI, Vite doesn't end with its input.
                .env_remove("CI")
                .stdin(Stdio::piped())
                .spawn()?;
            let until = Instant::now() + Duration::from_secs(60);
            while server.try_wait()?.is_none() {
                if TcpStream::connect(("localhost", port)).is_ok() {
                    return Ok((port, server));
                }
                ensure!(Instant::now() < until, "the page's server never started");
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        bail!("the page's server didn't start: {}", self.tail("vite.log"))
    }

    /// `program` for this instance, outliving this command and its shell.
    fn command(&self, program: &Path, log: &str) -> Result<Command> {
        let log = std::fs::File::create(self.folder.join(log))?;
        let mut command = Command::new(program);
        command
            .env(HANDS, &self.folder)
            .stdout(log.try_clone()?)
            .stderr(log)
            .process_group(0);
        Ok(command)
    }

    pub(super) fn stop(&self) -> Result<()> {
        self.ask("main", What::Quit)?;
        let until = Instant::now() + Duration::from_secs(10);
        while self.is_up() {
            ensure!(Instant::now() < until, "{} didn't quit", self.name);
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }

    /// The app's own log since it started.
    pub(super) fn log(&self) -> Result<String> {
        let logs = std::fs::read_dir(self.folder.join("logs")).context("it has no log yet")?;
        let newest = logs.flatten().map(|e| e.path()).max();
        Ok(std::fs::read_to_string(
            newest.context("it has no log yet")?,
        )?)
    }

    /// The end of one of its logs, for an error.
    fn tail(&self, log: &str) -> String {
        let path = self.folder.join(log);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let lines: Vec<_> = text.lines().collect();
        let end = lines[lines.len().saturating_sub(15)..].join("\n");
        format!("{}\n{end}", path.display())
    }
}

fn root() -> Result<PathBuf> {
    Ok(user_dir(Folder::Cache, "HOME")?.join("hands"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_stays_inside_the_folder() {
        assert!(Instance::named("fake-colors-2").is_ok());
        for bad in ["", "../fake", "Fake", "a b", &"a".repeat(33)] {
            assert!(Instance::named(bad).is_err(), "{bad}");
        }
    }
}
