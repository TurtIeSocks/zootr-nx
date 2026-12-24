//! A sweep that steps aside: between spots it asks the turn queue whether
//! someone waits for its game, and if so it stops. Its place is kept in
//! `resume.json` after each spot, so one that stepped aside or was killed
//! finishes that round on the same seed, skipping the spots already done.

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use zootr_game::durable;
use zootr_services::turn::{Ask, TurnConfig};

/// How long a sweep keeps asking a queue that doesn't answer before it
/// sweeps anyway: past a restart of the service, which cuts the wait
/// short. A wait that ended that way doesn't mean the game is free.
const PATIENCE: Duration = Duration::from_secs(10 * 60);
/// Between those asks.
const RETRY: Duration = Duration::from_secs(10);

/// Where a round stopped.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Resume {
    pub round: usize,
    pub seed: u64,
    /// The settings mix it sweeps, by name.
    pub mix: String,
    /// Its `--only`.
    pub only: Option<String>,
    /// The spots swept before it stopped, by their placement's hash: two
    /// spots can share a name.
    pub done: Vec<u64>,
    /// The round the run began at, and how many it was asked for.
    #[serde(default)]
    pub began: usize,
    #[serde(default)]
    pub rounds: usize,
}

impl Resume {
    fn path(dir: &Path) -> PathBuf {
        dir.join("resume.json")
    }

    /// The round a sweep in `dir` stopped in, if one did.
    pub fn load(dir: &Path) -> Result<Option<Self>> {
        let path = Self::path(dir);
        let text = match std::fs::read_to_string(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            text => text.with_context(|| format!("reading {}", path.display()))?,
        };
        (serde_json::from_str(&text).map(Some))
            .with_context(|| format!("{} isn't a round's place", path.display()))
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        Ok(durable::replace(
            &Self::path(dir),
            &serde_json::to_vec_pretty(self)?,
        )?)
    }

    /// Whether a sweep of `mix`, `only` and `seed` (any with `None`) is
    /// the one that stopped here. Another's spots aren't these.
    pub fn fits(&self, mix: &str, only: Option<&str>, seed: Option<u64>) -> bool {
        self.mix == mix && self.only.as_deref() == only && seed.is_none_or(|s| s == self.seed)
    }

    /// The round finished: nothing to resume.
    pub fn clear(dir: &Path) {
        let _ = std::fs::remove_file(Self::path(dir));
    }

    /// Drop each of `planned` whose `hash` is `done`.
    pub fn skip<T>(&self, planned: &mut Vec<T>, hash: impl Fn(&T) -> u64) {
        planned.retain(|p| !self.done.contains(&hash(p)));
    }
}

/// The sweep's place in the turn queue: sweep `name` on game `game`.
pub struct Yielding {
    pub turn: TurnConfig,
    pub game: String,
    pub name: String,
}

impl Yielding {
    /// Wait until no one holds or waits for the game, then sweep on it.
    /// A queue that stops answering is asked again for [`PATIENCE`], and
    /// only then doesn't stop the sweep.
    pub fn start(&self) {
        eprintln!("waiting for {} to be free", self.game);
        let ask = || {
            let game = self.game.clone();
            self.turn.ask(Ask::SweepStart {
                game,
                name: self.name.clone(),
            })
        };
        if let Err(e) = patiently(ask, PATIENCE, RETRY) {
            eprintln!("sweeping anyway: {e:#}");
        }
    }

    /// Whether someone wants the game: step aside now.
    pub fn asked(&self) -> bool {
        let ask = Ask::SweepYields {
            game: self.game.clone(),
            name: self.name.clone(),
        };
        match self.turn.ask(ask) {
            Ok(answer) => answer.yes == Some(true),
            Err(e) => {
                eprintln!("sweeping on: {e:#}");
                false
            }
        }
    }

    /// The sweep stopped: the game is free for whoever waits.
    pub fn done(&self) {
        let ask = Ask::SweepDone {
            game: self.game.clone(),
            name: self.name.clone(),
        };
        if let Err(e) = self.turn.ask(ask) {
            eprintln!("telling the queue the sweep stopped: {e:#}");
        }
    }
}

/// `ask` until it answers, every `retry`, for at most `patience`: its
/// answer, or its last error.
fn patiently<T>(
    mut ask: impl FnMut() -> Result<T>,
    patience: Duration,
    retry: Duration,
) -> Result<T> {
    let until = Instant::now() + patience;
    loop {
        match ask() {
            Err(e) if Instant::now() < until => {
                eprintln!("the turn queue didn't answer, asking again: {e:#}");
                sleep(retry);
            }
            answer => return answer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_cut_short_is_asked_again_and_a_queue_down_for_good_gives_up() {
        let ms = Duration::from_millis;
        let mut asks = 0;
        let answer = patiently(
            || {
                asks += 1;
                anyhow::ensure!(asks > 2, "restarting");
                Ok(asks)
            },
            ms(500),
            ms(1),
        );
        assert_eq!(answer.unwrap(), 3);
        let down = patiently(|| -> Result<()> { anyhow::bail!("down") }, ms(20), ms(5));
        assert_eq!(down.unwrap_err().to_string(), "down");
    }

    #[test]
    fn of_two_spots_with_one_name_only_the_done_one_is_skipped() {
        let resume = Resume {
            done: vec![7],
            ..Resume::default()
        };
        // What was swept sorts last in the next start's order.
        let mut planned = vec![(8, "Blue Rupee"), (9, "Cow"), (7, "Blue Rupee")];
        resume.skip(&mut planned, |p| p.0);
        assert_eq!(planned, [(8, "Blue Rupee"), (9, "Cow")]);
    }

    #[test]
    fn a_place_fits_only_the_sweep_that_left_it() {
        let place = Resume {
            seed: 5,
            mix: "chests".into(),
            only: Some("Cow".into()),
            ..Resume::default()
        };
        assert!(place.fits("chests", Some("Cow"), None));
        assert!(place.fits("chests", Some("Cow"), Some(5)));
        assert!(!place.fits("chests", Some("Cow"), Some(6)), "another seed");
        assert!(!place.fits("chests", None, None), "every spot");
        assert!(!place.fits("everything", Some("Cow"), None), "another mix");
    }

    #[test]
    fn a_saved_round_loads_back_and_clears() {
        let dir = scratch::dir("zootr-test-resume");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Resume::load(&dir).unwrap(), None);
        let resume = Resume {
            round: 7,
            seed: 412851,
            mix: "chests".into(),
            only: None,
            done: vec![u64::MAX],
            ..Resume::default()
        };
        resume.save(&dir).unwrap();
        assert_eq!(Resume::load(&dir).unwrap(), Some(resume));
        Resume::clear(&dir);
        assert_eq!(Resume::load(&dir).unwrap(), None);
        std::fs::write(Resume::path(&dir), r#"{"round": 7, "done": ["a"]}"#).unwrap();
        let old = Resume::load(&dir).unwrap_err();
        assert!(old.to_string().contains("isn't a round's place"), "{old}");
    }
}
