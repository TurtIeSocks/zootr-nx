//! Dungeon Rewards' Bosses pick: the three stones and six medallions,
//! shuffled among the eight bosses and Rauru.

use crate::checks::ItemCheck;
use crate::gifts::{self, GIFTS, Gift};
use crate::settings::{NewGame, REWARDS_ANYWHERE, REWARDS_ON_BOSSES};

/// Whether `gift` is one of the nine: a boss's, or Rauru's.
fn is_one(gift: &Gift) -> bool {
    gift.setting == Some(REWARDS_ANYWHERE)
}

/// Whether `check` is a boss's or Rauru's.
pub(crate) fn gives(check: &ItemCheck) -> bool {
    gifts::of(check).is_some_and(is_one)
}

/// Whether `item` is a Spiritual Stone or a medallion.
pub(crate) fn is_reward(item: &str) -> bool {
    GIFTS.iter().any(|g| is_one(g) && *g.item == *item)
}

/// Whether `new_game` deals the nine among their own givers.
pub(crate) fn stay(new_game: &NewGame) -> bool {
    new_game.on.contains(REWARDS_ON_BOSSES)
}
