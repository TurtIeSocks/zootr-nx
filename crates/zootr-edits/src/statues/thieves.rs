//! Without their soul no Gerudo thief comes. Talking to a jailed carpenter
//! gets the line he has while he waits, and trying his lock does nothing, so
//! the fight that shuts Link in with him never starts.

use anyhow::{Context, Result};

use super::waits;
use crate::flows::{self, Rewrites};
use crate::gamedata::got_flag;
use crate::known::ours::name;
use crate::known::{EntryName, entry, flow};
use crate::settings::NewGame;

/// Talking to each carpenter.
const TALKS: [&EntryName; 4] = [
    entry::GERUDO_FORTRESS_MIDDLE_BOSS_APPEAR_01,
    entry::GERUDO_FORTRESS_MIDDLE_BOSS_APPEAR_02,
    entry::GERUDO_FORTRESS_MIDDLE_BOSS_APPEAR_03,
    entry::GERUDO_FORTRESS_MIDDLE_BOSS_APPEAR_04,
];

/// Trying each one's lock without its key.
const LOCKS: [&EntryName; 4] = [
    entry::GERUDO_FORTRESS_DO_DOOR_ANOTHER_KEY_HYLIA013,
    entry::GERUDO_FORTRESS_DO_DOOR_ANOTHER_KEY_HYLIA014,
    entry::GERUDO_FORTRESS_DO_DOOR_ANOTHER_KEY_HYLIA015,
    entry::GERUDO_FORTRESS_DO_DOOR_ANOTHER_KEY_HYLIA016,
];

/// Have each way to call a thief ask for their soul first.
pub fn stay_away(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if !waits(new_game, name::SOUL_GERUDO_THIEF) {
        return Ok(());
    }
    rewrites.edit(flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER, |f| {
        let waiting = f.start(entry::GERUDO_FORTRESS_IMPRISONED_UNTIL_UNLOCKED_TALK)?;
        let end = flows::ending(f).context("no quiet end")?;
        let ways = TALKS.map(|e| (e, waiting)).into_iter();
        for (way, without) in ways.chain(LOCKS.map(|e| (e, end))) {
            let fight = f.start(way)?;
            let ask = flows::ask_bool(f, &got_flag(name::SOUL_GERUDO_THIEF), fight, without)?;
            f.set_start(way, Some(ask))?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use ounce_formats::EventKind;

    use super::*;
    use crate::flows::{GAME_DATA, IS_BOOL};
    use crate::game::dev_dump;
    use crate::settings::Words;

    #[test]
    fn a_thief_comes_only_with_their_soul() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of(zootr_ids::foes::SETTINGS),
            ..Default::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        stay_away(&mut rewrites, &new_game).unwrap();
        let rescue = flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER;
        let was = flows::load(&romfs, rescue).unwrap().unwrap();
        let now = rewrites.flow(rescue.get()).unwrap();
        let asks = flows::running_on(&now, IS_BOOL, GAME_DATA, &got_flag(name::SOUL_GERUDO_THIEF));
        assert_eq!(asks.len(), TALKS.len() + LOCKS.len());
        for way in TALKS.into_iter().chain(LOCKS) {
            let ask = now.start(way).unwrap();
            assert!(asks.contains(&ask), "{way}");
            let fight = was.start(way).unwrap();
            assert_eq!(now.case(ask, EventKind::YES).unwrap(), fight, "{way}");
        }
    }
}
