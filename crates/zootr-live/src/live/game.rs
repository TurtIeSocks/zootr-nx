//! The running game, attached for reads and writes, and the errors that say
//! why it can't be.

use std::path::Path;

use anyhow::{Result, anyhow, bail};

use super::{
    Bridge, Deadline, Memory, Places, global, in_order, is_final, mach, read, read_as, set,
    write_as,
};
use zootr_game::game::Release;
use zootr_game::gamedata::GameData;
use zootr_game::saved::{Reads, Saved, Writes};
use zootr_hook::Build;
use zootr_patch::patch::Hook;
use zootr_services::config::Target;

/// The running game, attached for reads and writes.
pub struct Game {
    mem: Backend,
    pub(super) global: u64,
    release: Release,
    places: Places,
    deadline: Deadline,
}

/// Where the running game's `main` starts, and the build it is: every
/// offset into `main` the live tools read comes from that build's table.
#[derive(Clone, Copy)]
pub struct Main {
    pub base: u64,
    pub build: &'static Build,
}

impl Main {
    pub fn new(base: u64, release: Release) -> Self {
        let build = &Hook::of(release).build;
        Self { base, build }
    }

    /// `off` bytes into `main`.
    pub fn at(&self, off: u32) -> u64 {
        self.base + u64::from(off)
    }

    /// Where `field` (an `offset_of!` into [`Shared`](zootr_hook::Shared)) of
    /// the hook's page sits.
    pub fn shared(&self, field: usize) -> u64 {
        self.at(zootr_hook::list(self.build)) + field as u64
    }
}

/// How a [`Game`] reaches the game's memory.
enum Backend {
    /// The game's task, read directly.
    Mach(u32),
    /// The target's control socket.
    Bridge(Bridge),
}

/// Where a target with a bridge loads the game's `main`.
pub const NATIVE_MAIN: u64 = 0x8002_0000;

impl Memory for Game {
    fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
        self.deadline.left()?;
        match &self.mem {
            Backend::Mach(task) => mach::read(*task, at, len),
            Backend::Bridge(b) => b.read(at, len),
        }
    }

    fn write(&self, at: u64, data: &[u8]) -> Result<()> {
        self.deadline.left()?;
        match &self.mem {
            Backend::Mach(task) => mach::write(*task, at, data),
            Backend::Bridge(b) => b.write(at, data),
        }
    }

    fn write_late(&self, at: u64, data: &[u8]) -> Result<()> {
        match &self.mem {
            Backend::Mach(task) => mach::write(*task, at, data),
            Backend::Bridge(b) => b.write_late(at, data),
        }
    }

    fn read_many(&self, ranges: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
        self.deadline.left()?;
        match &self.mem {
            Backend::Mach(task) => (ranges.iter())
                .map(|&(at, len)| mach::read(*task, at, len))
                .collect(),
            Backend::Bridge(b) => b.read_many(ranges),
        }
    }

    fn batch(&self, writes: &[(u64, &[u8])], reads: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
        self.deadline.left()?;
        match &self.mem {
            Backend::Mach(_) => in_order(self, writes, reads),
            Backend::Bridge(b) => b.batch(writes, reads),
        }
    }

    fn places(&self) -> Option<&Places> {
        Some(&self.places)
    }
}

/// The OS refused to let this build read the game. Waiting for the game
/// won't fix it.
#[derive(Debug)]
pub struct NotSigned {
    pub pid: i32,
}

impl std::fmt::Display for NotSigned {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let exe = std::env::current_exe().unwrap_or_default();
        write!(
            f,
            "this build isn't signed for live reads of process {}\n\
             Build with `make zootr`, or sign this binary:\n  \
             codesign -f -s - --entitlements crates/zootr-cli/live.entitlements {}",
            self.pid,
            exe.display()
        )
    }
}

impl std::error::Error for NotSigned {}

/// The game's hook keeps its memory another way than this build's
/// ([`zootr_hook::LAYOUT`]): the seed was made by another version. Waiting
/// won't fix it, and reading or writing there would hit something else.
#[derive(Debug)]
pub struct OtherHook;

impl std::fmt::Display for OtherHook {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(
            "the seed in this game was made by another version of zootr, so this one \
             leaves the game alone. Reinstall the seed, then restart the game",
        )
    }
}

impl std::error::Error for OtherHook {}

/// Live reads need macOS, or a target with a bridge. Like [`NotSigned`],
/// waiting won't fix it.
#[derive(Debug)]
pub struct Unsupported;

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("live reads need macOS, or a target with a bridge")
    }
}

impl std::error::Error for Unsupported {}

/// What Live says while the game is up but can't be read yet.
pub const STARTING: &str = "Waiting for the game to finish starting";
/// What Live says while the game doesn't answer in time.
pub const SLOW: &str = "The game isn't answering yet";

/// `raw`, under Live's word for a game still starting.
fn starting(raw: anyhow::Error) -> anyhow::Error {
    raw.context(zootr_game::plain::Plain(STARTING.into()))
}

impl Game {
    /// The target's running game: through its bridge when it has one,
    /// else among the processes started from its app.
    pub fn attach(target: &Target) -> Result<Self> {
        // A target that takes either build has none to fall back on.
        let release = target.release.unwrap_or_default();
        match &target.bridge {
            Some(socket) => Self::over(Bridge::connect(socket).map_err(starting)?, release),
            None => Self::find(&target.app, release),
        }
    }

    /// The game behind `bridge`, whose `main` sits at [`NATIVE_MAIN`], and
    /// its GameData global at a fixed offset from it. A build whose ID
    /// isn't there is taken to be `release`. An ID that can't be read is an
    /// error.
    pub fn over(bridge: Bridge, release: Release) -> Result<Self> {
        let mut game = Self {
            deadline: bridge.deadline().clone(),
            mem: Backend::Bridge(bridge),
            global: 0,
            release,
            places: Places::default(),
        };
        game.release = game.running(|_| NATIVE_MAIN)?;
        let main = Main::new(NATIVE_MAIN, game.release);
        game.global = main.at(main.build.got.gamedata.at());
        game.u64(game.global)?;
        Ok(game)
    }

    /// The release whose build ID lies in its own `main`, `main_of` saying
    /// where each build's would start. [`Game::release`] when every ID's
    /// place reads and none holds one.
    fn running(&self, main_of: impl Fn(&Build) -> u64) -> Result<Release> {
        let mut failed = None;
        for h in Hook::all() {
            let at = main_of(&h.build) + u64::from(h.id_at);
            match Memory::read(self, at, h.note().len()) {
                Ok(id) if id == h.note() => return Ok(h.release),
                Ok(_) => {}
                Err(e) if is_final(&e) => return Err(e),
                Err(e) => failed = Some(e),
            }
        }
        if let Some(e) = failed {
            return Err(starting(e.context("reading the game's build ID")));
        }
        log::warn!(
            "no build's ID is in the game: taking it for {}",
            self.release.name()
        );
        Ok(self.release)
    }

    fn find(app: &Path, release: Release) -> Result<Self> {
        let pids = mach::pids(app)?;
        if pids.is_empty() {
            return Err(starting(anyhow!(
                "the game isn't running from {}",
                app.display()
            )));
        }
        // The game runs as two processes, and the OS may refuse one of them
        // while the other, the one holding GameData, lets this build in.
        let mut refused = None;
        for pid in pids {
            let Some(task) = mach::task(pid) else {
                refused.get_or_insert(pid);
                continue;
            };
            for (at, size) in mach::code(task) {
                let Ok(code) = mach::read(task, at, size) else {
                    continue;
                };
                // The system's shared library cache, never the game.
                if code.starts_with(b"dyld") {
                    continue;
                }
                if let Some(global) = global(&code, at) {
                    let mut game = Self {
                        mem: Backend::Mach(task),
                        global,
                        release,
                        places: Places::default(),
                        deadline: Deadline::default(),
                    };
                    game.release = game.running(|b| global - u64::from(b.got.gamedata.at()))?;
                    return Ok(game);
                }
            }
        }
        if let Some(pid) = refused {
            return Err(NotSigned { pid }.into());
        }
        // Said without a name from the dump, which may not be open yet.
        Err(starting(anyhow!("the game's values weren't found in it")))
    }
}

impl Game {
    pub fn global(&self) -> u64 {
        self.global
    }

    /// The build that's running, by its ID in `main`.
    pub fn release(&self) -> Release {
        self.release
    }

    /// Where `main` starts: the GameData global sits at a fixed place in it.
    pub fn main(&self) -> Main {
        let build = &Hook::of(self.release).build;
        Main {
            base: self.global - u64::from(build.got.gamedata.at()),
            build,
        }
    }

    /// The deadline every read and write ends at. Give a clone to the
    /// target's [`Input`](crate::play::Input) so one setting cuts both.
    pub fn deadline(&self) -> &Deadline {
        &self.deadline
    }

    /// The current value, as the Live tab shows it. See [`read`].
    pub fn get(&self, gd: &GameData, hash: u32) -> Result<String> {
        read(self, gd, self.global, hash)
    }

    /// See [`set`].
    pub fn set(&self, hash: u32, value: &str) -> Result<()> {
        set(self, self.global, hash, value)
    }

    /// See [`read_as`].
    pub fn read<K: Reads>(&self, id: Saved<K>) -> Result<K::Value> {
        read_as(self, self.global, id)
    }

    /// See [`write_as`].
    pub fn write<K: Writes>(&self, id: Saved<K>, value: K::Value) -> Result<()> {
        write_as(self, self.global, id, value)
    }

    /// The game's mapped regions: start, size and protection (read 1,
    /// write 2, execute 4). Read directly only.
    pub fn regions(&self) -> Result<Vec<(u64, usize, i32)>> {
        match &self.mem {
            Backend::Mach(task) => Ok(mach::regions(*task)),
            Backend::Bridge(_) => bail!("the bridge can't list regions"),
        }
    }
}

/// Whether an attach that failed with `e` always will: a build that isn't
/// signed for it, a target with no way in, or another version's hook. Any
/// other failure may pass once the game is further on.
pub fn never_attaches(e: &anyhow::Error) -> bool {
    e.is::<NotSigned>() || e.is::<Unsupported>() || e.is::<OtherHook>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::OutOfTime;

    #[test]
    fn a_game_past_its_deadline_fails_before_either_backend() {
        // No task: a direct read fails on its own, but not for time.
        let game = Game {
            mem: Backend::Mach(0),
            global: 0,
            release: Release::V111,
            places: Places::default(),
            deadline: Deadline::default(),
        };
        let read = || Memory::read(&game, 0x1000, 4);
        assert!(!read().unwrap_err().is::<OutOfTime>());
        game.deadline().now();
        assert!(read().unwrap_err().is::<OutOfTime>());
        assert!(
            Memory::write(&game, 0x1000, &[0])
                .unwrap_err()
                .is::<OutOfTime>()
        );
        assert!(
            game.read_many(&[(0x1000, 4)])
                .unwrap_err()
                .is::<OutOfTime>()
        );
        assert!(
            game.batch(&[], &[(0x1000, 4)])
                .unwrap_err()
                .is::<OutOfTime>()
        );
    }
}
