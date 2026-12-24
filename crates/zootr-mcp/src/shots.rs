//! The run's frames and its evidence: every act's picture, numbered in
//! order (`f001`) under `<plays>/<run>/frames/`, and the ones a player
//! names or cites, as 900 px JPEGs under
//! `<plays>/<run>/evidence/<date>/<session>/`, each with a line in that
//! folder's `captions.tsv`: the time, the file and the caption.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use zootr_live::live::Deadline;

use anyhow::{Context, Result, bail, ensure};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use serde::Serialize;

use crate::build::Build;
use crate::frame::{Play, best};
use crate::lock;
use crate::said::Said;

/// The longest side of an evidence frame.
const SIDE: u32 = 900;
/// How long a shot has to land in its file.
const LANDING: Duration = Duration::from_secs(5);
/// The runs whose folders are kept, the newest.
const RUNS: usize = 10;
/// The file in a run's folder its server holds locked while it lives:
/// what marks the folder a run's, and a live one.
const LOCK: &str = "run.lock";

/// Where a run's files go.
#[derive(Clone, Debug)]
pub struct Files {
    /// The folder every run's own folder is in.
    pub plays: PathBuf,
    /// This run's folder's name.
    pub run: String,
    /// The session the run plays as: its evidence's folder.
    pub session: String,
    /// Where the evidence folder is copied to, as it grows.
    pub mirror: Option<PathBuf>,
    /// The build this server is.
    pub build: Build,
}

/// An evidence frame: its file, and where its copy goes when the run has a
/// mirror.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Evidenced {
    pub frame: String,
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirror: Option<PathBuf>,
}

/// The frames taken, and which are evidence.
#[derive(Default)]
struct Taken {
    /// The ids used so far, landed or not: none is used twice.
    count: u32,
    /// The frames this run saw land: the only frames it has.
    landed: BTreeSet<String>,
    /// Evidence by frame id.
    evidence: BTreeMap<String, Evidenced>,
    /// The report's file, once it's written.
    report: Option<String>,
}

impl Taken {
    /// The evidence called `name`.
    fn named(&self, name: &str) -> Option<&Evidenced> {
        let file = format!("{name}.jpg");
        (self.evidence.values()).find(|e| e.path.file_name() == Some(file.as_ref()))
    }
}

/// A run's frames and evidence.
pub(crate) struct Shots {
    files: Files,
    /// The day the run began, its evidence's folder.
    date: String,
    taken: Mutex<Taken>,
    /// The run folder's lock, held from the claim for the process's life.
    claimed: Mutex<Option<File>>,
}

impl Shots {
    pub fn new(files: Files) -> Self {
        Self {
            files,
            date: jiff::ZonedDateTime::now().strftime("%F").to_string(),
            taken: Mutex::default(),
            claimed: Mutex::default(),
        }
    }

    fn taken(&self) -> MutexGuard<'_, Taken> {
        lock(&self.taken)
    }

    pub fn files(&self) -> &Files {
        &self.files
    }

    fn frames(&self) -> PathBuf {
        self.files.plays.join(&self.files.run).join("frames")
    }

    /// The folder evidence, the log and the report go in.
    pub fn evidence_dir(&self) -> PathBuf {
        let evidence = self.files.plays.join(&self.files.run).join("evidence");
        evidence.join(&self.date).join(&self.files.session)
    }

    /// Where the file `name` in the evidence folder is mirrored to.
    pub fn mirrored(&self, name: &str) -> Option<PathBuf> {
        let mirror = self.files.mirror.as_ref()?;
        Some(mirror.join(&self.date).join(&self.files.session).join(name))
    }

    /// Make the run's folder this server's, its lock held for the
    /// process's life, then remove the oldest runs past the newest
    /// [`RUNS`]. Once; slow when there's much to remove, so never on the
    /// thread that reads the input.
    pub fn claim(&self) -> Result<()> {
        let mut claimed = lock(&self.claimed);
        if claimed.is_some() {
            return Ok(());
        }
        let dir = self.files.plays.join(&self.files.run);
        std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
        let lock = (File::options().create(true).truncate(false).write(true))
            .open(dir.join(LOCK))
            .with_context(|| format!("opening {}", dir.join(LOCK).display()))?;
        match lock.try_lock() {
            // A folder an earlier run left is the newest again.
            Ok(()) => {
                lock.set_modified(std::time::SystemTime::now())
                    .with_context(|| format!("dating {}", dir.join(LOCK).display()))?;
                *claimed = Some(lock);
            }
            Err(TryLockError::WouldBlock) => {
                bail!("{} is another server's run folder", dir.display())
            }
            Err(TryLockError::Error(e)) => return Err(e.into()),
        }
        drop(claimed);
        if let Err(e) = prune(&self.files.plays) {
            eprintln!("zootr-mcp: pruning old runs: {e:#}");
        }
        Ok(())
    }

    /// The evidence folder, made, once the run's folder is claimed.
    pub fn made(&self) -> Result<PathBuf> {
        ensure!(self.claimed(), "the run has no folder until it has a slot");
        let dir = self.evidence_dir();
        std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
        Ok(dir)
    }

    fn png(&self, id: &str) -> PathBuf {
        self.frames().join(format!("{id}.png"))
    }

    /// Save the game's picture now as the run's next frame: its id. The
    /// id is used up whether or not the picture lands, and a file found
    /// at its path is removed first, so no frame is ever another's.
    pub fn take(&self, game: &mut dyn Play) -> Result<String> {
        self.taken_by(|to| game.shot(to))
    }

    /// [`Shots::take`], the picture saved by `shoot`.
    pub fn taken_by(&self, shoot: impl FnOnce(&Path) -> Result<()>) -> Result<String> {
        self.made()?;
        let frames = self.frames();
        std::fs::create_dir_all(&frames).with_context(|| format!("making {}", frames.display()))?;
        let id = {
            let mut taken = self.taken();
            taken.count += 1;
            id(taken.count)
        };
        let path = self.png(&id);
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).with_context(|| format!("removing an old {}", path.display()))?
            }
            _ => {}
        }
        shoot(&path)?;
        self.taken().landed.insert(id.clone());
        Ok(id)
    }

    /// `said` with the frame saved as an act ended, or why there's none:
    /// none once a read was `spent`, failed for good. A frame the act saved
    /// itself is kept, and one it lost is said beside this one.
    pub fn framed(&self, game: &mut dyn Play, said: Said, spent: &mut bool) -> Said {
        if said.frame.is_some() {
            return said;
        }
        let mut why = None;
        let taken = best(spent, || {
            self.take(game)
                .inspect_err(|e| why = Some(format!("{e:#}")))
        });
        let none = why.or_else(|| spent.then(|| "the game stopped answering".into()));
        let unframed = match (said.unframed.as_ref(), &taken) {
            (Some(lost), Some(_)) => Some(format!("{lost}; this frame was taken after")),
            (Some(lost), None) => Some(
                [Some(lost.clone()), none]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
            (None, _) => none,
        };
        Said {
            frame: taken,
            unframed,
            ..said
        }
    }

    /// Whether `id` is a frame this run saw land.
    pub fn has(&self, id: &str) -> bool {
        self.taken().landed.contains(id)
    }

    /// The frame `cited` is, by its id or the name `frame` gave it, or
    /// the refusal that it's no frame of this run.
    pub fn cited(&self, cited: &str) -> Result<String, Box<Said>> {
        if self.has(cited) {
            return Ok(cited.into());
        }
        match self.taken().named(cited) {
            Some(evidenced) => Ok(evidenced.frame.clone()),
            None => {
                let why = format!("{cited} is no frame of this run, by id or by name");
                Err(Said::refused("unknown frame", why).into())
            }
        }
    }

    /// Whether the run has its folder: a slot was granted.
    pub fn claimed(&self) -> bool {
        lock(&self.claimed).is_some()
    }

    /// The evidence frame `id` is, if it is.
    pub fn evidenced(&self, id: &str) -> Option<Evidenced> {
        self.taken().evidence.get(id).cloned()
    }

    /// Whether evidence is already called `name`, by this server or an
    /// earlier one with the same run and session today.
    pub fn named(&self, name: &str) -> bool {
        self.evidence_dir().join(format!("{name}.jpg")).exists()
    }

    /// Frame `id` as evidence called `name`, with `caption` beside it:
    /// written once, the same after. Numbered (`f001-2`) past a file an
    /// earlier server left, which that one's report cites.
    pub fn evidence(&self, id: &str, name: &str, caption: &str) -> Result<Evidenced> {
        if let Some(done) = self.evidenced(id) {
            return Ok(done);
        }
        let dir = self.made()?;
        let picture = self.picture(id)?;
        let (file, mut out) = fresh(&dir, name, "jpg")?;
        let path = dir.join(&file);
        out.write_all(&picture)
            .with_context(|| format!("writing {}", path.display()))?;
        let time = jiff::ZonedDateTime::now().strftime("%T");
        let line = format!(
            "{time}\t{file}\t{}\n",
            caption.replace(['\t', '\n', '\r'], " ")
        );
        let captions = dir.join("captions.tsv");
        let mut tsv = std::fs::File::options()
            .create(true)
            .append(true)
            .open(&captions)?;
        tsv.write_all(line.as_bytes())?;
        let evidenced = Evidenced {
            frame: id.into(),
            mirror: self.mirrored(&file),
            path,
        };
        self.taken().evidence.insert(id.into(), evidenced.clone());
        Ok(evidenced)
    }

    /// Write the run's report as `text`: its file's name, `report.md`,
    /// numbered past an earlier server's as its evidence is.
    pub fn write_report(&self, text: &str) -> Result<String> {
        let dir = self.made()?;
        let (file, mut out) = fresh(&dir, "report", "md")?;
        out.write_all(text.as_bytes())
            .with_context(|| format!("writing {file}"))?;
        self.taken().report = Some(file.clone());
        Ok(file)
    }

    /// The report's file in the evidence folder, once it's written.
    pub fn report(&self) -> Option<String> {
        self.taken().report.clone()
    }

    /// Frame `id` as a JPEG no side of which passes [`SIDE`].
    pub fn picture(&self, id: &str) -> Result<Vec<u8>> {
        let png = std::fs::read(self.png(id)).with_context(|| format!("reading frame {id}"))?;
        jpeg(&png)
    }
}

/// `said` with the frame its act saved on the way, or why that failed: the
/// frame [`Shots::framed`] takes then is of what came after.
pub(crate) fn kept(turn: Option<Result<String>>, said: Said) -> Said {
    let lost = |e| format!("the picture of the moment itself failed: {e:#}");
    match turn {
        None => said,
        Some(Ok(frame)) => Said {
            frame: Some(frame),
            ..said
        },
        Some(Err(e)) => Said {
            unframed: Some(lost(e)),
            ..said
        },
    }
}

/// A new `NAME.KIND` in `dir`, numbered past those there: its name, and the
/// file open to write.
fn fresh(dir: &Path, name: &str, kind: &str) -> Result<(String, File)> {
    let mut file = format!("{name}.{kind}");
    let mut n = 1;
    loop {
        let path = dir.join(&file);
        match File::create_new(&path) {
            Ok(out) => return Ok((file, out)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                n += 1;
                file = format!("{name}-{n}.{kind}");
            }
            Err(e) => return Err(e).with_context(|| format!("making {}", path.display())),
        }
    }
}

/// The id of a run's `n`th frame.
fn id(n: u32) -> String {
    format!("f{n:03}")
}

/// Whether `name` reads as a frame's id.
pub(crate) fn is_id(name: &str) -> bool {
    (name.strip_prefix('f')).is_some_and(|n| n.parse::<u32>().is_ok())
}

/// `png` as a JPEG no side of which passes [`SIDE`].
fn jpeg(png: &[u8]) -> Result<Vec<u8>> {
    let image = image::load_from_memory(png)?;
    let image = match image.width().max(image.height()) > SIDE {
        true => image.resize(SIDE, SIDE, FilterType::Triangle),
        false => image,
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 85).encode_image(&image.to_rgb8())?;
    Ok(out)
}

/// Wait until the shot at `path` is written: there, and no longer
/// growing. Out of time at `deadline`, and given up after [`LANDING`].
pub(crate) fn landed(path: &Path, deadline: &Deadline) -> Result<()> {
    let start = Instant::now();
    let mut last = None;
    loop {
        let size = std::fs::metadata(path)
            .map(|m| m.len())
            .ok()
            .filter(|&n| n > 0);
        if size.is_some() && size == last {
            return Ok(());
        }
        deadline.left()?;
        ensure!(
            start.elapsed() < LANDING,
            "the game's picture never landed in {}",
            path.display()
        );
        last = size;
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Remove all but the newest [`RUNS`] run folders in `plays`, by when
/// each was last claimed. Only a run's folder (one with a [`LOCK`]) is ever
/// removed, never one whose lock is held, nor one whose time can't be
/// read.
fn prune(plays: &Path) -> Result<()> {
    let mut runs: Vec<_> = (std::fs::read_dir(plays)?.filter_map(|e| e.ok()))
        .map(|e| e.path())
        .filter(|path| path.join(LOCK).is_file())
        .filter_map(|path| {
            let lock = path.join(LOCK).metadata();
            let claimed = lock.and_then(|m| m.modified()).ok()?;
            Some((claimed, path))
        })
        .collect();
    runs.sort();
    for (_, old) in &runs[..runs.len().saturating_sub(RUNS)] {
        let free = File::open(old.join(LOCK)).is_ok_and(|lock| lock.try_lock().is_ok());
        // The lock is let go before the removal: a held file can't be
        // removed everywhere.
        if !free {
            continue;
        }
        if let Err(e) = std::fs::remove_dir_all(old) {
            eprintln!("zootr-mcp: removing {}: {e}", old.display());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_landing_wait_ends_with_the_calls_deadline() {
        let path = scratch::dir("zootr-mcp-landing").join("f001.png");
        let deadline = Deadline::default();
        deadline.now();
        let start = Instant::now();
        let err = landed(&path, &deadline).unwrap_err();
        assert!(zootr_live::live::is_final(&err), "{err:#}");
        assert!(start.elapsed() < LANDING, "it waited past the deadline");
    }

    /// A run's shots under scratch folder `name`, claimed, and the folder.
    fn claimed(name: &str) -> (scratch::Scratch, Shots) {
        let dir = scratch::dir(name);
        let shots = shots(&dir);
        shots.claim().unwrap();
        (dir, shots)
    }

    /// `FakeRun`'s shots in `plays`, not yet claimed.
    fn shots(plays: &Path) -> Shots {
        Shots::new(Files {
            plays: plays.to_path_buf(),
            run: "FakeRun".into(),
            session: "FakeSession".into(),
            mirror: None,
            build: Build::default(),
        })
    }

    #[test]
    fn a_frame_the_act_lost_is_said_beside_the_one_taken_after() {
        let (_dir, shots) = claimed("zootr-mcp-lost");
        let (_, fakes) = crate::fake::Fakes::run([]);
        let mut game = fakes.reach()(&Deadline::default()).unwrap();
        let lost = kept(
            Some(Err(anyhow::anyhow!("FakeShot shows nothing"))),
            Said::done("opened", "FakeChest opened"),
        );
        let said = shots.framed(&mut *game, lost, &mut false);
        assert_eq!(said.frame.as_deref(), Some("f001"));
        let unframed = said.unframed.unwrap();
        assert!(unframed.contains("FakeShot shows nothing"), "{unframed}");
        assert!(unframed.contains("after"), "{unframed}");
    }

    #[test]
    fn a_frame_taken_by_its_act_uses_an_id_whether_or_not_it_lands() {
        let (_dir, shots) = claimed("zootr-mcp-taken-by");
        let failed = shots.taken_by(|_| bail!("FakeShot shows nothing"));
        assert!(failed.is_err());
        assert!(!shots.has("f001"), "a frame that never landed isn't one");
        std::fs::write(shots.png("f002"), b"an older run's").unwrap();
        let taken = shots.taken_by(|to| {
            ensure!(!to.exists(), "the old file is gone before the shot");
            std::fs::write(to, b"FakePicture")?;
            Ok(())
        });
        assert_eq!(taken.unwrap(), "f002", "f001 stays used up");
        assert!(shots.has("f002"));
        assert_eq!(std::fs::read(shots.png("f002")).unwrap(), b"FakePicture");
    }

    #[test]
    fn a_frame_the_act_saved_is_kept_and_no_second_is_taken() {
        let (_dir, shots) = claimed("zootr-mcp-framed");
        let (_, fakes) = crate::fake::Fakes::run([]);
        let mut game = fakes.reach()(&Deadline::default()).unwrap();
        let mut spent = false;
        let saved = Said {
            frame: Some("f007".into()),
            ..Said::done("opened", "FakeChest opened")
        };
        let said = shots.framed(&mut *game, saved, &mut spent);
        assert_eq!(said.frame.as_deref(), Some("f007"));
        assert_eq!(said.unframed, None);
        let said = shots.framed(&mut *game, Said::done("opened", "again"), &mut spent);
        assert_eq!(
            said.frame.as_deref(),
            Some("f001"),
            "the kept frame took no id"
        );
    }

    /// A 1280x720 PNG, all of it `color`.
    fn picture(color: [u8; 3]) -> Vec<u8> {
        let image = image::RgbImage::from_pixel(1280, 720, image::Rgb(color));
        let mut png = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png);
        image::DynamicImage::from(image)
            .write_with_encoder(encoder)
            .unwrap();
        png
    }

    /// The report of the server before cites its own pictures.
    #[test]
    fn evidence_never_goes_over_an_earlier_servers() {
        let (dir, first) = claimed("zootr-mcp-evidence-again");
        let shoot = |shots: &Shots, color, name: &str| {
            let id = shots.taken_by(|to| Ok(std::fs::write(to, picture(color))?));
            shots.evidence(&id.unwrap(), name, "fake").unwrap().path
        };
        let old = shoot(&first, [200, 0, 0], "f001");
        shoot(&first, [200, 0, 0], "FakeDoor");
        let red = std::fs::read(&old).unwrap();
        assert_eq!(first.write_report("the first").unwrap(), "report.md");
        drop(first);
        let second = shots(&dir);
        second.claim().unwrap();
        let new = shoot(&second, [0, 0, 200], "f001");
        assert_eq!(std::fs::read(&old).unwrap(), red, "written over");
        assert_eq!(new.file_name().unwrap(), "f001-2.jpg");
        assert!(second.named("FakeDoor"), "a name taken by the one before");
        assert_eq!(second.report(), None, "the one before's");
        assert_eq!(second.write_report("the second").unwrap(), "report-2.md");
        let report = second.evidence_dir().join("report.md");
        assert_eq!(std::fs::read_to_string(report).unwrap(), "the first");
    }

    #[test]
    fn a_frame_becomes_a_jpeg_no_wider_than_900() {
        let png = picture([20, 120, 40]);
        let jpeg = image::load_from_memory(&jpeg(&png).unwrap()).unwrap();
        assert_eq!((jpeg.width(), jpeg.height()), (900, 506));
    }

    /// A run's folder `name` in `plays`, last claimed `n` thousand
    /// seconds after the epoch.
    fn run(plays: &Path, name: &str, n: u64, lock: bool) -> PathBuf {
        let dir = plays.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        if lock {
            File::create(dir.join(LOCK)).unwrap();
        }
        let changed = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 * n);
        if let Ok(lock) = File::options().write(true).open(dir.join(LOCK)) {
            lock.set_modified(changed).unwrap();
        }
        dir
    }

    fn left(plays: &Path) -> Vec<String> {
        let mut kept: Vec<_> = (std::fs::read_dir(plays).unwrap())
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        kept.sort();
        kept
    }

    #[test]
    fn only_the_newest_runs_are_kept() {
        let plays = scratch::dir("zootr-mcp-prune");
        for n in 0..12 {
            run(&plays, &format!("run-{n:02}"), n + 1, true);
        }
        prune(&plays).unwrap();
        let kept = left(&plays);
        assert_eq!(kept.len(), RUNS);
        assert_eq!(kept[0], "run-02");
    }

    #[test]
    fn a_run_whose_folder_is_claimed_again_is_the_newest() {
        let plays = scratch::dir("zootr-mcp-prune-again");
        run(&plays, "FakeRun", 1, true);
        for n in 0..RUNS as u64 {
            run(&plays, &format!("run-{n:02}"), n + 2, true);
        }
        let shots = shots(&plays);
        shots.claim().unwrap();
        drop(shots);
        prune(&plays).unwrap();
        let kept = left(&plays);
        assert!(kept.contains(&"FakeRun".to_owned()), "{kept:?}");
        assert!(!kept.contains(&"run-00".to_owned()), "{kept:?}");
    }

    #[test]
    fn a_live_run_and_a_strangers_folder_outlive_newer_runs() {
        let plays = scratch::dir("zootr-mcp-prune-live");
        let live = run(&plays, "live", 1, true);
        let held = File::open(live.join(LOCK)).unwrap();
        held.try_lock().unwrap();
        run(&plays, "stranger", 0, false);
        for n in 0..11 {
            run(&plays, &format!("run-{n:02}"), n + 2, true);
        }
        prune(&plays).unwrap();
        let kept = left(&plays);
        assert!(kept.contains(&"live".to_owned()), "{kept:?}");
        assert!(kept.contains(&"stranger".to_owned()), "{kept:?}");
        assert!(!kept.contains(&"run-00".to_owned()), "{kept:?}");
        assert_eq!(kept.len(), RUNS + 2, "{kept:?}");
        drop(held);
    }
}
