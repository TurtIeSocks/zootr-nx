//! The checks that take a dungeon reward ahead of anything else: Dungeon
//! Rewards' Bosses pick shuffles the three stones and six medallions among
//! the eight bosses and Rauru, and Link's Pocket can hold one of them.

use oot_api::Check;

use crate::checks::ItemCheck;
use crate::gifts::{self, GIFTS, Gift};
use crate::known::item;
use crate::rng::Rng;
use crate::settings::{DungeonRewards, LinksPocket, NewGame};
use crate::shuffle::Placement;

/// The one of the nine checks that takes any item once Link's Pocket holds a
/// reward.
pub(crate) const NINTH: Check = Check::MarketGiftFromRauru;

/// Whether a pick takes an item.
type Takes = fn(&str) -> bool;

/// Link's Pocket's picks of a reward, each with the items it takes.
pub(crate) const POCKET_PICKS: [(LinksPocket, Takes); 3] = [
    (LinksPocket::StoneOrMedallion, is_reward),
    (LinksPocket::Stone, is_stone),
    (LinksPocket::Medallion, |item| {
        is_reward(item) && !is_stone(item)
    }),
];

/// The gifts of the nine: the eight bosses' and Rauru's.
pub(crate) fn givers() -> impl Iterator<Item = &'static Gift> {
    GIFTS.iter().filter(|g| is_one(g))
}

/// The nine rewards.
pub(crate) fn items() -> impl Iterator<Item = &'static str> {
    givers().map(|g| g.item.get())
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
pub(crate) fn is_reward(item: &str) -> bool {
    items().any(|i| i == item)
}

fn is_stone(item: &str) -> bool {
    [item::STONE_FOREST, item::STONE_FIRE, item::STONE_WATER]
        .iter()
        .any(|s| ***s == *item)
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
    items: &mut Vec<&'a str>,
    new_game: &NewGame,
    rng: &mut Rng,
) -> Option<Placement<'a>> {
    let picks = || (POCKET_PICKS.iter()).filter(|(pick, _)| new_game.on.has(*pick));
    let picked = |item: &str| picks().any(|(_, takes)| takes(item));
    let at = (free.iter())
        .position(|c| Check::LinksPocket == c.hash && !new_game.excluded.contains(&c.hash))?;
    let fits: Vec<usize> = (0..items.len()).filter(|&i| picked(items[i])).collect();
    if fits.is_empty() {
        return None;
    }
    let item = items.remove(fits[rng.below(fits.len() as u64) as usize]);
    let check = free.remove(at);
    Some(Placement { check, item })
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fill::tests::{SEEDS, seeds_fill_and};
    use crate::fill::{Filled, TRIES, fill};
    use crate::game::dev_dump;
    use crate::logic::World;
    use crate::progress::Run;
    use crate::rules::{Book, Ctx};
    use crate::settings::{self, DoorOfTime, MapsCompasses, Setting, Settings};
    use crate::shuffle::{Fixed, deal, scatter};

    /// Each check of `placements` that holds a stone or medallion, or is a
    /// boss's or Rauru's, as (is one of theirs, holds a reward).
    fn rewards_at<'a>(placements: impl Iterator<Item = &'a Placement<'a>>) -> Vec<(bool, bool)> {
        placements
            .map(|p| (gives(p.check), is_reward(p.item)))
            .filter(|(gives, reward)| *gives || *reward)
            .collect()
    }

    fn bosses() -> (Setting, serde_json::Value) {
        (Setting::DungeonRewards, DungeonRewards::Bosses.into())
    }

    #[test]
    fn bosses_seeds_keep_the_nine_rewards_on_the_bosses_and_rauru() {
        let nine = |filled: &Filled| {
            assert_eq!(rewards_at(filled.placements.iter()), [(true, true); 9]);
        };
        seeds_fill_and(&Settings::from([bosses()]), nine);
        seeds_fill_and(
            &Settings::from([
                bosses(),
                (Setting::DoorOfTime, DoorOfTime::Closed.into()),
                (Setting::NpcGifts, true.into()),
                (Setting::Songs, true.into()),
                (Setting::MapsCompasses, MapsCompasses::OwnDungeon.into()),
            ]),
            nine,
        );
    }

    fn pocket_and(rewards: DungeonRewards, pocket: LinksPocket) -> Settings {
        Settings::from([
            (Setting::DungeonRewards, rewards.into()),
            (Setting::LinksPocket, pocket.into()),
        ])
    }

    /// What Link's Pocket holds, when it's a check.
    fn pocketed<'a>(placements: &[Placement<'a>]) -> Option<&'a str> {
        let mut held = placements
            .iter()
            .filter(|p| Check::LinksPocket == p.check.hash);
        held.next().map(|p| p.item)
    }

    /// A pick of a reward puts one in the pocket, of the kind it names, and
    /// the other eight on the bosses, never Rauru, or anywhere.
    #[test]
    fn a_reward_picked_for_the_pocket_is_there_and_the_bosses_get_the_rest() {
        for (pick, stone, medallion) in [
            (LinksPocket::StoneOrMedallion, true, true),
            (LinksPocket::Stone, true, false),
            (LinksPocket::Medallion, false, true),
        ] {
            let fits = |item: &str| {
                let is_stone = is_stone(item);
                is_reward(item) && if is_stone { stone } else { medallion }
            };
            seeds_fill_and(&pocket_and(DungeonRewards::Bosses, pick), |filled| {
                let held = pocketed(&filled.placements).unwrap();
                assert!(fits(held), "{pick:?}: {held}");
                let mut spots = rewards_at(filled.placements.iter());
                spots.sort();
                // The pocket's own, Rauru's empty check, the eight bosses'.
                let want = [vec![(false, true), (true, false)], vec![(true, true); 8]].concat();
                assert_eq!(spots, want, "{pick:?}");
                let rauru = (filled.placements.iter())
                    .find(|p| Check::MarketGiftFromRauru == p.check.hash)
                    .unwrap();
                assert!(!is_reward(rauru.item), "{pick:?}");
            });
            seeds_fill_and(&pocket_and(DungeonRewards::Anywhere, pick), |filled| {
                let held = pocketed(&filled.placements).unwrap();
                assert!(fits(held), "{pick:?}: {held}");
            });
        }
    }

    /// Anything leaves the nine to the bosses and Rauru, and a pick that
    /// waits on the rewards makes no check.
    #[test]
    fn a_pocket_of_anything_leaves_the_bosses_theirs() {
        seeds_fill_and(
            &pocket_and(DungeonRewards::Bosses, LinksPocket::Anything),
            |filled| {
                assert!(!is_reward(pocketed(&filled.placements).unwrap()));
                assert_eq!(rewards_at(filled.placements.iter()), [(true, true); 9]);
            },
        );
        seeds_fill_and(
            &pocket_and(DungeonRewards::Vanilla, LinksPocket::Anything),
            |filled| {
                assert!(pocketed(&filled.placements).is_some());
            },
        );
        seeds_fill_and(
            &pocket_and(DungeonRewards::Vanilla, LinksPocket::Stone),
            |filled| {
                assert_eq!(pocketed(&filled.placements), None);
            },
        );
    }

    /// The pocket keeps what the player put there, or filler while it's
    /// excluded, whatever its pick, and the nine stay with their givers.
    #[test]
    fn a_pocket_taken_or_excluded_leaves_the_rewards_to_their_givers() {
        let Some(romfs) = dev_dump() else { return };
        let settings = settings::favorites::randomizer_and(pocket_and(
            DungeonRewards::Bosses,
            LinksPocket::StoneOrMedallion,
        ));
        let open = crate::start_edits::new_game(&settings).unwrap();
        let checks = crate::holders::roster::dealt(&romfs, &open).unwrap();
        let pocket = checks
            .iter()
            .find(|c| Check::LinksPocket == c.hash)
            .unwrap();
        let mut excluded = open.clone();
        excluded.excluded.insert(pocket.hash);
        let taken = Fixed::from([(pocket.hash, item::HOOKSHOT.to_string())]);
        let (book, ctx) = (Book::load().unwrap(), Ctx::unrolled(&open));
        let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
        for (new_game, fixed) in [(&open, &taken), (&excluded, &Fixed::new())] {
            for seed in 0..5 {
                let deal = deal(&checks, fixed, new_game).unwrap();
                let filled = fill(
                    &world,
                    None,
                    &checks,
                    deal,
                    seed * TRIES,
                    new_game,
                    &Run::silent(),
                );
                let filled = filled.unwrap();
                assert_eq!(rewards_at(filled.placements.iter()), [(true, true); 9]);
            }
        }
    }

    #[test]
    fn a_pocket_without_logic_holds_its_pick_too() {
        let Some(romfs) = dev_dump() else { return };
        for (rewards, pick) in [
            (DungeonRewards::Bosses, LinksPocket::Stone),
            (DungeonRewards::Anywhere, LinksPocket::Medallion),
        ] {
            let settings = settings::favorites::randomizer_and(pocket_and(rewards, pick));
            let fixed = Fixed::new();
            for seed in 0..SEEDS {
                let new_game = crate::start_edits::new_game(&settings).unwrap();
                let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
                let deal = deal(&checks, &fixed, &new_game).unwrap();
                let dealt = scatter(deal, seed, &new_game).unwrap();
                let held = pocketed(&dealt).unwrap();
                let stone = is_stone(held);
                assert!(
                    is_reward(held) && stone == (pick == LinksPocket::Stone),
                    "{held}"
                );
            }
        }
    }

    /// The pick shuffles: over a few seeds a boss gives more than one reward.
    #[test]
    fn bosses_seeds_shuffle_which_boss_gives_which() {
        let seen = std::sync::Mutex::new(std::collections::BTreeSet::new());
        seeds_fill_and(&Settings::from([bosses()]), |filled| {
            let gohma = filled
                .placements
                .iter()
                .find(|p| p.check.item == *item::STONE_FOREST.get());
            seen.lock().unwrap().insert(gohma.unwrap().item.to_owned());
        });
        if dev_dump().is_some() {
            assert!(seen.into_inner().unwrap().len() > 4);
        }
    }

    /// An exclusion or a player's own placement wins over the pick, and the
    /// reward it pushes out still lands.
    #[test]
    fn a_boss_check_taken_or_excluded_sends_its_reward_anywhere() {
        let Some(romfs) = dev_dump() else { return };
        let settings = settings::favorites::randomizer_and(Settings::from([bosses()]));
        let mut new_game = crate::start_edits::new_game(&settings).unwrap();
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let theirs: Vec<u64> = (checks.iter())
            .filter(|c| gives(c))
            .map(|c| c.hash)
            .collect();
        let (taken, excluded) = (theirs[0], theirs[1]);
        new_game.excluded.insert(excluded);
        let fixed = Fixed::from([(taken, item::HOOKSHOT.to_string())]);
        let (book, ctx) = (Book::load().unwrap(), Ctx::unrolled(&new_game));
        let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
        for seed in 0..20 {
            let deal = deal(&checks, &fixed, &new_game).unwrap();
            let run = Run::silent();
            let filled = fill(&world, None, &checks, deal, seed * TRIES, &new_game, &run).unwrap();
            let at = |h| {
                filled
                    .placements
                    .iter()
                    .find(|p| p.check.hash == h)
                    .unwrap()
                    .item
            };
            assert_eq!(at(taken), item::HOOKSHOT.get());
            assert!(!is_reward(at(excluded)));
            let mut spots = rewards_at(filled.placements.iter());
            spots.sort();
            let (away, kept) = ((false, true), (true, true));
            let empty = (true, false);
            assert_eq!(
                spots,
                [[away; 2].as_slice(), &[empty; 2], &[kept; 7]].concat(),
                "{seed}"
            );
        }
    }

    #[test]
    fn bosses_seeds_without_logic_keep_the_rewards_there_too() {
        let Some(romfs) = dev_dump() else { return };
        let settings = settings::favorites::randomizer_and(Settings::from([
            bosses(),
            (Setting::MapsCompasses, MapsCompasses::OwnDungeon.into()),
        ]));
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let fixed = Fixed::new();
        for seed in 0..SEEDS {
            let deal = deal(&checks, &fixed, &new_game).unwrap();
            let dealt = scatter(deal, seed, &new_game).unwrap();
            assert_eq!(rewards_at(dealt.iter()), [(true, true); 9], "{seed}");
        }
    }
}
