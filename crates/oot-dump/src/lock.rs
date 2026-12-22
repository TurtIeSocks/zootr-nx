//! The committed lock: what our source uses of the game, for a machine with
//! no dump.

use std::fmt;

use anyhow::{Context, Result, ensure};

use crate::{Placements, Quest, Quests, Step};

const HEAD: &str = "# Written by `zootr api lock`. Never edit by hand.";

/// What the lock holds. As text ([`fmt::Display`]) it's a line per quest and
/// per placement, sorted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    pub quests: Quests,
    pub placements: Placements,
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
        match word()? {
            "quest" => {
                let quest = word()?.to_owned();
                let name = u64::from_str_radix(word()?, 16)?;
                let steps = words.map(step).collect::<Result<_>>()?;
                self.quests.insert(quest, Quest { name, steps });
            }
            "placement" => {
                let at = word()?.parse()?;
                let actor = u64::from_str_radix(word()?, 16)?;
                ensure!(words.next().is_none(), "too long");
                self.placements.insert(at, actor);
            }
            _ => anyhow::bail!("neither a quest nor a placement"),
        }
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
        for (at, actor) in &self.placements {
            writeln!(f, "placement {at} {actor:016x}")?;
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
            placements: [(336, 0x2), (335, 0x59bb50ac7cbe341d)].into(),
        }
    }

    const TEXT: &str = "\
# Written by `zootr api lock`. Never edit by hand.
quest SageOfFake 00000000000000ab 7 5=Step01 9
placement 335 59bb50ac7cbe341d
placement 336 0000000000000002
";

    #[test]
    fn a_lock_is_a_line_per_quest_and_placement() {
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
            "placement x 1",
            "placement 335 1 2",
        ] {
            let err = Lock::parse(&format!("{TEXT}{bad}\n")).unwrap_err();
            assert!(err.to_string().starts_with("line 5 "), "{bad}: {err:#}");
        }
    }
}
