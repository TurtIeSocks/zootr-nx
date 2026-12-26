//! The checks whose item is our choice, since the game puts nothing there, or
//! nothing the pool can hold: what each source brings ([`Fillers`]), and the
//! rupees traded for ammo.
//!
//! The pool deals with each source's usual item. Its slots turn into the
//! row's pick last ([`settle`]), once keys and added items have taken
//! theirs, so no pick can leave those without room.

use std::collections::HashMap;

use crate::checks::{Filler, ItemCheck};
use crate::known::{ItemName, item};
use crate::rng::Rng;
use crate::settings::Fillers;
use crate::{keys, packs, starting};

/// Salt for the ammo's roll, so it doesn't follow the deal's.
const SALT: u64 = 0x6669_6c6c_6572_7321;

/// The rupees a trade takes, cheapest first: a chest's and a loose one of
/// each color. A Purple or Gold Rupee is never worth a pack.
pub const TRADED: [[&ItemName; 2]; 3] = [
    [item::T_BOX_RUPEE_GREEN, item::OBJ_RUPEE_GREEN],
    [item::T_BOX_RUPEE_BLUE, item::OBJ_RUPEE_BLUE],
    [item::T_BOX_RUPEE_RED, item::OBJ_RUPEE_RED],
];

/// Turn each slot of `items` its source filled into the source's pick,
/// then trade the cheapest rupees for ammo.
pub fn settle(fillers: &Fillers, items: &mut [ItemName], sources: &[Option<Filler>], seed: u64) {
    let mut rng = Rng::new(seed ^ SALT);
    let mut ammo = || *packs::AMMO[rng.below(packs::KINDS as u64) as usize].pack;
    for (item, source) in items.iter_mut().zip(sources) {
        let Some(at) = source.map(|s| s as usize) else {
            continue;
        };
        if fillers.picks[at] != Fillers::USUAL[at] {
            *item = fillers.picks[at].item().map_or_else(&mut ammo, |n| *n);
        }
    }
    let mut rupees = Vec::new();
    for color in &TRADED {
        let is = |at: &usize| color.iter().any(|r| **r == items[*at]);
        rupees.extend((0..items.len()).filter(is));
    }
    for &at in &rupees[..(rupees.len() * fillers.traded + 50) / 100] {
        items[at] = ammo();
    }
}
/// What filled `check`'s slot, now holding `item`.
fn source(check: &ItemCheck, item: &ItemName) -> Option<Filler> {
    match check.filler {
        Some(filler) if check.item == *item => Some(filler),
        _ if check.item == *item => None,
        _ if *keys::INSTEAD == *item => Some(Filler::Keys),
        _ if *starting::FILLER == *item => Some(Filler::Started),
        _ => None,
    }
}

/// What filled each slot of a pool.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filled {
    /// Each slot's source, if one filled it.
    pub by: Vec<Option<Filler>>,
    /// How many keys the pool holds past its key chests: each took a
    /// chest's own Red Rupee.
    pub short: usize,
    /// How many of the key chests' slots hold what came in for another item
    /// the pool can't: a cow's bottle past the pouch's five.
    pub bottles: usize,
}

/// What filled each of `items`, one per check of `from`, before the keys
/// went in: `dealt` is the same slots after. A key takes any Red Rupee, but
/// it's a key chest's the pool is short of then, and past those a chest's
/// own, before one another source brought.
pub fn sources(
    checks: &[ItemCheck],
    from: &[u64],
    items: &[ItemName],
    dealt: &[ItemName],
) -> Filled {
    let by_hash: HashMap<u64, &ItemCheck> = checks.iter().map(|c| (c.hash, c)).collect();
    let mut out: Vec<_> = (from.iter().zip(items))
        .map(|(hash, item)| source(by_hash.get(hash)?, item))
        .collect();
    let other = |(hash, by): &(&u64, &Option<Filler>)| {
        let own = by_hash.get(*hash).map(|c| keys::pooled(c));
        **by == Some(Filler::Keys) && own != Some(keys::INSTEAD)
    };
    let bottles = from.iter().zip(&out).filter(other).count();
    let taken = |at: usize| items[at] != dealt[at];
    let mut short = 0;
    for at in (0..items.len()).filter(|&at| taken(at)) {
        let filler = out[at].take();
        if filler == Some(Filler::Keys) {
            continue;
        }
        let left = |by: Option<Filler>| {
            (0..out.len()).find(|&i| out[i] == by && items[i] == items[at] && !taken(i))
        };
        let spare = left(Some(Filler::Keys));
        short += usize::from(spare.is_none());
        if let Some(spare) = spare.or_else(|| left(None)) {
            out[spare] = filler;
        }
    }
    Filled {
        by: out,
        short,
        bottles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::chest;
    use crate::settings::{Brings, NewGame, Setting, Settings};

    #[test]
    fn a_trade_takes_the_cheapest_and_never_purple_or_gold() {
        needs_names!();
        let [green, blue, red] = TRADED.map(|c| *c[0]);
        let rich = [*item::T_BOX_RUPEE_PURPLE, *item::T_BOX_RUPEE_GOLD];
        let pool = [red, rich[0], blue, green, rich[1], green];
        let after = |traded| {
            let mut items = pool;
            let fillers = Fillers {
                traded,
                ..Fillers::default()
            };
            settle(&fillers, &mut items, &[None; 6], 7);
            let ammo = |i: &ItemName| crate::packs::is_ammo(i);
            for (was, is) in pool.iter().zip(&items) {
                assert!(was == is || ammo(is), "{was} became {is}");
            }
            (0..6).filter(|&i| ammo(&items[i])).collect::<Vec<_>>()
        };
        assert!(after(0).is_empty());
        assert_eq!(after(50), [3, 5]);
        assert_eq!(after(75), [2, 3, 5]);
        assert_eq!(after(100), [0, 2, 3, 5]);
    }

    /// A key takes the first Red Rupee, a chest's own here. The pool is then
    /// a key chest's filler short, not the chest's rupee.
    #[test]
    fn a_dealt_key_uses_up_a_key_chests_filler() {
        needs_names!();
        let red = *keys::INSTEAD;
        let checks = [
            chest(1, &red),
            chest(2, keys::SMALL),
            chest(3, keys::SMALL),
            chest(4, &ItemName::of("Item_A")),
        ];
        let before = [red, red, red, *starting::FILLER];
        let mut dealt = before;
        dealt[0] = ItemName::of("Item_FakeKey");
        let found = sources(&checks, &[1, 2, 3, 4], &before, &dealt);
        let started = Some(Filler::Started);
        assert_eq!(found.by, [None, None, Some(Filler::Keys), started]);
        assert_eq!(found.short, 0);
    }

    /// Two keys and one key chest: the second takes a chest's own rupee,
    /// though the shop's comes first.
    #[test]
    fn a_key_past_the_key_chests_takes_a_chest_s_own_rupee() {
        needs_names!();
        let red = *keys::INSTEAD;
        let refill = ItemCheck {
            filler: Some(Filler::Refills),
            ..chest(1, &red)
        };
        let checks = [
            refill,
            chest(2, keys::SMALL),
            chest(3, &red),
            chest(4, &red),
        ];
        let key = ItemName::of("Item_FakeKey");
        let found = sources(&checks, &[1, 2, 3, 4], &[red; 4], &[key, key, red, red]);
        assert_eq!(found.by, [None, None, Some(Filler::Refills), None]);
        assert_eq!(found.short, 1);
    }

    #[test]
    fn a_seed_says_what_its_filler_is_only_in_a_randomizer() {
        let read = |random: bool| {
            let settings = Settings::from([
                (Setting::FillerFish, Brings::RecoveryHeart.into()),
                (Setting::RupeesForAmmo, 50.into()),
                (Setting::Chests, random.into()),
            ]);
            NewGame::from_settings(&settings).unwrap().fillers
        };
        assert_eq!(read(false), Fillers::default());
        let mut picks = Fillers::USUAL;
        picks[Filler::Fish as usize] = Brings::RecoveryHeart;
        assert_eq!(read(true), Fillers { picks, traded: 50 });
    }
}
