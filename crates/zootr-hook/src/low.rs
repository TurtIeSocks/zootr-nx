//! What a check gives in place of ammo Link can't fire yet: the supply
//! he's lowest on, or a Red Rupee with none low. The hook works it out as
//! a map loads and as Link changes dungeon rooms, and sets the winner's
//! Bool. Every holder reads those, so what it shows is what it gives.

use crate::switches::{HAS_BOMBCHU, HAS_BOW, HAS_SLINGSHOT};

/// The start of each supply's pouch name in the hook's table and, after
/// `IsGet.`, of its Bool's. Alone it names the line that lists them all,
/// and what that line gives with nothing low. Short, for the table's room.
pub const LOW: &str = "Lo";

/// A supply that can stand in.
#[derive(Clone, Copy, Debug)]
pub struct Supply {
    /// Its place in [`crate::switches::REFILLS`].
    pub refill: usize,
    /// The Bool set once Link has found what fires it, or a first one of
    /// it, 0 where his cap says so: no bag, or no meter, holds none.
    pub found_by: u32,
    /// Its own Bool, set while it's the one Link is lowest on.
    pub low: u32,
}

const fn supply(refill: usize, found_by: u32, low: u32) -> Supply {
    Supply {
        refill,
        found_by,
        low,
    }
}

/// How many supplies can stand in.
pub const SUPPLIES: usize = 8;

/// Every supply, the one that wins a tie first: Bombchus, bombs, arrows,
/// Deku Seeds, magic, hearts, Deku Nuts and Deku Sticks.
pub const SUPPLY: [Supply; SUPPLIES] = [
    supply(7, HAS_BOMBCHU, 0x92e6_462a),
    supply(6, 0, 0x43fc_e592),
    supply(5, HAS_BOW, 0x22d4_96e1),
    supply(4, HAS_SLINGSHOT, 0xfa9d_ff17),
    supply(1, 0, 0x409a_4f4b),
    supply(0, 0, 0xc960_ba63),
    supply(3, 0, 0x187a_2f22),
    supply(2, 0, 0xb18d_4bf5),
];

/// The Int a randomized seed adds, a packed [`Rule`]. Without it the hook
/// leaves the Bools alone.
pub const RULE: u32 = 0x9a68_eed2;
/// [`RULE`]'s name.
pub const RULE_NAME: &str = "Rando_LowRule";

/// The dungeon room Link is in, -1 outside any.
pub const ROOM: u32 = 0x9b52_9f63;

/// When a supply counts as low, and who can use it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    /// The share of its cap, in percent, a supply has to be under.
    pub under: u8,
    /// The supplies child Link can use, a bit each in [`SUPPLY`]'s order.
    pub child: u8,
    /// And adult Link.
    pub adult: u8,
}

impl Rule {
    pub fn pack(self) -> i32 {
        i32::from_le_bytes([self.under, self.child, self.adult, 0])
    }

    pub fn unpack(rule: i32) -> Self {
        let [under, child, adult, _] = rule.to_le_bytes();
        Self {
            under,
            child,
            adult,
        }
    }

    /// Whether Link can use supply `i` at his age.
    pub fn usable(self, i: usize, child: bool) -> bool {
        let by_age = if child { self.child } else { self.adult };
        by_age >> i & 1 == 1
    }
}

/// How much Link has of a supply, and the most he can hold: 0 for one he
/// can't hold or use.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stock {
    pub have: i32,
    pub cap: i32,
}

/// The supply with the lowest share of its cap, if that's under `under`
/// percent, or under full while a rupee is no use: a full wallet, or none.
/// The first of equals wins.
pub fn lowest(stocks: &[Stock; SUPPLIES], rupees: Stock, under: u8) -> Option<usize> {
    let mut least = Stock {
        have: if rupees.have >= rupees.cap {
            100
        } else {
            under.into()
        },
        cap: 100,
    };
    let mut low = None;
    for (i, &s) in stocks.iter().enumerate() {
        // A cap of 0 is under nothing.
        let [mine, other] = [(s.have, least.cap), (least.have, s.cap)]
            .map(|(have, cap)| i64::from(have) * i64::from(cap));
        if mine < other {
            (least, low) = (s, Some(i));
        }
    }
    low
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::switches::{BULLET_BAG_SLOT, Cap, QUIVER_SLOT, REFILLS, RUPEE, WALLET as RUPEES};

    #[test]
    fn each_supply_reads_its_own_stock() {
        let bag = |i: usize| match REFILLS[SUPPLY[i].refill].cap {
            Cap::Bag(slot, _) => slot,
            cap => panic!("{cap:?} is no bag"),
        };
        assert_eq!(REFILLS[SUPPLY[0].refill].cap, Cap::Bombchus);
        assert_eq!((bag(2), SUPPLY[2].found_by), (QUIVER_SLOT, HAS_BOW));
        assert_eq!(
            (bag(3), SUPPLY[3].found_by),
            (BULLET_BAG_SLOT, HAS_SLINGSHOT)
        );
        assert_eq!(REFILLS[RUPEES].value, RUPEE);
        let mut used = SUPPLY.map(|s| s.refill);
        used.sort();
        assert_eq!(used, [0, 1, 2, 3, 4, 5, 6, 7]);
    }

    const WALLET: Stock = Stock { have: 5, cap: 200 };

    fn stock(have: i32, cap: i32) -> Stock {
        Stock { have, cap }
    }

    /// Full on everything but `short`, each a supply and its stock.
    fn with(short: &[(usize, Stock)]) -> [Stock; SUPPLIES] {
        let mut all = [stock(20, 20); SUPPLIES];
        for &(i, s) in short {
            all[i] = s;
        }
        all
    }

    #[test]
    fn each_supply_wins_when_its_share_is_the_lowest() {
        for i in 0..SUPPLIES {
            let other = (i + 1) % SUPPLIES;
            // More of it than of the other, but a lower share.
            let all = with(&[(i, stock(10, 50)), (other, stock(8, 20))]);
            assert_eq!(lowest(&all, WALLET, 50), Some(i));
        }
    }

    #[test]
    fn half_a_cap_is_not_low() {
        assert_eq!(lowest(&with(&[(1, stock(9, 20))]), WALLET, 50), Some(1));
        assert_eq!(lowest(&with(&[(1, stock(10, 20))]), WALLET, 50), None);
        assert_eq!(lowest(&with(&[(1, stock(10, 20))]), WALLET, 51), Some(1));
    }

    #[test]
    fn anything_under_full_is_low_while_a_rupee_is_no_use() {
        let all = with(&[(1, stock(15, 20))]);
        assert_eq!(lowest(&all, WALLET, 50), None);
        assert_eq!(lowest(&all, stock(200, 200), 50), Some(1));
        assert_eq!(lowest(&all, stock(0, 0), 50), Some(1));
        assert_eq!(lowest(&with(&[]), stock(200, 200), 50), None);
    }

    #[test]
    fn the_first_of_equals_wins() {
        let all = with(&[(3, stock(5, 50)), (5, stock(2, 20)), (6, stock(1, 10))]);
        assert_eq!(lowest(&all, WALLET, 50), Some(3));
        assert_eq!(lowest(&[stock(0, 20); SUPPLIES], WALLET, 50), Some(0));
    }

    #[test]
    fn a_supply_link_cant_hold_never_wins() {
        let all = with(&[(0, stock(0, 0)), (1, stock(3, 0))]);
        assert_eq!(lowest(&all, WALLET, 50), None);
        assert_eq!(lowest(&all, stock(0, 0), 50), None);
    }

    #[test]
    fn a_rule_comes_back_as_packed() {
        let rule = Rule {
            under: 50,
            child: 0b1111_1011,
            adult: 0b0111_0111,
        };
        assert_eq!(Rule::unpack(rule.pack()), rule);
        assert!(!rule.usable(2, true) && rule.usable(2, false));
        assert!(rule.usable(3, true) && !rule.usable(3, false));
    }
}
