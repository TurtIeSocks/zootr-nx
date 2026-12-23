//! `loans.json`: which run's save each swap target's own folder holds,
//! and when it was last copied back. A loan this build can't read is
//! saved back untouched, and its target isn't swapped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The loans' file, in the runs' folder.
pub(super) const FILE: &str = "loans.json";

/// What a swap target's folder holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Loan {
    /// The run whose save it is.
    pub run: String,
    /// The folder lent, as its target named it then. None in a loan an
    /// older build wrote, until its target is next read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    /// When the folder was last copied back to the run or filled from
    /// it, in Unix seconds.
    pub copied: u64,
    /// False while the run's save is going in: the folder may hold only
    /// part of it, so it's filled again, never copied back.
    pub filled: bool,
    /// Fields a newer build wrote, kept for it.
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl Loan {
    pub fn new(run: &str, folder: &Path, copied: u64, filled: bool) -> Self {
        Self {
            run: run.to_owned(),
            folder: Some(folder.to_owned()),
            copied,
            filled,
            other: BTreeMap::new(),
        }
    }

    /// Whether this loan has a run's save in `folder`, its target's now. A
    /// target whose folder changed since holds that save in the old one.
    pub fn holds(&self, folder: &Path) -> bool {
        self.filled && self.folder.as_deref().is_none_or(|f| f == folder)
    }
}

/// Every loan by its target's name.
#[derive(Debug)]
pub(super) struct Loans {
    path: PathBuf,
    loans: BTreeMap<String, Loan>,
    /// Loans this build can't read.
    foreign: BTreeMap<String, Value>,
}

impl Loans {
    /// The loans saved in the runs' folder `dir`, none when there's no file.
    pub fn read(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE);
        let mut loans = Self {
            path,
            loans: BTreeMap::new(),
            foreign: BTreeMap::new(),
        };
        let bytes = match std::fs::read(&loans.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(loans),
            Err(e) => return Err(e).with_context(|| format!("reading {}", loans.path.display())),
        };
        let all: BTreeMap<String, Value> = serde_json::from_slice(&bytes)
            .with_context(|| format!("reading {}", loans.path.display()))?;
        for (target, raw) in all {
            match Loan::deserialize(&raw) {
                Ok(loan) => drop(loans.loans.insert(target, loan)),
                Err(e) => {
                    log::warn!("keeping {target}'s loan, which this build can't read: {e}");
                    loans.foreign.insert(target, raw);
                }
            }
        }
        Ok(loans)
    }

    /// Writes the file whole, through a temporary.
    pub fn save(&self) -> Result<()> {
        let mut all = self.foreign.clone();
        for (target, loan) in &self.loans {
            all.insert(target.clone(), serde_json::to_value(loan)?);
        }
        zootr_game::durable::replace(&self.path, serde_json::to_vec_pretty(&all)?)
            .with_context(|| format!("writing {}", self.path.display()))
    }

    pub fn get(&self, target: &str) -> Option<&Loan> {
        self.loans.get(target)
    }

    pub fn set(&mut self, target: &str, loan: Loan) {
        self.loans.insert(target.to_owned(), loan);
    }

    pub fn remove(&mut self, target: &str) {
        self.loans.remove(target);
    }

    /// Whether a newer build wrote `target`'s loan.
    pub fn foreign(&self, target: &str) -> bool {
        self.foreign.contains_key(target)
    }

    /// Every loan, by its target's name.
    pub fn all(&self) -> impl Iterator<Item = (&str, &Loan)> {
        self.loans.iter().map(|(t, l)| (t.as_str(), l))
    }

    /// The targets whose loan names run `run`.
    pub fn naming<'a>(&'a self, run: &'a str) -> impl Iterator<Item = &'a str> {
        (self.loans.iter())
            .filter(move |(_, l)| l.run == run)
            .map(|(t, _)| t.as_str())
    }

    /// Marks every loan of run `run` copied at `at`.
    pub fn copied(&mut self, run: &str, at: u64) {
        for loan in self.loans.values_mut().filter(|l| l.run == run) {
            loan.copied = at;
        }
    }

    /// Makes `target`'s the one loan of `folder`, its own and those of
    /// `sharing` (the targets whose folder is its own) naming that folder,
    /// or no folder as an older build wrote them. One cut off part-way
    /// wins, so the folder is set aside and filled again; else the one
    /// copied last, which knew the folder last; else `target`'s own. The
    /// others end with no copy back. Whether any changed.
    pub fn take_over<'a>(
        &mut self,
        target: &'a str,
        folder: &Path,
        sharing: impl Iterator<Item = &'a str>,
    ) -> bool {
        let names: Vec<&str> = (std::iter::once(target).chain(sharing))
            .filter(|t| {
                (self.loans.get(*t))
                    .is_some_and(|l| l.folder.as_deref().is_none_or(|f| f == folder))
            })
            .collect();
        let keep = (names.iter().enumerate())
            .max_by_key(|(n, t)| {
                let loan = &self.loans[**t];
                (!loan.filled, loan.copied, std::cmp::Reverse(*n))
            })
            .map(|(_, t)| *t);
        let Some(mut loan) = keep.and_then(|t| self.loans.remove(t)) else {
            return false;
        };
        let changed = names.len() > 1 || keep != Some(target) || loan.folder.is_none();
        for other in names.iter().filter(|t| Some(**t) != keep) {
            if let Some(ended) = self.loans.remove(*other) {
                log::info!(
                    "{other}'s loan of {} to {:?} ended: {target} holds its loan",
                    folder.display(),
                    ended.run
                );
            }
        }
        loan.folder = Some(folder.to_owned());
        self.loans.insert(target.to_owned(), loan);
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loans_round_trip_and_keep_one_this_build_cant_read() {
        let dir = scratch::dir("zootr-loans");
        std::fs::create_dir_all(&dir).unwrap();
        let raw = r#"{"FakeOld":{"run":"aaaa","copied":3,"filled":true,"fake_field":1},
            "FakeNew":{"run":7}}"#;
        std::fs::write(dir.join(FILE), raw).unwrap();
        let mut loans = Loans::read(&dir).unwrap();
        assert_eq!(loans.get("FakeOld").unwrap().copied, 3);
        assert!(loans.foreign("FakeNew") && loans.get("FakeNew").is_none());
        loans.set("FakeOther", Loan::new("bbbb", Path::new("/fake"), 4, false));
        loans.save().unwrap();
        let back: Value = serde_json::from_slice(&std::fs::read(dir.join(FILE)).unwrap()).unwrap();
        assert_eq!(back["FakeOld"]["fake_field"], 1);
        assert_eq!(back["FakeNew"]["run"], 7);
        assert_eq!(back["FakeOther"]["filled"], false);
        let none = Loans::read(&dir.join("nowhere")).unwrap();
        assert!(none.get("FakeOld").is_none());
    }

    #[test]
    fn a_target_takes_over_the_loan_of_one_sharing_its_folder() {
        let dir = scratch::dir("zootr-loans-share");
        let mut loans = Loans::read(&dir).unwrap();
        loans.set("FakeA", Loan::new("aaaa", Path::new("/fake"), 1, true));
        let fake = Path::new("/fake");
        assert!(!loans.take_over("FakeA", fake, ["FakeB"].into_iter()));
        assert!(loans.take_over("FakeB", fake, ["FakeA"].into_iter()));
        assert!(loans.get("FakeA").is_none());
        assert_eq!(loans.get("FakeB").unwrap().run, "aaaa");
        assert_eq!(loans.naming("aaaa").collect::<Vec<_>>(), ["FakeB"]);
    }

    #[test]
    fn a_folder_two_loans_name_keeps_one() {
        let dir = scratch::dir("zootr-loans-merge");
        let (fake, other) = (Path::new("/fake"), Path::new("/fake-other"));
        let mut loans = Loans::read(&dir).unwrap();
        loans.set("FakeA", Loan::new("aaaa", fake, 5, true));
        loans.set("FakeB", Loan::new("bbbb", fake, 9, true));
        loans.set("FakeC", Loan::new("cccc", other, 20, true));
        let sharing = ["FakeB", "FakeC"];
        assert!(loans.take_over("FakeA", fake, sharing.into_iter()));
        assert_eq!(loans.get("FakeA").unwrap().run, "bbbb", "the newest");
        assert!(loans.get("FakeB").is_none());
        assert_eq!(loans.get("FakeC").unwrap().run, "cccc", "another folder's");
        assert!(!loans.take_over("FakeA", fake, sharing.into_iter()));
        loans.set("FakeB", Loan::new("dddd", fake, 0, false));
        assert!(loans.take_over("FakeA", fake, sharing.into_iter()));
        let kept = loans.get("FakeA").unwrap();
        assert!(kept.run == "dddd" && !kept.filled, "cut off part-way");
    }
}
