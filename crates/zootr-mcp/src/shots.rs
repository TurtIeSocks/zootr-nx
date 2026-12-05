//! The run's frames and its evidence: every act's picture, numbered in
//! order (`f001`) under `<plays>/<run>/frames/`, and the ones a player
//! names or cites, as 900 px JPEGs under
//! `<plays>/<run>/evidence/<date>/<session>/`, each with a line in that
//! folder's `captions.tsv`: the time, the file and the caption.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use zootr_live::live::Deadline;

use anyhow::{Context, Result, ensure};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use serde::Serialize;

use crate::frame::Play;
use crate::said::Said;

/// The longest side of an evidence frame.
const SIDE: u32 = 900;
/// How long a shot has to land in its file.
const LANDING: Duration = Duration::from_secs(5);
/// The runs whose folders are kept, the newest.
const RUNS: usize = 10;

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
}

/// An evidence frame: its file, and its copy's once mirrored.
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
}

/// A run's frames and evidence.
pub(crate) struct Shots {
    files: Files,
    /// The day the run began, its evidence's folder.
    date: String,
    taken: Mutex<Taken>,
}

impl Shots {
    pub fn new(files: Files) -> Self {
        Self {
            files,
            date: jiff::Zoned::now().strftime("%F").to_string(),
            taken: Mutex::default(),
        }
    }

    fn taken(&self) -> MutexGuard<'_, Taken> {
        self.taken.lock().unwrap_or_else(|e| e.into_inner())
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

    /// The evidence folder, made, the oldest runs past the newest
    /// [`RUNS`] removed when it's new.
    pub fn made(&self) -> Result<PathBuf> {
        let dir = self.evidence_dir();
        if !dir.is_dir() {
            std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
            if let Err(e) = prune(&self.files.plays) {
                eprintln!("zootr-mcp: pruning old runs: {e:#}");
            }
        }
        Ok(dir)
    }

    fn png(&self, id: &str) -> PathBuf {
        self.frames().join(format!("{id}.png"))
    }

    /// Save the game's picture now as the run's next frame: its id. The
    /// id is used up whether or not the picture lands, and a file found
    /// at its path is removed first, so no frame is ever another's.
    pub fn take(&self, game: &mut dyn Play) -> Result<String> {
        self.made()?;
        let frames = self.frames();
        std::fs::create_dir_all(&frames).with_context(|| format!("making {}", frames.display()))?;
        let id = {
            let mut taken = self.taken();
            taken.count += 1;
            format!("f{:03}", taken.count)
        };
        let path = self.png(&id);
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).with_context(|| format!("removing an old {}", path.display()))?
            }
            _ => {}
        }
        game.shot(&path)?;
        self.taken().landed.insert(id.clone());
        Ok(id)
    }

    /// `said` with the frame saved as an act ended, or why there's none.
    pub fn framed(&self, game: &mut dyn Play, said: Said) -> Said {
        match self.take(game) {
            Ok(id) => Said {
                frame: Some(id),
                ..said
            },
            Err(e) => Said {
                unframed: Some(format!("{e:#}")),
                ..said
            },
        }
    }

    /// Whether `id` is a frame this run saw land.
    pub fn has(&self, id: &str) -> bool {
        self.taken().landed.contains(id)
    }

    /// The evidence frame `id` is, if it is.
    pub fn evidenced(&self, id: &str) -> Option<Evidenced> {
        self.taken().evidence.get(id).cloned()
    }

    /// Whether evidence is already called `name`.
    pub fn named(&self, name: &str) -> bool {
        let file = format!("{name}.jpg");
        let taken = self.taken();
        taken
            .evidence
            .values()
            .any(|e| e.path.file_name() == Some(file.as_ref()))
    }

    /// Frame `id` as evidence called `name`, with `caption` beside it:
    /// written once, the same after.
    pub fn evidence(&self, id: &str, name: &str, caption: &str) -> Result<Evidenced> {
        if let Some(done) = self.evidenced(id) {
            return Ok(done);
        }
        ensure!(self.has(id), "{id} isn't a frame of this run");
        let dir = self.made()?;
        let file = format!("{name}.jpg");
        let path = dir.join(&file);
        std::fs::write(&path, self.picture(id)?)
            .with_context(|| format!("writing {}", path.display()))?;
        let time = jiff::Zoned::now().strftime("%T");
        let line = format!("{time}\t{file}\t{}\n", caption.replace(['\t', '\n'], " "));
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

    /// Frame `id` as a JPEG no side of which passes [`SIDE`].
    pub fn picture(&self, id: &str) -> Result<Vec<u8>> {
        let png = std::fs::read(self.png(id)).with_context(|| format!("reading frame {id}"))?;
        jpeg(&png)
    }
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
/// each last changed.
fn prune(plays: &Path) -> Result<()> {
    let mut runs: Vec<_> = (std::fs::read_dir(plays)?.filter_map(|e| e.ok()))
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let changed = e.metadata().and_then(|m| m.modified()).ok();
            (changed, e.path())
        })
        .collect();
    runs.sort();
    for (_, old) in &runs[..runs.len().saturating_sub(RUNS)] {
        std::fs::remove_dir_all(old).with_context(|| format!("removing {}", old.display()))?;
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

    #[test]
    fn a_frame_becomes_a_jpeg_no_wider_than_900() {
        let image = image::RgbImage::from_pixel(1280, 720, image::Rgb([20, 120, 40]));
        let mut png = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png);
        image::DynamicImage::from(image)
            .write_with_encoder(encoder)
            .unwrap();
        let jpeg = image::load_from_memory(&jpeg(&png).unwrap()).unwrap();
        assert_eq!((jpeg.width(), jpeg.height()), (900, 506));
    }

    // Windows opens no folder as a file, to date it.
    #[cfg(unix)]
    #[test]
    fn only_the_newest_runs_are_kept() {
        let plays = scratch::dir("zootr-mcp-prune");
        for n in 0..12 {
            std::fs::create_dir_all(plays.join(format!("run-{n:02}"))).unwrap();
            // Each a later change than the one before, whatever the file system's grain.
            let changed = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 * n);
            let dir = std::fs::File::open(plays.join(format!("run-{n:02}"))).unwrap();
            dir.set_modified(changed).unwrap();
        }
        prune(&plays).unwrap();
        let mut kept: Vec<_> = (std::fs::read_dir(&plays).unwrap())
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        kept.sort();
        assert_eq!(kept.len(), RUNS);
        assert_eq!(kept[0], "run-02");
    }
}
