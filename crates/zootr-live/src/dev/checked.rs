//! `zootr dev checked`: whether the running game has a placement's check
//! marked.

use std::collections::BTreeSet;
use std::fmt;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::Dev;
use crate::gamedata::GameData;
use crate::history::History;
use crate::tracker::Flag;
use crate::{ledger, live};

/// What the game says of a placement's check.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Checked {
    /// The placement has no flag.
    NoFlag,
    /// A pickup's Bool, which exists only in a seed that shuffles it.
    NotInSeed,
    /// Whether its flag is set.
    Is(bool),
}

impl fmt::Display for Checked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Checked::NoFlag => write!(f, "no flag"),
            Checked::NotInSeed => write!(f, "no flag in this seed"),
            Checked::Is(set) => write!(f, "{set}"),
        }
    }
}

impl Dev {
    /// Whether the check of placement `hash` is marked in the running
    /// game, by the installed seed's GameData and its own spots.
    pub fn checked(&self, romfs: &Romfs, hash: u64) -> Result<Checked> {
        let gd = GameData::installed(romfs)?;
        Ok(self.checks(romfs, &gd, &[hash])?.remove(0))
    }
}

impl<M: live::Memory> Dev<M> {
    /// [`Dev::checked`] for each of `hashes`, by `gd`, the installed seed's,
    /// the seed's spots read once.
    pub fn checks(&self, romfs: &Romfs, gd: &GameData, hashes: &[u64]) -> Result<Vec<Checked>> {
        let history = History::load()?;
        let spots = match history.installed().id.map(|id| history.report(id)) {
            Some(report) => report?.spots,
            None => Vec::new(),
        };
        let game = self.game();
        let checked = |hash| {
            Ok(match ledger::seed_flag(romfs, gd, &spots, hash)? {
                None => Checked::NoFlag,
                Some(Flag::Bool(h)) if gd.entry(h).is_none() => Checked::NotInSeed,
                Some(Flag::Bool(h)) => {
                    Checked::Is(live::read(game, gd, self.global(), h)? == "true")
                }
                Some(Flag::Key(k)) => Checked::Is(live::keys(game, self.global())?.contains(&k)),
            })
        };
        hashes.iter().copied().map(checked).collect()
    }

    /// Of `hashes`, those whose check is marked now, by [`Dev::checks`].
    pub fn taken(&self, romfs: &Romfs, gd: &GameData, hashes: &[u64]) -> Result<BTreeSet<u64>> {
        let checked = self.checks(romfs, gd, hashes)?;
        Ok((hashes.iter().zip(checked))
            .filter(|(_, c)| *c == Checked::Is(true))
            .map(|(&h, _)| h)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_says_one_of_four_things() {
        let said: Vec<_> = [
            Checked::NoFlag,
            Checked::NotInSeed,
            Checked::Is(true),
            Checked::Is(false),
        ]
        .iter()
        .map(Checked::to_string)
        .collect();
        assert_eq!(said, ["no flag", "no flag in this seed", "true", "false"]);
    }
}
