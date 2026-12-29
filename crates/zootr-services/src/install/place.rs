//! Builds one seed and puts it where it goes: nowhere, on the targets, or
//! in one folder. Then records it in the history.

use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;

use super::{folders, install_stamped, running};
use crate::config::{Config, Target};
use crate::history::{History, Label};
use ounce_romfs::Romfs;
use zootr_game::game::Release;
use zootr_game::progress::{self, Run};
use zootr_ids::settings::Settings;
use zootr_seed::generate::{self, About, Extras, Report, Written, seed_key, throwaway};

/// Where a seed's mod goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// Nowhere: built for the history alone, which can build it again.
    Nowhere,
    /// Installed on every target.
    Targets,
    /// Written into `dir`, an install when it is a target's own folder.
    /// `history` records it even when it isn't.
    Folder { dir: PathBuf, history: bool },
}

/// What a mod's write made, and where it went.
#[derive(Debug)]
pub struct Put<T> {
    pub made: T,
    /// The folder it was written into (the first target's on an install,
    /// copied from there to the rest). `None` when it went nowhere.
    pub into: Option<PathBuf>,
    /// The targets it was installed on, none when it's in no target's folder.
    pub took: Vec<Target>,
}

/// What building and placing a seed did: what the command line prints.
#[derive(Debug, Serialize)]
pub struct Placed {
    pub seed: u64,
    /// The folder the mod was written into, as [`Put::into`].
    pub wrote: Option<PathBuf>,
    pub installed: bool,
    pub written: Written,
    pub chests: usize,
    pub changed: usize,
    /// Its number in the history, when recorded there.
    pub history: Option<u32>,
    /// The open game that kept it off the targets.
    pub running: Option<String>,
    /// Why it isn't in the history it should be in: the record failed.
    #[serde(serialize_with = "error_text")]
    pub unrecorded: Option<anyhow::Error>,
    /// The targets that took it: none unless installed.
    #[serde(skip)]
    pub took: Vec<Target>,
}

fn error_text<S: serde::Serializer>(e: &Option<anyhow::Error>, s: S) -> Result<S::Ok, S::Error> {
    e.as_ref().map(|e| format!("{e:#}")).serialize(s)
}

impl Out {
    /// This, or nowhere while a target's game is open, with that game.
    pub fn or_held(self, targets: &[Target]) -> (Out, Option<String>) {
        let held = match self {
            Out::Targets => running(targets).map(|t| t.name.clone()),
            _ => None,
        };
        match held {
            Some(_) => (Out::Nowhere, held),
            None => (self, None),
        }
    }

    /// The folders written, by name, for the run's log.
    pub fn folders(&self, targets: &[Target]) -> Vec<(String, PathBuf)> {
        match self {
            Out::Nowhere => Vec::new(),
            Out::Targets => folders(targets),
            Out::Folder { dir, .. } => vec![("folder".into(), dir.clone())],
        }
    }

    /// `write` the mod where this says: into a folder gone after, into the
    /// folder, or onto every target that takes `release`, stamped with
    /// `stamp` ([`install_stamped`]). A write onto a target's folder needs
    /// this session to hold the game.
    pub fn write<T>(
        &self,
        targets: &[Target],
        release: Release,
        run: &Run,
        stamp: Option<&str>,
        mut write: impl FnMut(&Path) -> Result<T>,
    ) -> Result<Put<T>> {
        if *self == Out::Nowhere {
            return Ok(Put {
                made: throwaway(write)?,
                into: None,
                took: Vec::new(),
            });
        }
        let mut into = None;
        let mut each = |d: &Path| {
            let out = write(d)?;
            into = Some(d.to_path_buf());
            Ok(out)
        };
        let owners = self.owners(targets);
        if !owners.is_empty() {
            crate::turn::hold(&crate::turn::session())?;
        }
        let made = match self {
            Out::Folder { dir, .. } if owners.is_empty() => each(dir)?,
            _ => install_stamped(&owners, release, run, stamp, &mut each)?,
        };
        let took = (owners.into_iter())
            .filter(|t| t.skips(release).is_none())
            .collect();
        Ok(Put { made, into, took })
    }

    /// The targets a write goes onto: every one, or those whose own folder
    /// it is. That one gets a real install too, so a game that builds the
    /// patch in keeps one patch for every seed.
    fn owners(&self, targets: &[Target]) -> Vec<Target> {
        match self {
            Out::Nowhere => Vec::new(),
            Out::Targets => targets.to_vec(),
            Out::Folder { dir, .. } => (targets.iter())
                .filter(|t| is_mod_dir(dir, [t.mod_dir.as_path()]))
                .cloned()
                .collect(),
        }
    }

    /// Whether a seed put this way goes in the history.
    fn recorded(&self, installed: bool) -> bool {
        match self {
            Out::Nowhere => true,
            Out::Targets => installed,
            Out::Folder { history, .. } => installed || *history,
        }
    }
}

/// Whether `dir` is one of the targets' `mods`: writing there installs on
/// that game as surely as installing does, so it needs the turn too.
fn is_mod_dir<'a>(dir: &Path, mods: impl IntoIterator<Item = &'a Path>) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    mods.into_iter().any(|m| real(m) == real(dir))
}

/// The build `about` tells of, as `run`: `put` gets the game it's for, that
/// game's release and the seed's [`seed_key`], and writes the mod. Ends
/// `run` with what `put` gave, a panic in it as an error. A failure that
/// took the mod off leaves History with nothing installed.
pub(super) fn building<T>(
    config: &Config,
    about: &About,
    run: &Run,
    put: impl FnOnce(&Romfs, Release, &str) -> Result<T>,
) -> Result<T> {
    let built = progress::caught(|| {
        let (romfs, release) = config.seed_romfs(about.game, about.extras.release, run)?;
        let key = seed_key(about.seed, about.settings, about.extras);
        put(&romfs, release, &key)
    });
    run.end(&built);
    if let Err(e) = &built {
        let clear = |history: &mut History| {
            history.install(None);
            Ok(())
        };
        failed(e, || History::edit(clear));
    }
    built
}

/// What a build that failed with `e` leaves: History with nothing installed
/// (`clear`) when it took the mod off.
fn failed(e: &anyhow::Error, clear: impl FnOnce() -> Result<()>) {
    if progress::took_off(e)
        && let Err(e) = clear()
    {
        log::warn!("Couldn't clear the installed seed: {e:#}");
    }
}

/// A seed to build from the dump `game`, what the history calls it, and
/// where it goes.
pub struct Order<'a> {
    pub game: &'a Path,
    pub seed: u64,
    pub settings: Settings,
    pub extras: Extras,
    pub label: Label,
    pub out: Out,
}

/// Builds `order`'s seed and puts it where it says, steps going to `run`.
/// Records it in the history when it went nowhere, was installed, or the
/// order asks.
pub fn place(order: Order, run: Run) -> Result<Placed> {
    let Order {
        game,
        seed,
        settings,
        extras,
        label,
        out,
    } = order;
    let config = Config::load()?;
    let (out, held) = out.or_held(&config.targets);
    let about = About {
        seed,
        settings: &settings,
        extras: &extras,
        game,
        folders: out.folders(&config.targets),
    };
    let run = about.log(run);
    let put = building(&config, &about, &run, |romfs, release, key| {
        let write = |d: &Path| generate::generate(romfs, d, seed, &settings, &extras, &run);
        out.write(&config.targets, release, &run, Some(key), write)
    })?;
    let installed = !put.took.is_empty();
    let record = |report| History::record(settings, extras, label, report, installed);
    let record = out
        .recorded(installed)
        .then_some(|r| record(r).map(|s| s.id));
    Ok(Placed::new(seed, put, held, record))
}

/// [`place`] as the command line and the server put a seed, with a line
/// for each target that took it whose game's build is behind its hook.
pub fn place_warned(order: Order, run: Run) -> Result<(Placed, Vec<String>)> {
    let placed = place(order, run)?;
    let behind = (placed.took.iter())
        .filter_map(|t| crate::build::status(t).and_then(|s| s.text(&t.name)))
        .collect();
    Ok((placed, behind))
}

impl Placed {
    /// What putting seed `seed` did, its report handed to `record` when it
    /// goes in the history. A failed record is kept in it, not returned.
    fn new(
        seed: u64,
        put: Put<Report>,
        running: Option<String>,
        record: Option<impl FnOnce(Report) -> Result<u32>>,
    ) -> Placed {
        let report = put.made;
        let (written, chests, changed) =
            (report.written.clone(), report.spots.len(), report.changed());
        let (history, unrecorded) = match record.map(|record| record(report)) {
            Some(Ok(id)) => (Some(id), None),
            Some(Err(e)) => (None, Some(e)),
            None => (None, None),
        };
        Placed {
            seed,
            wrote: put.into,
            installed: !put.took.is_empty(),
            written,
            chests,
            changed,
            history,
            running,
            unrecorded,
            took: put.took,
        }
    }
}

impl fmt::Display for Placed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(dir) = &self.wrote {
            writeln!(f, "wrote {}", dir.display())?;
        }
        let beside = match self.wrote {
            Some(_) => ", spoiler.txt beside each mod",
            None => "",
        };
        writeln!(f, "{}", self.written)?;
        write!(
            f,
            "seed {}: {} chests, {} changed{beside}",
            self.seed, self.chests, self.changed
        )?;
        if let Some(notice) = self.written.release.notice() {
            write!(f, "\n{notice}")?;
        }
        for note in &self.written.custom_files {
            write!(f, "\nmods: {}", note.line)?;
        }
        if let Some(id) = self.history {
            let how = match self.installed {
                true => "installed, and",
                false => "not installed,",
            };
            write!(f, "\n{how} shown in the app's history as #{id}")?;
            if let Some(game) = &self.running {
                write!(
                    f,
                    "\n{game} is running: install #{id} from the app's history once it's closed"
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_dir_that_is_a_targets_own_counts_as_an_install() {
        let dir = scratch::dir("zootr-moddir");
        let (ours, scratch) = (dir.join("mods/zootr"), dir.join("scratch"));
        std::fs::create_dir_all(&ours).unwrap();
        std::fs::create_dir_all(&scratch).unwrap();
        let mods = [ours.as_path()];
        assert!(is_mod_dir(&ours, mods));
        assert!(is_mod_dir(&dir.join("mods/../mods/zootr"), mods));
        assert!(!is_mod_dir(&scratch, mods));
        assert!(!is_mod_dir(&dir.join("never-made"), mods));
    }

    /// A write that leaves a file in the folder it's given, and says which.
    fn leave(d: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(d)?;
        std::fs::write(d.join("FakeFile"), "")?;
        Ok(d.to_path_buf())
    }

    fn target(name: &str, mod_dir: &Path) -> Target {
        Target {
            name: name.into(),
            app: "/nowhere/zootr-test.app".into(),
            mod_dir: mod_dir.to_path_buf(),
            ..Default::default()
        }
    }

    #[test]
    fn a_throwaway_build_is_not_installed_and_leaves_nothing_behind() {
        let run = Run::silent();
        let put = (Out::Nowhere.write(&[], Release::V111, &run, None, leave)).unwrap();
        assert!(put.took.is_empty());
        assert_eq!(put.into, None);
        assert!(!put.made.exists(), "{} is gone", put.made.display());
        assert!(Out::Nowhere.recorded(false));
    }

    #[cfg(unix)]
    #[test]
    fn an_install_while_a_game_runs_names_it_and_writes_nothing() {
        let dir = scratch::dir("zootr-held");
        let mods = dir.join("mods/zootr");
        std::fs::create_dir_all(&mods).unwrap();
        let socket = scratch::short("zootr-held-sock");
        let open = Target {
            bridge: Some(socket.to_path_buf()),
            ..target("FakeRunning", &mods)
        };
        let _game = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let targets = [target("FakeClosed", &dir.join("other")), open];
        let (out, held) = Out::Targets.or_held(&targets);
        assert_eq!(held.as_deref(), Some("FakeRunning"));
        assert_eq!(out, Out::Nowhere);
        assert!(out.folders(&targets).is_empty());
        let run = Run::silent();
        let put = out
            .write(&targets, Release::V111, &run, None, leave)
            .unwrap();
        assert!(put.took.is_empty() && put.into.is_none());
        assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 0);
        assert!(!dir.join("other").exists());
    }

    /// Only the target whose folder it is takes the seed: no other's build
    /// is behind for it.
    #[test]
    fn a_seed_written_into_a_targets_folder_is_taken_by_that_target() {
        let targets = ["FakeOne", "FakeTwo"].map(|n| target(n, &Path::new("/fake").join(n)));
        let into = |dir: &Path| Out::Folder {
            dir: dir.to_path_buf(),
            history: false,
        };
        assert_eq!(into(&targets[0].mod_dir).owners(&targets), targets[..1]);
        assert!(into(Path::new("/fake/out")).owners(&targets).is_empty());
        assert_eq!(Out::Targets.owners(&targets), targets);
    }

    #[test]
    fn a_folder_no_target_reads_is_written_and_not_installed() {
        let dir = scratch::dir("zootr-folder");
        let out = Out::Folder {
            dir: dir.join("out"),
            history: false,
        };
        let targets = [target("FakeTarget", &dir.join("mods/zootr"))];
        assert_eq!(out.clone().or_held(&targets), (out.clone(), None));
        let run = Run::silent();
        let put = out
            .write(&targets, Release::V111, &run, None, leave)
            .unwrap();
        assert!(put.took.is_empty());
        assert_eq!(put.into, Some(dir.join("out")));
        assert!(dir.join("out/FakeFile").exists());
        assert!(!out.recorded(false));
        let asked = Out::Folder {
            dir: dir.join("out"),
            history: true,
        };
        assert!(asked.recorded(false));
    }

    /// A seed of two chests, one changed, for the 1.0.0 game with a mod's
    /// note, or for 1.1.1 with none.
    fn placed(base: bool) -> Placed {
        Placed {
            seed: 7,
            wrote: None,
            installed: false,
            written: Written {
                defaults: vec!["FakeFlag: 0 -> 1".into()],
                actors: 3,
                files: 4,
                stand_ins: vec![],
                release: match base {
                    true => Release::V100,
                    false => Release::V111,
                },
                custom_files: match base {
                    true => vec!["FakeMod lost 2 files".to_string().into()],
                    false => vec![],
                },
            },
            chests: 2,
            changed: 1,
            history: None,
            running: None,
            unrecorded: None,
            took: Vec::new(),
        }
    }

    #[test]
    fn a_failed_record_still_says_what_was_placed() {
        let report = Report {
            seed: 7,
            spots: vec![],
            written: placed(false).written,
            events: vec![],
            way: vec![],
            playthrough: vec![],
            unprovable: vec![],
            excluded: vec![],
            unknown_excluded: vec![],
            start: Default::default(),
            entrances: vec![],
            key_rings: vec![],
            silver_pouches: vec![],
            stones: vec![],
            special: vec![],
            return_to: vec![],
            spawns: Default::default(),
            warps: Default::default(),
            dogs: Default::default(),
            goals: vec![],
        };
        let put = Put {
            made: report,
            into: Some("/fake/mods/zootr".into()),
            took: vec![target("FakeTarget", Path::new("/fake/mods/zootr"))],
        };
        let record = Some(|_: Report| -> Result<u32> { anyhow::bail!("FakeDisk is full") });
        let placed = Placed::new(7, put, None, record);
        assert!(placed.installed);
        assert_eq!(placed.wrote, Some("/fake/mods/zootr".into()));
        assert_eq!(placed.history, None);
        assert_eq!(placed.unrecorded.unwrap().to_string(), "FakeDisk is full");
    }

    /// What `shuffle` prints for `placed`.
    fn printed(placed: Placed) -> String {
        format!("{placed}\n")
    }

    const BUILT: &str = "default FakeFlag: 0 -> 1\n3 placement(s), 4 file(s)\n";

    #[test]
    fn an_install_says_where_it_wrote_and_that_it_is_installed() {
        let installed = Placed {
            wrote: Some("/fake/mods/zootr".into()),
            installed: true,
            history: Some(12),
            ..placed(true)
        };
        assert_eq!(
            printed(installed),
            format!(
                "wrote /fake/mods/zootr\n{BUILT}\
                 seed 7: 2 chests, 1 changed, spoiler.txt beside each mod\n\
                 Base game (1.0.0) support is experimental and not verified in game\n\
                 mods: FakeMod lost 2 files\n\
                 installed, and shown in the app's history as #12\n"
            )
        );
    }

    #[test]
    fn a_seed_built_for_the_history_alone_says_it_is_not_installed() {
        let alone = Placed {
            history: Some(12),
            ..placed(false)
        };
        assert_eq!(
            printed(alone),
            format!(
                "{BUILT}seed 7: 2 chests, 1 changed\n\
                 not installed, shown in the app's history as #12\n"
            )
        );
    }

    #[test]
    fn a_seed_held_back_by_a_running_game_names_the_game() {
        let held = Placed {
            history: Some(12),
            running: Some("FakeTarget".into()),
            ..placed(false)
        };
        assert_eq!(
            printed(held),
            format!(
                "{BUILT}seed 7: 2 chests, 1 changed\n\
                 not installed, shown in the app's history as #12\n\
                 FakeTarget is running: install #12 from the app's history once it's closed\n"
            )
        );
    }

    #[test]
    fn a_mod_dir_says_where_it_wrote_and_joins_the_history_only_when_asked() {
        let folder = || Placed {
            wrote: Some("/fake/out".into()),
            ..placed(false)
        };
        let wrote = format!(
            "wrote /fake/out\n{BUILT}\
             seed 7: 2 chests, 1 changed, spoiler.txt beside each mod\n"
        );
        assert_eq!(printed(folder()), wrote);
        let asked = Placed {
            history: Some(12),
            ..folder()
        };
        assert_eq!(
            printed(asked),
            format!("{wrote}not installed, shown in the app's history as #12\n")
        );
    }

    #[test]
    fn a_failure_that_took_the_mod_off_leaves_nothing_installed() {
        let clears = |e: anyhow::Error| {
            let mut cleared = false;
            failed(&e, || {
                cleared = true;
                Ok(())
            });
            cleared
        };
        let torn = || anyhow::anyhow!("a FakeFile torn");
        assert!(clears(torn().context(progress::TookOff)));
        assert!(clears(progress::Stopped { took_off: true }.into()));
        assert!(!clears(progress::Stopped { took_off: false }.into()));
        assert!(!clears(torn()), "the mod there before is still on");
    }
}
