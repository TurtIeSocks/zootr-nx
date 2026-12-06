//! The rupee budget (rupee budget spec): along the playthrough, Link
//! affords every priced check holding progression from rupees he finds
//! once. Farming, by any means, counts for nothing.

use std::collections::HashMap;

use anyhow::{Result, bail};

use crate::checks::ItemCheck;
use crate::known::{Name, actor};
use crate::logic::{Got, Play, World};
use crate::rules::{Ctx, Have, Need};
use crate::settings::{FULL_WALLETS, NewGame};
use crate::shops::CAPS;
use crate::world::Era;

/// What each rupee Link finds is worth: its `BundleActorNum` in the pouch
/// table, the green one counting itself. A chest's copy is worth its
/// rupee's. The silver rupee has no row: a puzzle piece, not money.
const VALUES: [(&Name, i32); 10] = [
    (actor::OBJ_RUPEE_GREEN, 1),
    (actor::OBJ_RUPEE_BLUE, 5),
    (actor::OBJ_RUPEE_RED, 20),
    (actor::OBJ_RUPEE_PURPLE, 50),
    (actor::OBJ_RUPEE_GOLD, 200),
    (actor::T_BOX_RUPEE_GREEN, 1),
    (actor::T_BOX_RUPEE_BLUE, 5),
    (actor::T_BOX_RUPEE_RED, 20),
    (actor::T_BOX_RUPEE_PURPLE, 50),
    (actor::T_BOX_RUPEE_GOLD, 200),
];

/// What finding `item` adds to Link's rupees, if it's a rupee.
fn value(item: &str) -> Option<i32> {
    VALUES.iter().find(|(n, _)| &***n == item).map(|&(_, v)| v)
}

pub struct Budget {
    /// Each wallet's cap with what holds it, the largest first.
    wallets: Vec<(i32, Need)>,
    /// The rupees a new game starts with.
    start: i32,
    /// Full Wallets: each wallet arrives full.
    full: bool,
}

/// One round's checks: each one's hash and what it holds.
type Round<'a> = Vec<(u64, &'a str)>;

impl Budget {
    pub fn new(new_game: &NewGame) -> Result<Self> {
        let ctx = Ctx::new(new_game);
        let wallets = CAPS.iter().rev().map(|&c| Ok((c, ctx.wallet(c)?)));
        Ok(Self {
            wallets: wallets.collect::<Result<_>>()?,
            start: new_game.start.rupees(),
            full: new_game.on.contains(FULL_WALLETS),
        })
    }

    /// What the largest wallet `have` holds holds: 0 with none.
    fn cap(&self, have: &Have) -> i32 {
        let held = self.wallets.iter().find(|(_, n)| n.met(have, Era::Adult));
        held.map_or(0, |&(cap, _)| cap)
    }

    /// Whether `play` affords every priced check holding an `important`
    /// item when it's reached. Fails naming the first it can't.
    pub fn affords(
        &self,
        world: &World,
        checks: &[ItemCheck],
        play: &Play,
        at: &HashMap<u64, &str>,
        start: &Have,
        important: &dyn Fn(&str) -> bool,
    ) -> Result<()> {
        let rounds = play.rounds.iter().map(|round| {
            let checks = round.iter().filter_map(|g| match g {
                Got::Check(h) => Some((*h, *at.get(h)?)),
                Got::Source(_) => None,
            });
            checks.collect()
        });
        let name = |hash| {
            let c = checks.iter().find(|c| c.hash == hash);
            c.map_or(String::new(), |c| format!("{} {} ", c.area, c.holder))
        };
        self.walk(rounds, &world.prices, start, important, &name)
    }

    /// Round by round: wallets raise the cap, then found rupees fill up to
    /// it, then each buy is paid, the best order inside a round.
    fn walk<'a>(
        &self,
        rounds: impl Iterator<Item = Round<'a>>,
        prices: &HashMap<u64, i32>,
        start: &Have,
        important: &dyn Fn(&str) -> bool,
        name: &dyn Fn(u64) -> String,
    ) -> Result<()> {
        let mut have = start.clone();
        let mut cap = self.cap(&have);
        let mut balance = self.start.min(cap);
        for (n, round) in rounds.enumerate() {
            round.iter().for_each(|(_, item)| have.add(item));
            let raised = self.cap(&have);
            if raised > cap {
                cap = raised;
                if self.full {
                    balance = cap;
                }
            }
            // A rupee on a shelf is bought, not found.
            let found = round.iter().filter(|(h, _)| !prices.contains_key(h));
            let found = found.filter_map(|(_, item)| value(item));
            balance = found.fold(balance, |b, v| (b + v).min(cap));
            for &(hash, item) in &round {
                let Some(&price) = prices.get(&hash).filter(|_| important(item)) else {
                    continue;
                };
                if balance < price {
                    bail!(
                        "{}({hash}) sells {item} for {price} at round {}, and Link has found {balance}",
                        name(hash),
                        n + 1
                    );
                }
                balance -= price;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADULTS: &str = "FakeWallet_Adult";
    const KOKIRI: &str = "FakeWallet_Kokiri";
    const SLINGSHOT: &str = "FakeSlingshot";
    const JUNK: &str = "FakeArrows";

    fn red() -> &'static str {
        actor::OBJ_RUPEE_RED.get()
    }

    fn gold() -> &'static str {
        actor::T_BOX_RUPEE_GOLD.get()
    }

    fn holds(item: &str) -> Need {
        Need::Items {
            actors: vec![item.into()],
            count: 1,
        }
    }

    /// The Kokiri Wallet held from the start, unless `shuffled`.
    fn budget(shuffled: bool, full: bool) -> Budget {
        let kokiri = if shuffled {
            holds(KOKIRI)
        } else {
            Need::Always
        };
        Budget {
            wallets: vec![(500, holds(ADULTS)), (200, kokiri)],
            start: 0,
            full,
        }
    }

    /// Walks `rounds`, each check's price in `prices`, the Slingshot and
    /// the wallets progression.
    fn walk(b: &Budget, rounds: &[&[(u64, &str)]], prices: &[(u64, i32)]) -> Result<()> {
        let rounds = rounds.iter().map(|r| r.to_vec());
        let prices = prices.iter().copied().collect();
        let important = |i: &str| [SLINGSHOT, ADULTS, KOKIRI].contains(&i);
        b.walk(rounds, &prices, &Have::default(), &important, &|_| {
            String::new()
        })
    }

    /// Five red rupees: 100.
    fn reds(from: u64) -> Vec<(u64, &'static str)> {
        (from..from + 5).map(|h| (h, red())).collect()
    }

    #[test]
    fn the_locked_forest_with_100_found_cant_buy_a_200_slingshot() {
        let b = budget(false, false);
        let e = walk(&b, &[&reds(1), &[(9, SLINGSHOT)]], &[(9, 200)]).unwrap_err();
        assert!(
            e.to_string()
                .contains("for 200 at round 2, and Link has found 100"),
            "{e}"
        );
    }

    #[test]
    fn rupees_found_in_the_buys_round_pay_for_it() {
        let b = budget(false, false);
        let round = [reds(1), reds(6), vec![(11, SLINGSHOT)]].concat();
        assert!(walk(&b, &[&round], &[(11, 200)]).is_ok());
    }

    #[test]
    fn a_later_round_never_pays_an_earlier_buy() {
        let b = budget(false, false);
        let rounds: [&[_]; 2] = [&[(1, SLINGSHOT)], &[(2, gold())]];
        assert!(walk(&b, &rounds, &[(1, 150)]).is_err());
    }

    #[test]
    fn rupees_past_the_wallet_are_lost() {
        let b = budget(false, false);
        // 400 found in the Kokiri Wallet keeps 200, short of 250.
        let rounds: [&[_]; 3] = [
            &[(1, gold()), (2, gold())],
            &[(3, ADULTS)],
            &[(4, SLINGSHOT)],
        ];
        assert!(walk(&b, &rounds, &[(4, 250)]).is_err());
        // Found after the Adult's Wallet, all 400 stay.
        let rounds: [&[_]; 3] = [
            &[(3, ADULTS)],
            &[(1, gold()), (2, gold())],
            &[(4, SLINGSHOT)],
        ];
        assert!(walk(&b, &rounds, &[(4, 250)]).is_ok());
    }

    #[test]
    fn full_wallets_fill_each_wallet_on_its_get() {
        let rounds: [&[_]; 2] = [&[(1, ADULTS)], &[(2, SLINGSHOT)]];
        assert!(walk(&budget(false, true), &rounds, &[(2, 500)]).is_ok());
        assert!(walk(&budget(false, false), &rounds, &[(2, 500)]).is_err());
    }

    #[test]
    fn a_shuffled_kokiri_wallet_holds_nothing_until_found() {
        let b = budget(true, false);
        let rounds: [&[_]; 3] = [&reds(1), &[(8, KOKIRI)], &[(9, SLINGSHOT)]];
        assert!(walk(&b, &rounds, &[(9, 10)]).is_err());
    }

    #[test]
    fn junk_on_a_shelf_is_never_paid_and_a_shelf_rupee_never_found() {
        let b = budget(false, false);
        assert!(walk(&b, &[&[(1, JUNK)]], &[(1, 200)]).is_ok());
        // A gold rupee bought for 10 adds nothing toward the Slingshot.
        let rounds: [&[_]; 2] = [&[(1, gold())], &[(2, SLINGSHOT)]];
        assert!(walk(&b, &rounds, &[(1, 10), (2, 100)]).is_err());
    }

    #[test]
    fn each_buy_spends_what_the_last_left() {
        let b = budget(false, false);
        let rounds: [&[_]; 2] = [&reds(1), &[(8, SLINGSHOT), (9, ADULTS)]];
        assert!(walk(&b, &rounds, &[(8, 60), (9, 40)]).is_ok());
        assert!(walk(&b, &rounds, &[(8, 60), (9, 41)]).is_err());
    }

    #[test]
    fn each_rupee_is_worth_its_pouch_rows_bundle() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let bundles = crate::shops::goods::Bundles::load(&romfs).unwrap();
        for (rupee, worth) in VALUES {
            // The green rupee is the unit the others bundle.
            let green = [actor::OBJ_RUPEE_GREEN, actor::T_BOX_RUPEE_GREEN].contains(&rupee);
            let bundles = if green {
                Some(1)
            } else {
                bundles.greens(rupee)
            };
            assert_eq!(bundles, Some(worth), "{rupee}");
        }
    }
}
