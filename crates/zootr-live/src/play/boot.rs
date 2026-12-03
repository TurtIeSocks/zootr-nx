//! Starting the game into play from a save folder, or a new file, with no
//! frame read: A goes in whenever the menus are up. Continue is the first
//! choice when a save exists and New Game the only one when none does, so
//! A alone gets through either.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail, ensure};

use super::{Boot, Input, Launch};
use crate::build::{self, Status};
use crate::config::{Config, Target};
use crate::dev::Dev;
use crate::kept;
use crate::live::{self, Game};
use crate::{gifts, recorder};

/// How long a start gets: the first one prepares shaders.
pub const LIMIT: Duration = Duration::from_secs(600);
/// How often a start looks at how far it has got.
pub const LOOK: Duration = Duration::from_secs(2);
/// How long a game whose title can't be read gets before A goes in: the
/// Mac's title takes buttons after about 34 s, and one sent sooner lands
/// in the menus.
const TITLE: Duration = Duration::from_secs(42);
/// Run folders kept under `boot/`.
const KEEP: usize = 10;
/// The target's shader cache, which it keeps beside the save folder
/// it's given. A run folder links them to the shared ones, or every run
/// compiles every shader from nothing.
const SHADER_CACHE: [&str; 2] = ["pso_archive", "pso_user.tsv"];

/// What a start plays.
pub enum Start {
    /// Continue the save in this folder. The run plays a copy of it.
    Save(PathBuf),
    /// A new file on the installed seed.
    New,
}

/// The run's own save folder, `boot/<time>-<name>/save` beside the app's
/// live logs: a copy of a `Save`, or empty for `New`. Keeps the newest
/// [`KEEP`] runs.
pub fn prepare(start: &Start, name: &str) -> Result<PathBuf> {
    let run = super::folder("boot", name)?;
    let save = run.join("save");
    std::fs::create_dir_all(&save)?;
    if let Start::Save(from) = start {
        restore(from, &save).with_context(|| format!("copying {}", from.display()))?;
    }
    let runs = std::fs::read_dir(run.parent().context("a run has a folder")?)?;
    recorder::keep_newest(runs.filter_map(|e| Some(e.ok()?.path())), KEEP)?;
    Ok(save)
}

/// A boot on a held slot that reached play: the run's save folder and
/// the process serving the game, once its socket had one.
#[derive(Debug)]
pub struct Booted {
    pub save: PathBuf,
    pub process: Option<u32>,
}

/// A boot that didn't reach play.
#[derive(Debug)]
pub enum Unbooted {
    /// Refused before anything was launched: the slot is as it was.
    Refused(anyhow::Error),
    /// The game was launched and never reached play. `process` serves it,
    /// once its socket had one.
    Failed {
        error: anyhow::Error,
        process: Option<u32>,
    },
}

impl Unbooted {
    fn error(&self) -> &anyhow::Error {
        match self {
            Unbooted::Refused(error) | Unbooted::Failed { error, .. } => error,
        }
    }
}

impl std::fmt::Display for Unbooted {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.error())
    }
}

impl std::error::Error for Unbooted {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.error().chain().nth(1)
    }
}

/// A boot sorted by its launch: a failure in `launch`, up to and with the
/// launch, refuses it; one in `play` fails it, with the process read so far.
pub fn sorted<T: ?Sized, R>(
    on: &mut T,
    launch: impl FnOnce(&mut T) -> Result<R>,
    play: impl FnOnce(&mut T, &mut Option<u32>) -> Result<()>,
) -> Result<(R, Option<u32>), Unbooted> {
    let launched = launch(on).map_err(Unbooted::Refused)?;
    let mut process = None;
    play(on, &mut process).map_err(|error| Unbooted::Failed { error, process })?;
    Ok((launched, process))
}

/// Start the game on `launch` from a run folder of its own, once `held`
/// says this run holds the slot, into play. Once Link is in play the
/// bottle tutorial is marked done, unless `tutorial` keeps it.
pub fn held(
    input: &mut impl Input,
    target: &Target,
    launch: &Launch,
    held: impl FnOnce() -> Result<()>,
    tutorial: bool,
    limit: Duration,
) -> Result<Booted, Unbooted> {
    let launch = |input: &mut _| {
        held()?;
        let (from, name) = match launch {
            Launch::Kept(name) => (Start::Save(kept::path(name)?), name.as_str()),
            Launch::New => (Start::New, "new"),
        };
        let save = prepare(&from, name)?;
        launched(input, target, Some(&save))?;
        Ok(save)
    };
    let play = |input: &mut _, process: &mut _| {
        into_play(
            input,
            |since| by_memory(target, since),
            (limit, LOOK),
            process,
        )?;
        if !tutorial {
            let game = Game::attach(target)?;
            for flag in gifts::BOTTLE_TUTORIAL_DONE {
                game.set(live::hash(flag)?, "true")?;
            }
        }
        Ok(())
    };
    let (save, process) = sorted(input, launch, play)?;
    Ok(Booted { save, process })
}

/// Start the game on `save` (its own saves when `None`) and press A
/// through the menus until play. A target with no `{save}` harness line
/// gets `save` restored over its save folder instead.
pub fn boot(
    input: &mut impl Input,
    target: &Target,
    save: Option<&Path>,
    limit: Duration,
) -> Result<()> {
    started(input, target, save, limit)?;
    Ok(())
}

/// [`boot`], sorted by its launch.
fn started(
    input: &mut impl Input,
    target: &Target,
    save: Option<&Path>,
    limit: Duration,
) -> Result<((), Option<u32>), Unbooted> {
    let launch = |input: &mut _| launched(input, target, save);
    let look = |since| by_memory(target, since);
    let play = |input: &mut _, process: &mut _| into_play(input, look, (limit, LOOK), process);
    sorted(input, launch, play)
}

/// Launch the game on `save` once none is running and it's built.
fn launched(input: &mut impl Input, target: &Target, save: Option<&Path>) -> Result<()> {
    ensure!(
        !input.running(),
        "the game is already running, and it may be the maintainer's"
    );
    built(target)?;
    launch(input, target, save)
}

/// Launch the game on `save`.
fn launch(input: &mut impl Input, target: &Target, save: Option<&Path>) -> Result<()> {
    match save {
        Some(from) if !target.names_save() => {
            ensure!(
                std::fs::read_dir(from)?.next().is_some(),
                "a new file needs a {{save}} line in {}'s harness env: \
                 start from a kept new file with `--save` instead",
                target.name
            );
            let to = (target.save_dir.as_ref())
                .with_context(|| format!("{} has no save folder to restore into", target.name))?;
            restore(from, to).context("restoring the save")?;
            input.launch(None)
        }
        _ => {
            if let Some(save) = save {
                share_cache(target, save)?;
            }
            input.launch(save)
        }
    }
}

/// Make sure a game that bakes the hook patch in was built with the one
/// installed: rebuild it when it has a command, since no one waits on a
/// harness run, else refuse, since a run on an older hook means nothing.
pub fn built(target: &Target) -> Result<()> {
    match build::status(target) {
        Some(status) if status.stale() => {
            let text = status.text(&target.name).unwrap_or_default();
            if !target
                .rebuild
                .as_ref()
                .is_some_and(|r| !r.command.is_empty())
            {
                bail!("{text}. It has no rebuild command, so rebuild it by hand first");
            }
            eprintln!("{text}: rebuilding it first");
            let game = Config::load()?.game;
            let run = crate::progress::Run::silent().with(build::echo);
            build::rebuild(target, game.as_deref(), &run)?;
        }
        Some(status @ Status::Unrecorded) => {
            eprintln!("{}", status.text(&target.name).unwrap_or_default());
        }
        _ => {}
    }
    Ok(())
}

/// Link the shader cache beside `target`'s own save folder into the run
/// folder holding `save`. Pruning a run removes the links, never what
/// they point to.
fn share_cache(target: &Target, save: &Path) -> Result<()> {
    let shared = target.save_dir.as_deref().and_then(Path::parent);
    let (Some(shared), Some(run)) = (shared, save.parent()) else {
        return Ok(());
    };
    link_cache(shared, run)
}

fn link_cache(shared: &Path, run: &Path) -> Result<()> {
    for name in SHADER_CACHE {
        let (from, to) = (shared.join(name), run.join(name));
        if from.exists() && to.symlink_metadata().is_err() {
            link(&from, &to).with_context(|| format!("linking {}", to.display()))?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

#[cfg(windows)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    match from.is_dir() {
        true => std::os::windows::fs::symlink_dir(from, to),
        false => std::os::windows::fs::symlink_file(from, to),
    }
}

/// Press A whenever the game is in its menus, until play. `look` says how
/// far a start has got, by the time since launch, for an input that can't.
/// A failed status or press is retried, and one in the last pass says why
/// a start that never got there failed.
fn into_play(
    input: &mut impl Input,
    look: impl Fn(Duration) -> Boot,
    (limit, tick): (Duration, Duration),
    process: &mut Option<u32>,
) -> Result<()> {
    let start = Instant::now();
    let mut seen = false;
    let mut last: Option<anyhow::Error> = None;
    loop {
        if start.elapsed() > limit {
            let never = "the game never reached play";
            return Err(last.map_or_else(|| anyhow!(never), |e| e.context(never)));
        }
        sleep(tick);
        // Once up, a game that's gone has crashed or quit: waiting out the
        // limit would only hide it.
        match input.running() {
            true => {
                seen = true;
                if process.is_none() {
                    *process = input.process().ok().flatten();
                }
            }
            false if seen => bail!(
                "the game quit before play{}",
                input.crash().map(|c| format!(": {c}")).unwrap_or_default()
            ),
            false => {}
        }
        let boot = match input.boot() {
            Ok(Some(boot)) => boot,
            Ok(None) => look(start.elapsed()),
            Err(e) => {
                last = Some(e.context("asking how far the start has got"));
                continue;
            }
        };
        last = match boot {
            Boot::Play => return Ok(()),
            Boot::Menus => input.press("A").err().map(|e| e.context("pressing A")),
            Boot::Starting => None,
        };
    }
}

/// How far a start has got, by the game's memory: menus once the title's
/// menu opens (or [`TITLE`] after launch, when it can't be read), and play
/// once a map is up with no load or event. An event after play (a new
/// file's opening talk) counts as menus, so A presses through it.
fn by_memory(target: &Target, since: Duration) -> Boot {
    let timed = || match since > TITLE {
        true => Boot::Menus,
        false => Boot::Starting,
    };
    let Ok(dev) = Game::attach(target).and_then(Dev::new) else {
        return timed();
    };
    match dev.state() {
        Ok(s) if !s.map.is_empty() && !s.loading && !s.event => Boot::Play,
        _ if dev.title_open().unwrap_or(false) => Boot::Menus,
        _ => timed(),
    }
}

/// Make the save folder `to` the one at `from`. Whatever save `from`
/// lacks goes: the game keeps writing autosaves into slots `from` never
/// had, and Continue loads the newest. At `to`'s top level that's its
/// `slot_NN` folders and `.sav` files, so its other neighbours of the
/// save stay; below it, everything.
pub fn restore(from: &Path, to: &Path) -> Result<()> {
    mirror(from, to, kept::is_save)
}

fn mirror(from: &Path, to: &Path, prune: fn(&str, bool) -> bool) -> Result<()> {
    std::fs::create_dir_all(to)?;
    let mut kept = HashSet::new();
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            mirror(&entry.path(), &dest, |_, _| true)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
        kept.insert(entry.file_name());
    }
    for entry in std::fs::read_dir(to)? {
        let entry = entry?;
        let dir = entry.file_type()?.is_dir();
        let name = entry.file_name();
        if kept.contains(&name) || !prune(&name.to_string_lossy(), dir) {
            continue;
        }
        match dir {
            true => std::fs::remove_dir_all(entry.path())?,
            false => std::fs::remove_file(entry.path())?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use anyhow::bail;

    use super::*;

    /// A game that reports nothing of its own start, counting presses
    /// and launches.
    #[derive(Default)]
    struct Fake {
        presses: Vec<String>,
        launches: u32,
        /// How many more times it reads as running, once launched.
        up: Cell<u32>,
        /// Refuse every press.
        no_keys: bool,
        /// Fail this many status requests first.
        no_status: u32,
        /// The process serving it, once it runs.
        pid: Option<u32>,
    }

    impl Input for Fake {
        fn running(&self) -> bool {
            let up = self.up.get();
            self.up.set(up.saturating_sub(1));
            up > 0
        }
        fn crash(&self) -> Option<String> {
            Some("CRASH sig=11".into())
        }
        fn launch(&mut self, _: Option<&Path>) -> Result<()> {
            self.launches += 1;
            Ok(())
        }
        fn keys(&self) -> Result<()> {
            bail!("no control file")
        }
        fn hold(&mut self, button: &str, _: u64) -> Result<()> {
            ensure!(!self.no_keys, "no control file");
            self.presses.push(button.into());
            Ok(())
        }
        fn stick(&mut self, _: &str, _: u64) -> Result<()> {
            bail!("no stick")
        }
        fn boot(&mut self) -> Result<Option<Boot>> {
            if self.no_status > 0 {
                self.no_status -= 1;
                bail!("the bridge is down");
            }
            Ok(None)
        }
        fn shot(&mut self, _: &Path) -> Result<()> {
            bail!("no shot")
        }
        fn process(&self) -> Result<Option<u32>> {
            Ok(self.pid)
        }
    }

    const QUICK: (Duration, Duration) = (Duration::from_millis(200), Duration::ZERO);

    fn fake_target(name: &str, mod_dir: PathBuf) -> Target {
        Target {
            name: name.into(),
            app: "nothing runs this".into(),
            mod_dir,
            settings_file: None,
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release: None,
        }
    }

    #[test]
    fn a_stale_target_with_no_command_refuses_before_launch() {
        let dir = scratch::dir("zootr-boot-stale");
        let mod_dir = dir.join("mods/zootr");
        std::fs::create_dir_all(mod_dir.join("exefs")).unwrap();
        std::fs::write(mod_dir.join("exefs/zootr.pchtxt"), "@stop\n").unwrap();
        std::fs::write(
            dir.join("exefs_patches.txt"),
            "# fake build\nzootr\tzootr.pchtxt\t00000000\tcode\t\n",
        )
        .unwrap();
        let target = fake_target("FakeBaked", mod_dir);
        let mut game = Fake::default();
        let err = boot(&mut game, &target, None, Duration::ZERO).unwrap_err();
        let err = err.to_string();
        assert!(err.contains("FakeBaked needs a rebuild"), "{err}");
        assert!(err.contains("rebuild it by hand"), "{err}");
        assert_eq!(game.launches, 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_boot_on_a_slot_not_held_or_with_a_game_up_launches_nothing() {
        let target = fake_target("FakeSlot", PathBuf::from("nowhere"));
        let mut game = Fake::default();
        let not_held = || bail!("FakeSession doesn't hold FakeSlot");
        let unbooted = held(&mut game, &target, &Launch::New, not_held, true, QUICK.0);
        let Err(Unbooted::Refused(e)) = unbooted else {
            panic!("not refused: {unbooted:?}");
        };
        assert!(e.to_string().contains("doesn't hold"), "{e}");
        let mut game = Fake {
            up: Cell::new(u32::MAX),
            ..Fake::default()
        };
        let unbooted = started(&mut game, &target, None, QUICK.0);
        assert!(
            matches!(unbooted, Err(Unbooted::Refused(_))),
            "{unbooted:?}"
        );
        assert_eq!(game.launches, 0);
    }

    #[test]
    fn an_unbooted_boot_says_each_cause_on_a_line_of_its_own() {
        let error = anyhow!("FakeCause").context("FakeTop");
        let said = format!("{:?}", anyhow::Error::from(Unbooted::Refused(error)));
        assert!(
            said.starts_with("FakeTop\n\nCaused by:\n    FakeCause"),
            "{said}"
        );
        let error = anyhow!("FakeCause").context("FakeTop");
        let said = anyhow::Error::from(Unbooted::Failed {
            error,
            process: None,
        });
        assert_eq!(format!("{said:#}"), "FakeTop: FakeCause");
    }

    #[test]
    fn a_boot_that_fails_after_its_launch_says_the_process_it_read() {
        let target = fake_target("FakeSlot", PathBuf::from("nowhere"));
        let mut game = Fake {
            up: Cell::new(u32::MAX),
            pid: Some(4242),
            ..Fake::default()
        };
        let mut process = None;
        let err = into_play(&mut game, |_| Boot::Starting, QUICK, &mut process).unwrap_err();
        assert!(err.to_string().contains("never reached play"), "{err}");
        assert_eq!(process, Some(4242));
        let mut game = Fake {
            pid: Some(4242),
            ..Fake::default()
        };
        let unbooted = started(&mut game, &target, None, QUICK.0);
        let Err(Unbooted::Failed { process, .. }) = unbooted else {
            panic!("not a failure after the launch: {unbooted:?}");
        };
        assert_eq!((process, game.launches), (None, 1), "never up, never read");
    }

    #[test]
    fn a_start_presses_a_only_in_the_menus_and_stops_at_play() {
        let mut game = Fake::default();
        let looks = Cell::new(0);
        let look = |_| {
            looks.set(looks.get() + 1);
            match looks.get() {
                1 | 2 => Boot::Starting,
                3..=5 => Boot::Menus,
                _ => Boot::Play,
            }
        };
        into_play(&mut game, look, QUICK, &mut None).unwrap();
        assert_eq!(game.presses, ["A"; 3]);
        assert_eq!(looks.get(), 6);
    }

    #[test]
    fn a_start_gives_up_at_its_limit() {
        let mut game = Fake::default();
        let err = into_play(&mut game, |_| Boot::Starting, QUICK, &mut None).unwrap_err();
        assert!(err.to_string().contains("never reached play"), "{err}");
        assert!(game.presses.is_empty());
    }

    #[test]
    fn a_start_that_gives_up_says_its_last_failure() {
        let mut game = Fake {
            no_keys: true,
            ..Fake::default()
        };
        let err = into_play(&mut game, |_| Boot::Menus, QUICK, &mut None).unwrap_err();
        let err = format!("{err:#}");
        assert!(err.contains("never reached play"), "{err}");
        assert!(err.contains("pressing A: no control file"), "{err}");
        let mut game = Fake {
            no_status: u32::MAX,
            ..Fake::default()
        };
        let err = into_play(&mut game, |_| Boot::Play, QUICK, &mut None).unwrap_err();
        assert!(format!("{err:#}").contains("the bridge is down"), "{err:#}");
    }

    #[test]
    fn a_start_that_gives_up_forgets_a_failure_it_got_past() {
        let mut game = Fake {
            no_status: 1,
            ..Fake::default()
        };
        let err = into_play(&mut game, |_| Boot::Starting, QUICK, &mut None).unwrap_err();
        assert_eq!(format!("{err:#}"), "the game never reached play");
    }

    /// Boxed, as the CLI hands it over.
    #[test]
    fn a_game_that_dies_before_play_stops_the_start_with_its_crash() {
        let mut game: Box<dyn Input> = Box::new(Fake {
            up: Cell::new(2),
            ..Fake::default()
        });
        let long = (Duration::from_secs(60), Duration::ZERO);
        let err = into_play(&mut game, |_| Boot::Starting, long, &mut None).unwrap_err();
        assert_eq!(err.to_string(), "the game quit before play: CRASH sig=11");
    }

    #[test]
    fn a_run_shares_the_shader_cache_and_pruning_it_keeps_the_cache() {
        let dir = scratch::dir("zootr-cache");
        let (shared, run) = (dir.join("shared"), dir.join("boot").join("run"));
        std::fs::create_dir_all(shared.join(SHADER_CACHE[0])).unwrap();
        std::fs::write(shared.join(SHADER_CACHE[0]).join("a.keys"), "k").unwrap();
        std::fs::write(shared.join(SHADER_CACHE[1]), "t").unwrap();
        std::fs::create_dir_all(&run).unwrap();

        link_cache(&shared, &run).unwrap();
        link_cache(&shared, &run).unwrap();
        assert!(run.join(SHADER_CACHE[0]).join("a.keys").exists());
        assert_eq!(
            std::fs::read_to_string(run.join(SHADER_CACHE[1])).unwrap(),
            "t"
        );

        recorder::keep_newest([run.clone()].into_iter(), 0).unwrap();
        assert!(!run.exists());
        assert!(shared.join(SHADER_CACHE[0]).join("a.keys").exists());
        assert!(shared.join(SHADER_CACHE[1]).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_restore_into_a_profile_folder_drops_its_stale_slots() {
        // A kept save holds the slots at its top, and so does the profile
        // folder a target's save folder names: an autosave left beside
        // them was what Continue loaded (other machine, 2026-11-17).
        let root = scratch::dir("zootr-profile");
        let (kept, saves) = (root.join("kept"), root.join("profile"));
        let write = |path: PathBuf, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(kept.join("slot_00/progress.sav"), "start");
        write(kept.join("account.sav"), "account");
        write(saves.join("slot_00/progress.sav"), "played");
        write(saves.join("slot_02/progress.sav"), "autosave");
        write(saves.join("option.sav"), "stray");
        write(saves.join("cache/keep"), "the target's own");
        restore(&kept, &saves).unwrap();
        let read = |rel: &str| std::fs::read_to_string(saves.join(rel)).ok();
        assert_eq!(read("slot_00/progress.sav").as_deref(), Some("start"));
        assert_eq!(read("account.sav").as_deref(), Some("account"));
        assert!(!saves.join("slot_02").exists());
        assert_eq!(read("option.sav"), None);
        assert_eq!(read("cache/keep").as_deref(), Some("the target's own"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_restore_drops_autosaves_the_kept_save_never_had() {
        let root = scratch::dir("zootr-restore");
        let (kept, saves) = (root.join("kept"), root.join("data"));
        let write = |path: PathBuf, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(kept.join("target/save/p/slot_00/progress.sav"), "start");
        write(saves.join("target/save/p/slot_00/progress.sav"), "played");
        write(saves.join("target/save/p/slot_03/progress.sav"), "autosave");
        write(saves.join("target/save/p/stray.sav"), "stray");
        write(saves.join("containers/keep"), "the target's own");
        restore(&kept, &saves).unwrap();
        let read = |rel: &str| std::fs::read_to_string(saves.join(rel)).ok();
        assert_eq!(
            read("target/save/p/slot_00/progress.sav").as_deref(),
            Some("start")
        );
        assert!(!saves.join("target/save/p/slot_03").exists());
        assert_eq!(read("target/save/p/stray.sav"), None);
        assert_eq!(read("containers/keep").as_deref(), Some("the target's own"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
