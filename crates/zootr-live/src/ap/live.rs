//! [`Live`], the client's real game: the target's game, read directly or
//! through its bridge.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use super::client::{Book, Game};
use super::death::Count;
use super::{DEATHS, GOAL_DONE, RECEIVED, goal};
use crate::dev::Dev;
use crate::gamedata::GameData;
use crate::generate::Spot;
use crate::live::{self, Game as Target};
use crate::notice::Shown;
use crate::tracker::{Flag, Tracker};

/// A seed's client parts, on the game `target` runs.
pub struct Installed {
    pub book: Book,
    pub game: Live,
    /// The seed's own slot.
    pub slot: String,
}

/// What the client needs of the installed seed. `gd` is the installed
/// seed's, which names the Int it adds.
pub fn installed(romfs: &Romfs, gd: Arc<GameData>, target: Target) -> Result<Installed> {
    let history = crate::history::History::load()?;
    let id = history.installed().id.context("No seed is installed")?;
    of_seed(romfs, gd, target, id)
}

/// What the client needs of History seed `id`, the one `target` runs.
/// `gd` is that seed's, which names the Int it adds.
pub fn of_seed(romfs: &Romfs, gd: Arc<GameData>, target: Target, id: u32) -> Result<Installed> {
    let history = crate::history::History::load()?;
    let entry = history.get(id)?;
    let seed = (entry.extras.ap.as_ref()).context("the seed isn't one from Archipelago")?;
    seed.check_compat()?;
    Ok(Installed {
        book: Book::new(romfs, seed)?,
        game: Live::new(target, gd, &history.report(id)?.spots)?,
        slot: seed.slot.clone(),
    })
}

/// The running game, through the mailbox.
pub struct Live {
    dev: Dev<Target>,
    gd: Arc<GameData>,
    tracker: Tracker,
    /// Checks the seed hands over at the start, as Met Zelda's: their
    /// scenes never play, so no flag says so.
    given: BTreeSet<u64>,
    goal: u32,
    received: u32,
    /// [`DEATHS`] at the last look.
    deaths: Count,
}

impl Live {
    pub fn new(game: Target, gd: Arc<GameData>, spots: &[Spot]) -> Result<Self> {
        let tracker = Tracker::new(&gd, spots)?;
        Ok(Self {
            dev: Dev::new(game)?,
            gd,
            tracker,
            given: spots.iter().filter(|s| s.given).map(|s| s.hash).collect(),
            goal: live::hash(&goal())?,
            received: live::hash(RECEIVED)?,
            deaths: Count::default(),
        })
    }

    fn get(&self, hash: u32) -> Result<String> {
        self.dev.game().get(&self.gd, hash)
    }

    /// [`SCREEN`] reads `name`.
    fn screen_is(&self, name: &str) -> Result<bool> {
        Ok(self.get(SCREEN)? == self.gd.name(live::hash(name)?))
    }
}

/// The screen the game shows (GameData, an unnamed Enum): play, a menu,
/// the title, Game Over, or [`SCREEN_LOADING`].
const SCREEN: u32 = 0x578d_41e1;
/// [`SCREEN`] while a save loads, and on a reload after Game Over.
const SCREEN_LOADING: &str = "Loading";
/// [`SCREEN`] while Link is in play: no menu, title or load.
const SCREEN_PLAY: &str = "None";

impl Game for Live {
    /// In play and nothing playing. Try Again's reload wipes the save and
    /// loads it back before the map load starts, so `busy` misses it: a
    /// give there lands in the wiped save and is lost. The screen reads
    /// play before the title too, with no file loaded yet: no map then
    /// (#1090).
    fn ready(&mut self) -> Result<bool> {
        Ok(self.screen_is(SCREEN_PLAY)? && !self.dev.map()?.is_empty() && !self.dev.busy()?)
    }

    /// One read for every Bool, and the per-placement flags only when a
    /// spot goes by one.
    fn checked(&mut self) -> Result<BTreeSet<u64>> {
        let game = self.dev.game();
        let (mut bools, mut keyed) = (Vec::new(), false);
        for flag in self.tracker.flags() {
            match flag {
                Flag::Bool(h) => bools.push(h),
                Flag::Key(_) => keyed = true,
            }
        }
        let read = live::bools(game, game.global(), &bools)?;
        let on: HashSet<u32> = (bools.iter().zip(read))
            .filter_map(|(&h, on)| on.then_some(h))
            .collect();
        let keys = match keyed {
            true => live::keys(game, game.global())?,
            false => BTreeSet::new(),
        };
        self.tracker.load(|f| match f {
            Flag::Bool(h) => on.contains(&h),
            Flag::Key(k) => keys.contains(&k),
        });
        Ok(self.tracker.checked().union(&self.given).copied().collect())
    }

    fn goal(&mut self) -> Result<bool> {
        Ok(self.get(self.goal)? == GOAL_DONE)
    }

    fn given(&mut self) -> Result<usize> {
        let n: i64 = self.get(self.received)?.parse()?;
        Ok(usize::try_from(n)?)
    }

    fn died(&mut self) -> Result<bool> {
        let loading = self.screen_is(SCREEN_LOADING)?;
        Ok(self.deaths.died(self.get(DEATHS)?.parse()?, loading))
    }

    fn kill(&mut self) -> Result<()> {
        self.dev.kill()
    }

    fn give(&mut self, actor: &str) -> Result<String> {
        // A bean comes only with Beans shuffled, as the pack of ten.
        self.dev.give_level(crate::beans::given(actor))
    }

    fn count(&mut self, given: usize) -> Result<()> {
        let game = self.dev.game();
        live::set(game, game.global(), self.received, &given.to_string())
    }

    fn notice(&mut self, shown: &Shown) -> Result<()> {
        self.dev.notice(shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives wait for [`SCREEN_PLAY`]: a name the game doesn't have would
    /// hold every give forever.
    #[test]
    fn the_screen_names_are_the_games() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let choices = gd.info(&format!("#{SCREEN:08x}")).unwrap().choices;
        for name in [SCREEN_PLAY, SCREEN_LOADING] {
            assert!(choices.iter().any(|c| c == name), "{name} in {choices:?}");
        }
    }
}
