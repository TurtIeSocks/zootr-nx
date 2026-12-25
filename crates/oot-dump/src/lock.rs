//! The locks: what source uses of the game, for a build with no dump. The
//! workspace commits two, and a project of its own can have one more.

use std::fmt;
use std::path::Path;

use anyhow::{Context, Error, Result, bail, ensure};

use crate::known::Names;
use crate::{Quest, Quests, Step};

/// How every lock starts.
pub(crate) const WRITTEN: &str = "# Written by `zootr api lock`. Never edit by hand.";

/// Gives each line of the lock `text` to `line`, and to `wrong` the error of
/// one it can't read.
pub(crate) fn lines(
    text: &str,
    mut line: impl FnMut(&str) -> Result<()>,
    mut wrong: impl FnMut(Error) -> Result<()>,
) -> Result<()> {
    for (i, text) in text.lines().enumerate() {
        if text.starts_with('#') {
            continue;
        }
        if let Err(e) = line(text) {
            wrong(e.context(format!("line {} isn't a lock's: {text}", i + 1)))?;
        }
    }
    Ok(())
}

/// What a build makes of a line it can't read: nothing when it's `dumped`, with
/// a dump to stand in for the lock. `zootr api lock` has to build to write it
/// again after a merge.
pub(crate) fn wrong(dumped: bool) -> impl FnMut(Error) -> Result<()> {
    move |wrong| match dumped {
        true => Ok(()),
        false => Err(wrong),
    }
}

/// What a lock holds. As text ([`fmt::Display`]) it's a line per quest, then a
/// line per name, each sorted. The workspace keeps the two apart, in
/// [`LOCK`](crate::LOCK) and [`NAMES_LOCK`](crate::known::NAMES_LOCK), so each
/// crate's build script runs again for its own. A project's has both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    pub quests: Quests,
    pub names: Names,
}

impl Lock {
    /// The lock written as `text`.
    pub fn parse(text: &str) -> Result<Self> {
        Self::read(text, Err)
    }

    /// The lock written as `text`. `wrong` gets each line that isn't one's.
    pub(crate) fn read(text: &str, wrong: impl FnMut(Error) -> Result<()>) -> Result<Self> {
        let mut lock = Self::default();
        lines(text, |line| lock.line(line), wrong)?;
        Ok(lock)
    }

    /// A project's own lock, at `path`. It holds nothing without one.
    pub(crate) fn theirs(path: Option<&Path>) -> Result<Self> {
        let Some(path) = path else {
            return Ok(Self::default());
        };
        let read = || Self::parse(&std::fs::read_to_string(path)?);
        let again = "write it again with `zootr api lock --project`";
        read().with_context(|| format!("{}: {again}", path.display()))
    }

    fn line(&mut self, line: &str) -> Result<()> {
        match line.split(' ').collect::<Vec<_>>()[..] {
            ["quest", quest, name, ref steps @ ..] => {
                let name = u64::from_str_radix(name, 16)?;
                let steps = steps.iter().map(|s| step(s)).collect::<Result<_>>()?;
                self.quests.insert(quest.to_owned(), Quest { name, steps });
                Ok(())
            }
            [list, name, hash] => self.names.written(list, name, hash),
            _ => bail!("neither a quest with its steps nor a name with its hash"),
        }
    }

    /// Adds the quests of `other`. A step named in either is named.
    pub(crate) fn add_quests(&mut self, other: Self) -> Result<()> {
        for (quest, theirs) in other.quests {
            let ours = (self.quests.entry(quest.clone())).or_insert_with(|| theirs.clone());
            let saved = |quest: &Quest| quest.steps.iter().map(|s| s.saved).collect::<Vec<_>>();
            ensure!(
                saved(ours) == saved(&theirs),
                "{quest} has other steps in our lock: write yours again from the same dump"
            );
            for (ours, theirs) in ours.steps.iter_mut().zip(theirs.steps) {
                ours.name = ours.name.take().or(theirs.name);
            }
        }
        Ok(())
    }
}

impl From<Quests> for Lock {
    fn from(quests: Quests) -> Self {
        let names = Names::default();
        Self { quests, names }
    }
}

impl From<Names> for Lock {
    fn from(names: Names) -> Self {
        let quests = Quests::new();
        Self { quests, names }
    }
}

/// A step as the lock has it: `SAVED`, or `SAVED=NAME` for one we use.
fn step(word: &str) -> Result<Step> {
    let (saved, name) = match word.split_once('=') {
        Some((saved, name)) => (saved, Some(name.to_owned())),
        None => (word, None),
    };
    let saved = saved.parse()?;
    Ok(Step { saved, name })
}

impl fmt::Display for Lock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{WRITTEN}")?;
        for (quest, Quest { name, steps }) in &self.quests {
            write!(f, "quest {quest} {name:016x}")?;
            for Step { saved, name } in steps {
                write!(f, " {saved}")?;
                if let Some(name) = name {
                    write!(f, "={name}")?;
                }
            }
            writeln!(f)?;
        }
        for (list, name, known) in self.names.iter() {
            writeln!(f, "{list} {name} {:016x}", known.hash)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Lock {
        let step = |saved, name: Option<&str>| Step {
            saved,
            name: name.map(str::to_owned),
        };
        let fake = Quest {
            name: 0xab,
            steps: vec![step(7, None), step(5, Some("Step01")), step(9, None)],
        };
        let mut lock = Lock::from(Quests::from([("SageOfFake".to_owned(), fake)]));
        lock.names.written("item", "FAKE_BOMB", "cd").unwrap();
        lock
    }

    const TEXT: &str = "\
# Written by `zootr api lock`. Never edit by hand.
quest SageOfFake 00000000000000ab 7 5=Step01 9
item FAKE_BOMB 00000000000000cd
";

    #[test]
    fn a_lock_is_a_line_per_quest_and_per_name() {
        assert_eq!(sample().to_string(), TEXT);
    }

    #[test]
    fn a_lock_reads_back_as_it_was() {
        assert_eq!(Lock::parse(TEXT).unwrap(), sample());
        assert_eq!(Lock::parse("").unwrap(), Lock::default());
    }

    #[test]
    fn a_line_that_is_neither_is_refused_by_its_number() {
        for bad in [
            "<<<<<<< HEAD",
            "quest SageOfFake",
            "quest SageOfFake ab x",
            "item FAKE_BOMB",
            "item FAKE_BOMB xy",
            "item fake_bomb cd",
            "fakes FAKE_BOMB cd",
        ] {
            let err = Lock::parse(&format!("{TEXT}{bad}\n")).unwrap_err();
            assert!(err.to_string().starts_with("line 4 "), "{bad}: {err:#}");
        }
    }

    #[test]
    fn a_quest_in_two_locks_has_the_steps_each_names() {
        let theirs = |steps: &str| Lock::parse(&format!("quest SageOfFake ab {steps}")).unwrap();
        let mut lock = sample();
        lock.add_quests(theirs("7=Ready 5 9")).unwrap();
        let steps = lock.quests["SageOfFake"].steps.iter();
        let named: Vec<_> = steps.map(|s| s.name.as_deref()).collect();
        assert_eq!(named, [Some("Ready"), Some("Step01"), None]);
        let err = lock.add_quests(theirs("7 5")).unwrap_err();
        assert!(err.to_string().starts_with("SageOfFake has other steps"));
    }
}
