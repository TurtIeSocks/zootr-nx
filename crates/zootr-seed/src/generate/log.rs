//! A run's log: what it generates from, then each step as it ends. Kept
//! beside the live logs, with the home folder as `~`, so a player can post
//! it with a bug report.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::Extras;
use crate::progress::{End, Run, StepEvent, Stopped, line};
use crate::settings::Settings;
use crate::{game, logging, platform, share};

/// What a seed is generated from, for its log.
pub struct About<'a> {
    pub seed: u64,
    pub settings: &'a Settings,
    pub extras: &'a Extras,
    /// The game dump.
    pub game: &'a Path,
    /// Each target's name and mod folder, or the one folder written.
    pub folders: Vec<(String, PathBuf)>,
}

impl About<'_> {
    fn lines(&self) -> Vec<String> {
        let dump = match std::fs::metadata(game::nup_at(self.game)) {
            Ok(m) if m.is_dir() => "a folder".to_owned(),
            Ok(m) => format!("a file of {:.1} GB", m.len() as f64 / 1e9),
            Err(e) => format!("unreadable: {e}"),
        };
        let cache = game::cache().map_or_else(|e| format!("{e:#}"), |c| c.display().to_string());
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        let mut lines = vec![
            format!("zootr {} on {os} {arch}", env!("CARGO_PKG_VERSION")),
            format!(
                "share {}",
                share::encode(self.seed, self.settings, self.extras)
            ),
            format!("dump {}, {dump}", self.game.display()),
            format!("cache {cache}"),
        ];
        let folders = self.folders.iter();
        lines.extend(folders.map(|(name, dir)| format!("target {name}: {}", dir.display())));
        lines.push(String::new());
        lines
    }

    /// `run`, also logged to a new `generate-<time>.log` beside the live
    /// logs, or where [`Run::in_log_dir`] says. A log that can't be opened
    /// is left out, with a warning.
    pub fn log(&self, run: Run) -> Run {
        match run
            .log_dir()
            .map_or_else(logging::logs, |d| Ok(d.to_owned()))
        {
            Ok(dir) => self.log_in(run, &dir, platform::home().as_deref()),
            Err(e) => {
                log::warn!("no folder for the run's log: {e:#}");
                run
            }
        }
    }

    fn log_in(&self, run: Run, dir: &Path, home: Option<&Path>) -> Run {
        let (path, file) = match logging::open(dir, "generate") {
            Ok(opened) => opened,
            Err(e) => {
                log::warn!("the run's log can't be opened: {e:#}");
                return run;
            }
        };
        let home = home.map(|h| h.to_string_lossy().into_owned());
        let home = home.filter(|h| !h.is_empty());
        let file = Mutex::new(file);
        let write = move |text: &str| {
            let text = match &home {
                Some(h) => text.replace(h.as_str(), "~"),
                None => text.to_owned(),
            };
            let _ = writeln!(file.lock().unwrap(), "{text}");
        };
        self.lines().iter().for_each(|l| write(l));
        run.with_log_file(path).with(move |e| {
            if let Some(l) = line(e) {
                write(&l);
            }
            match e {
                StepEvent::End {
                    end: End::Failed { error },
                    ..
                } => write(error),
                StepEvent::End {
                    end: End::Stopped { took_off: true },
                    ..
                } => write(&Stopped { took_off: true }.to_string()),
                _ => {}
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Step;

    #[test]
    fn a_run_told_where_to_log_logs_there() {
        let dir = scratch::dir("zootr-genlog-told");
        let about = About {
            seed: 7,
            settings: &Settings::new(),
            extras: &Extras::default(),
            game: Path::new("fake.nup"),
            folders: vec![],
        };
        let run = about.log(Run::silent().in_log_dir(&dir));
        assert_eq!(run.log_file().and_then(Path::parent), Some(&*dir));
    }

    #[test]
    fn a_log_hides_the_home_folder_and_keeps_the_newest_of_its_kind() {
        let dir = scratch::dir("zootr-genlog");
        std::fs::create_dir_all(&dir).unwrap();
        let home = dir.join("home");
        let old = |i| dir.join(format!("generate-2000-01-01-{i:06}.log"));
        (0..20).for_each(|i| std::fs::write(old(i), "").unwrap());
        let live = dir.join("live-2000-01-01-000000.log");
        std::fs::write(&live, "").unwrap();
        let about = About {
            seed: 7,
            settings: &Settings::new(),
            extras: &Extras::default(),
            game: &home.join("oot.nup"),
            folders: vec![("t".into(), home.join("mod"))],
        };
        let run = about.log_in(Run::silent(), &dir, Some(&home));
        run.step(Step::Checks).unwrap();
        let err = anyhow::anyhow!("broke at {}", home.join("x").display());
        run.end(&Err::<(), _>(err));
        let text = std::fs::read_to_string(run.log_file().unwrap()).unwrap();
        let tilde = |rest: &str| Path::new("~").join(rest).display().to_string();
        assert!(!text.contains(&*home.to_string_lossy()), "{text}");
        assert!(
            text.contains(&format!("target t: {}", tilde("mod"))),
            "{text}"
        );
        assert!(
            text.contains(&format!("dump {}", tilde("oot.nup"))),
            "{text}"
        );
        assert!(text.contains("share ZR2-") && text.contains("reading checks"));
        assert!(text.contains(&format!("broke at {}", tilde("x"))), "{text}");
        assert!(!old(0).exists() && old(1).exists() && live.exists());
        let logs = std::fs::read_dir(&dir).unwrap().count() - 1;
        assert_eq!(logs, 20);
    }
}
