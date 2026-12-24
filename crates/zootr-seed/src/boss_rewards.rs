//! The checks that take a dungeon reward ahead of anything else: Dungeon
//! Rewards' Bosses pick shuffles the three stones and six medallions among
//! the eight bosses and Rauru, and Link's Pocket can hold one of them.

use oot_api::Check;

use crate::checks::ItemCheck;
use crate::gifts::{self, GIFTS, Gift};
use crate::known::{ItemName, item};
use crate::rng::Rng;
use crate::settings::{DungeonRewards, LinksPocket, NewGame};
use crate::shuffle::Placement;

/// The one of the nine checks that takes any item once Link's Pocket holds a
/// reward.
pub const NINTH: Check = Check::MarketGiftFromRauru;

/// Whether a pick takes an item.
type Takes = fn(&ItemName) -> bool;

/// Link's Pocket's picks of a reward, each with the items it takes.
pub const POCKET_PICKS: [(LinksPocket, Takes); 3] = [
    (LinksPocket::StoneOrMedallion, is_reward),
    (LinksPocket::Stone, is_stone),
    (LinksPocket::Medallion, |item| {
        is_reward(item) && !is_stone(item)
    }),
];

/// The gifts of the nine: the eight bosses' and Rauru's.
pub fn givers() -> impl Iterator<Item = &'static Gift> {
    GIFTS.iter().filter(|g| is_one(g))
}

/// The nine rewards.
pub fn items() -> impl Iterator<Item = &'static ItemName> {
    givers().map(|g| g.item)
}

/// Whether `gift` is one of the nine: a boss's, or Rauru's.
fn is_one(gift: &Gift) -> bool {
    gift.setting == Some(DungeonRewards::Anywhere.at())
}

/// Whether `check` is a boss's or Rauru's.
fn gives(check: &ItemCheck) -> bool {
    gifts::of(check).is_some_and(is_one)
}

/// Whether `item` is a Spiritual Stone or a medallion.
pub(crate) fn is_reward(item: &ItemName) -> bool {
    items().any(|i| i == item)
}

fn is_stone(item: &ItemName) -> bool {
    [item::STONE_FOREST, item::STONE_FIRE, item::STONE_WATER].contains(&item)
}

/// Whether `check` takes one of the nine first: a boss's or Rauru's, while
/// `new_game` deals them among their own givers. Rauru's is the ninth, so it
/// takes any item once one is `pocketed`.
pub(crate) fn seats(check: &ItemCheck, new_game: &NewGame, pocketed: bool) -> bool {
    new_game.on.has(DungeonRewards::Bosses) && gives(check) && !(pocketed && NINTH == check.hash)
}

/// Link's Pocket out of `free`, with a reward out of `items` of the kind
/// `new_game` picks for it. None where it picks none, the pocket is placed
/// or excluded, or no such reward is left to deal.
pub(crate) fn pocket<'a>(
    free: &mut Vec<&'a ItemCheck>,
    items: &mut Vec<ItemName>,
    new_game: &NewGame,
    rng: &mut Rng,
) -> Option<Placement<'a>> {
    let picks = || (POCKET_PICKS.iter()).filter(|(pick, _)| new_game.on.has(*pick));
    let picked = |item: &ItemName| picks().any(|(_, takes)| takes(item));
    let at = (free.iter())
        .position(|c| Check::LinksPocket == c.hash && !new_game.excluded.contains(&c.hash))?;
    let fits: Vec<usize> = (0..items.len()).filter(|&i| picked(&items[i])).collect();
    if fits.is_empty() {
        return None;
    }
    let item = items.remove(*rng.pick(&fits));
    let check = free.remove(at);
    Some(Placement { check, item })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::checks::chest;
    use crate::settings::{At, Words};
    use zootr_game::needs_names;

    /// The hash of a chest that is nobody's gift.
    const CHEST: u64 = 1;

    /// Link's Pocket, a plain chest, then the nine givers' checks.
    fn checks() -> Vec<ItemCheck> {
        let hashes = [Check::LinksPocket.hash(), CHEST].into_iter();
        let hashes = hashes.chain(givers().map(Gift::hash));
        hashes.map(|h| chest(h, item::HOOKSHOT)).collect()
    }

    fn picking(picks: impl IntoIterator<Item = At>) -> NewGame {
        NewGame {
            on: Words::of(picks),
            ..NewGame::default()
        }
    }

    /// The nine rewards and a Hookshot.
    fn pool() -> Vec<ItemName> {
        items().chain([item::HOOKSHOT]).copied().collect()
    }

    #[test]
    fn the_pocket_takes_any_reward_of_its_pick_and_no_other() {
        needs_names!();
        let all: HashSet<ItemName> = items().copied().collect();
        let stones = HashSet::from([*item::STONE_FOREST, *item::STONE_FIRE, *item::STONE_WATER]);
        let medallions = all.difference(&stones).copied().collect();
        let checks = checks();
        for (pick, want) in [
            (LinksPocket::StoneOrMedallion, &all),
            (LinksPocket::Stone, &stones),
            (LinksPocket::Medallion, &medallions),
        ] {
            let new_game = picking([pick.at()]);
            let mut held = HashSet::new();
            for seed in 0..100 {
                let (mut free, mut items) = (checks.iter().collect(), pool());
                let got = pocket(&mut free, &mut items, &new_game, &mut Rng::new(seed)).unwrap();
                assert_eq!(Check::LinksPocket, got.check.hash);
                assert!(free.iter().all(|c| Check::LinksPocket != c.hash));
                assert_eq!((free.len(), items.len()), (10, 9));
                assert!(!items.contains(&got.item));
                held.insert(got.item);
            }
            assert_eq!(held, *want, "{pick:?}");
        }
    }

    #[test]
    fn the_pocket_takes_nothing_without_a_pick_a_check_or_a_reward() {
        needs_names!();
        let checks = checks();
        let stone = picking([LinksPocket::Stone.at()]);
        let mut excluded = stone.clone();
        excluded.excluded.insert(Check::LinksPocket.hash());
        let medallion = vec![*item::MEDAL_FOREST];
        for (why, new_game, from, items) in [
            ("off", &NewGame::default(), 0, pool()),
            (
                "anything",
                &picking([LinksPocket::Anything.at()]),
                0,
                pool(),
            ),
            ("excluded", &excluded, 0, pool()),
            ("placed by the player", &stone, 1, pool()),
            ("no stone left", &stone, 0, medallion),
        ] {
            let (mut free, mut left) = (checks[from..].iter().collect::<Vec<_>>(), items.clone());
            let got = pocket(&mut free, &mut left, new_game, &mut Rng::new(7));
            assert!(got.is_none(), "{why}");
            assert_eq!((free.len(), left), (checks.len() - from, items), "{why}");
        }
    }

    #[test]
    fn the_nine_givers_seat_the_rewards_and_rauru_not_past_a_pocketed_one() {
        needs_names!();
        let checks = checks();
        let seated = |pick: DungeonRewards, pocketed| -> HashSet<u64> {
            let new_game = picking([pick.at()]);
            let taken = checks.iter().filter(|c| seats(c, &new_game, pocketed));
            taken.map(|c| c.hash).collect()
        };
        let mut nine: HashSet<u64> = givers().map(Gift::hash).collect();
        assert_eq!(nine.len(), 9);
        assert_eq!(seated(DungeonRewards::Bosses, false), nine);
        assert!(nine.remove(&NINTH.hash()));
        assert_eq!(seated(DungeonRewards::Bosses, true), nine);
        for pick in [DungeonRewards::Vanilla, DungeonRewards::Anywhere] {
            assert!(seated(pick, false).is_empty(), "{pick:?}");
        }
    }
}
