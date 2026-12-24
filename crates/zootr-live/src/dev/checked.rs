//! `zootr dev checked`: whether the running game has a placement's check
//! marked.

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::Dev;
use crate::live;
use zootr_game::gamedata::GameData;
use zootr_seed::ledger;
use zootr_seed::ledger::NoCheck;
use zootr_seed::tracker::Flag;
use zootr_services::history::History;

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
        let gd = zootr_services::config::Config::game_data(romfs)?;
        Ok(self.checks(romfs, &gd, &[hash])?.remove(0))
    }
}

impl<M: live::Memory> Dev<M> {
    /// [`Dev::checked`] for each of `hashes`, by `gd`, the installed seed's,
    /// the seed's spots read once.
    pub fn checks(&self, romfs: &Romfs, gd: &GameData, hashes: &[u64]) -> Result<Vec<Checked>> {
        self.each(romfs, gd, hashes)?.into_iter().collect()
    }

    /// [`Dev::checks`], each hash with its own answer: one that is no check
    /// fails alone.
    fn each(&self, romfs: &Romfs, gd: &GameData, hashes: &[u64]) -> Result<Vec<Result<Checked>>> {
        let history = History::load()?;
        let spots = match history.installed().id.map(|id| history.report(id)) {
            Some(report) => report?.spots,
            None => Vec::new(),
        };
        let flags: Vec<_> = (hashes.iter())
            .map(|&hash| ledger::seed_flag(romfs, gd, &spots, hash))
            .collect();
        let bools: Vec<u32> = (flags.iter())
            .filter_map(|flag| match flag {
                Ok(Some(Flag::Bool(h))) if gd.entry(*h).is_some() => Some(*h),
                _ => None,
            })
            .collect();
        let game = self.game();
        let read = live::held_bools(game, self.global(), &bools)?;
        let on: HashMap<u32, Option<bool>> = bools.into_iter().zip(read).collect();
        let keyed = (flags.iter()).any(|flag| matches!(flag, Ok(Some(Flag::Key(_)))));
        let keys = match keyed {
            true => live::keys(game, self.global())?,
            false => BTreeSet::new(),
        };
        let checked = |flag| {
            Ok(match flag {
                None => Checked::NoFlag,
                Some(Flag::Bool(h)) if gd.entry(h).is_none() => Checked::NotInSeed,
                Some(Flag::Bool(h)) => Checked::Is(on[&h].ok_or(live::Unheld(h))?),
                Some(Flag::Key(k)) => Checked::Is(keys.contains(&k)),
            })
        };
        Ok(flags
            .into_iter()
            .map(|flag| flag.and_then(checked))
            .collect())
    }

    /// Of `hashes`, those whose check is marked now. One that is no check
    /// (the plain pot a broken one comes back as) is never marked.
    pub fn taken(&self, romfs: &Romfs, gd: &GameData, hashes: &[u64]) -> Result<BTreeSet<u64>> {
        if hashes.is_empty() {
            return Ok(BTreeSet::new());
        }
        marked(hashes, self.each(romfs, gd, hashes)?)
    }
}

/// Of `hashes`, those `checked` says are marked, [`NoCheck`] left out.
fn marked(hashes: &[u64], checked: Vec<Result<Checked>>) -> Result<BTreeSet<u64>> {
    let mut marked = BTreeSet::new();
    for (&hash, checked) in hashes.iter().zip(checked) {
        match checked {
            Ok(Checked::Is(true)) => drop(marked.insert(hash)),
            Ok(_) => {}
            Err(e) if e.is::<NoCheck>() => {}
            Err(e) => return Err(e),
        }
    }
    Ok(marked)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plain pot standing in a broken one's place cost every pot in
    /// reach its mark (slot, 2026-12-21).
    #[test]
    fn one_that_is_no_check_leaves_the_rest_their_marks() {
        let no_check = || Err(NoCheck(3).into());
        let read = vec![Ok(Checked::Is(true)), Ok(Checked::Is(false)), no_check()];
        assert_eq!(marked(&[1, 2, 3], read).unwrap(), BTreeSet::from([1]));
        let failed = vec![Ok(Checked::Is(true)), Err(anyhow::anyhow!("a bad read"))];
        assert!(marked(&[1, 2], failed).is_err(), "any other failure fails");
    }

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
