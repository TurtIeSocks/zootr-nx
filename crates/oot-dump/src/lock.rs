//! The committed lock: what our source uses of the game, for a machine with
//! no dump.

use std::fmt;

use anyhow::{Context, Result, ensure};

use crate::{Quest, Quests, Step};

pub(crate) const HEAD: &str = "# Written by `zootr api lock`. Never edit by hand.";

/// What the lock holds. As text ([`fmt::Display`]) it's a line per quest,
/// sorted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    pub quests: Quests,
}

impl Lock {
    /// The lock written as `text`.
    pub fn parse(text: &str) -> Result<Self> {
        let mut lock = Self::default();
        for (i, line) in text.lines().enumerate() {
            if !line.starts_with('#') {
                (lock.line(line))
                    .with_context(|| format!("line {} isn't a lock's: {line}", i + 1))?;
            }
        }
        Ok(lock)
    }

    fn line(&mut self, line: &str) -> Result<()> {
        let mut words = line.split(' ');
        let mut word = || words.next().context("cut short");
        ensure!(word()? == "quest", "not a quest");
        let quest = word()?.to_owned();
        let name = u64::from_str_radix(word()?, 16)?;
        let steps = words.map(step).collect::<Result<_>>()?;
        self.quests.insert(quest, Quest { name, steps });
        Ok(())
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
        writeln!(f, "{HEAD}")?;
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
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Quest, Step};

    fn sample() -> Lock {
        let step = |saved, name: Option<&str>| Step {
            saved,
            name: name.map(str::to_owned),
        };
        let fake = Quest {
            name: 0xab,
            steps: vec![step(7, None), step(5, Some("Step01")), step(9, None)],
        };
        Lock {
            quests: [("SageOfFake".to_owned(), fake)].into(),
        }
    }

    const TEXT: &str = "\
# Written by `zootr api lock`. Never edit by hand.
quest SageOfFake 00000000000000ab 7 5=Step01 9
";

    #[test]
    fn a_lock_is_a_line_per_quest() {
        assert_eq!(sample().to_string(), TEXT);
    }

    #[test]
    fn a_lock_reads_back_as_it_was() {
        assert_eq!(Lock::parse(TEXT).unwrap(), sample());
        assert_eq!(Lock::parse("").unwrap(), Lock::default());
    }

    #[test]
    fn a_line_that_is_no_quest_is_refused_by_its_number() {
        for bad in ["<<<<<<< HEAD", "quest SageOfFake", "quest SageOfFake ab x"] {
            let err = Lock::parse(&format!("{TEXT}{bad}\n")).unwrap_err();
            assert!(err.to_string().starts_with("line 3 "), "{bad}: {err:#}");
        }
    }
}
