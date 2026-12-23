//! What a deal's pool holds: each free check's item at its level, what
//! settings add, less what Link starts with, its bottles and keys settled.

use std::collections::HashSet;

use anyhow::Result;

use super::{Fixed, Placement, Pool, Started, pooled, unique_chests};
use crate::checks::{Filler, ItemCheck};
use crate::filler;
use crate::keys::KeyModes;
use crate::known::item;
use crate::narrowing::{Let, allowed, shuffleable, stays_vanilla};
use crate::progressive::Lines;
use crate::settings::{Fillers, MapsCompasses, NewGame, Setting};
use crate::{bottles, cows, gifts, keys, map_copies, packs, pool, starting};

/// Some checks, by reference.
type Checks<'a> = Vec<&'a ItemCheck>;

/// What a deal reads: the checks, plando's placements and the settings.
pub(super) struct Dealer<'a, 'n> {
    pub(super) checks: &'a [ItemCheck],
    pub(super) fixed: &'a Fixed,
    pub(super) new_game: &'n NewGame,
    /// Checks left out of the shuffle, holding their own item.
    pub(super) left: &'n HashSet<u64>,
    pub(super) lines: Lines,
    pub(super) open: Let,
}

impl<'a> Dealer<'a, '_> {
    /// `item` at the level the pool holds it: its line's first with
    /// progressive items on.
    pub(super) fn level(&self, item: &'a str) -> &'a str {
        match self.new_game.on.has(Setting::ProgressiveItems) {
            true => self.lines.first(item),
            false => item,
        }
    }

    /// What `c` brings to the pool. With every map and compass held from the
    /// start, a map or compass chest brings a filler instead of its copy. A
    /// map isn't a key, so it takes the started items' filler
    /// ([`starting::FILLER`]) rather than the key chest's stand-in, which
    /// only exists to hold a slot for a dealt key copy ([`keys::swap_in`]).
    pub(super) fn pooled(&self, c: &'a ItemCheck) -> &'a str {
        match self.open.maps {
            MapsCompasses::Start if map_copies::pooled(c).is_some() => starting::FILLER,
            _ => self.packed(pooled(c)),
        }
    }

    /// `item` as the pool holds it at the seed's Pack Sizes.
    pub(super) fn packed(&self, item: &'a str) -> &'a str {
        packs::given(self.new_game.packs.sizes, item).map_or(item, |pack| pack.get())
    }

    /// `c`'s own item as it's dealt. Gifts come in a fixed order, Saria's
    /// first, so they keep their own item rather than a line's first level
    /// they couldn't swap.
    pub(super) fn own(&self, c: &'a ItemCheck) -> &'a str {
        match gifts::is_gift(c) {
            true => pooled(c),
            false => self.level(pooled(c)),
        }
    }

    /// The checks kept holding their own item, the free checks, and the
    /// pool to deal them: one item per free check, less what `placed` took.
    pub(super) fn pool(
        &self,
        placed: &[Placement<'a>],
    ) -> Result<(Checks<'a>, Checks<'a>, Pool<'a>)> {
        let (new_game, open) = (self.new_game, self.open);
        let occupied: HashSet<_> = placed.iter().map(|p| p.check.hash).collect();
        let progressive = new_game.on.has(Setting::ProgressiveItems);
        // With chests kept, a gift that may not hold its own item keeps it
        // too: only chests could take it off its hands. The minigame prize
        // chests follow Chests, and the gifts no setting deals (Saria's and
        // Zelda's ocarinas) follow NPC Gifts, so with every kind off nothing
        // moves (#531). Bonooru's song is kept ahead of every pick: the game
        // grants it nowhere else, and every check behind Pierre reads it.
        let keeps = |c: &'a ItemCheck| {
            let held = allowed(c, self.level(pooled(c)), progressive);
            let chest_kept = new_game.keep_chests && (!gifts::is_gift(c) || !held);
            let own = match gifts::of(c) {
                _ if gifts::is_prize(c) => new_game.keep_chests,
                _ if stays_vanilla(c) => true,
                Some(g) if g.setting.is_none() => new_game.keep_gifts || chest_kept,
                _ => chest_kept,
            };
            (own || self.left.contains(&c.hash)) && !occupied.contains(&c.hash)
        };
        // Kept checks hold their own item, placed like plando's.
        let (kept, chests): (Vec<_>, Vec<_>) =
            (unique_chests(self.checks, open)?.into_iter()).partition(|c| keeps(c));
        // Levelled before anything is taken: a pinned item is its line's
        // first level, and the pool's own may be a later one.
        let level = |c: &'a ItemCheck| self.level(self.pooled(c));
        let mut pool = Pool::of(&chests, level);
        for p in placed.iter().filter(|p| shuffleable(p.check, open)) {
            pool.take(self.level(p.item), level(p.check));
        }
        let free: Vec<_> = chests
            .into_iter()
            .filter(|c| !occupied.contains(&c.hash))
            .collect();
        if new_game.vanilla {
            pool = Pool::of(&free, |c| self.own(c));
        }
        Ok((kept, free, pool))
    }

    /// What Link owns from the start.
    pub(super) fn owned(&self) -> Vec<&'static str> {
        let mut owned = self.new_game.start.owned();
        if self.new_game.on.has(Setting::MetZelda) {
            // Met Zelda leaves nothing for the cucco to wake.
            owned.push(item::ALARM_CUCCO.get());
        }
        owned
    }

    /// What settings add to the pool (`pool::added`), at the level
    /// the pool holds each, less what Link starts with and what plando
    /// already `placed`, and what Link starts with less those. An added
    /// item Link owns or a check holds never joins the pool, so it takes
    /// no junk rupee's slot.
    pub(super) fn added(&self, placed: &[Placement<'a>]) -> (Vec<&'a str>, Vec<&'static str>) {
        let mut added: Vec<_> = (pool::added(self.new_game).into_iter())
            .map(|i| self.level(i))
            .collect();
        for p in placed {
            if let Some(at) = added.iter().position(|&a| a == self.level(p.item)) {
                added.remove(at);
            }
        }
        pool::less_owned(added, self.owned(), |i| self.level(i))
    }

    /// Take `owned` (the starting items `added` left) out of `pool` and the
    /// `kept` checks' own items, deal the letter as its bottle once King
    /// Zora has moved, and place the kept checks. Then deal the pool's
    /// bottles (`bottles`) and its key copies. Returns each starting item
    /// with the check whose slot it left, and the items to deal.
    pub(super) fn finish(
        &self,
        kept: Checks<'a>,
        pool: Pool<'a>,
        owned: Vec<&'static str>,
        placed: &mut Vec<Placement<'a>>,
    ) -> Result<(Started<'a>, Vec<&'a str>)> {
        let new_game = self.new_game;
        // One swap over both, so a starting item leaves one spot either way.
        let mut all = Pool::of(&kept, |c| self.own(c));
        all.items.extend(pool.items);
        all.from.extend(pool.from);
        let slots = starting::swap_out(&mut all.items, &owned, |i| self.level(i));
        let started = (owned.into_iter().zip(slots))
            .filter_map(|(item, at)| Some((item, all.from[at?])))
            .collect();
        if new_game.on.has(Setting::KingZoraMoved) {
            // Nothing reads the letter once King Zora has moved, so it's dealt
            // as the bottle it comes in, as Ship does.
            for i in all
                .items
                .iter_mut()
                .filter(|i| **i == item::BOTTLE_LETTER.get())
            {
                *i = item::BOTTLE.get();
            }
        }
        let mut items = all.items.split_off(kept.len());
        let from = all.from.split_off(kept.len());
        self.fill_kept(&kept, &mut all.items);
        let kept = kept.into_iter().zip(all.items);
        placed.extend(kept.map(|(check, item)| Placement { check, item }));
        let cows: HashSet<u64> = (self.checks.iter().filter(|c| cows::is_cow(c)))
            .map(|c| c.hash)
            .collect();
        let bottles = bottles::Deal {
            started: new_game.start.bottles(),
            letter: !new_game.on.has(Setting::KingZoraMoved),
            roll: (!new_game.vanilla).then_some(new_game.seed),
        };
        let cow = |i: usize| cows.contains(&from[i]);
        bottles.apply(&mut items, cow, placed.iter().map(|p| p.item))?;
        let fixed: Vec<_> = placed.iter().map(|p| p.item).collect();
        let before = items.clone();
        keys::deal_copies(&mut items, &KeyModes::of(new_game), &fixed)?;
        if !items.is_empty() {
            let silver = crate::silver::dealt(new_game.silver_rupees);
            keys::swap_in(&mut items, silver, &fixed, "silver rupee spots")?;
        }
        if self.fills() {
            let sources = filler::sources(self.checks, &from, &before, &items);
            filler::settle(&new_game.fillers, &mut items, &sources, new_game.seed);
        }
        Ok((started, items))
    }

    /// Whether the seed's filler is any but the usual.
    fn fills(&self) -> bool {
        !self.new_game.vanilla && self.new_game.fillers != Fillers::default()
    }

    /// The picks for the `kept` checks whose own item left them: a key the
    /// seed deals, or one Link starts with. The others keep theirs.
    fn fill_kept(&self, kept: &[&ItemCheck], items: &mut [&'a str]) {
        if !self.fills() {
            return;
        }
        let from: Vec<_> = kept.iter().map(|c| c.hash).collect();
        let mut sources = filler::sources(self.checks, &from, items, items);
        for s in &mut sources {
            *s = s.filter(|s| matches!(s, Filler::Keys | Filler::Started));
        }
        let picks = Fillers {
            traded: 0,
            ..self.new_game.fillers.clone()
        };
        filler::settle(&picks, items, &sources, self.new_game.seed);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::game;
    use super::super::{Deal, deal};
    use super::*;
    use crate::checks::chest;
    use crate::settings::Words;
    use crate::vocab::Item;

    /// A full shuffle's slot items (three bottles, the letter, Talon's
    /// milk), eight cows and some others.
    fn bottle_checks() -> Vec<ItemCheck> {
        let mut checks: Vec<_> = (0..3).map(|n| chest(n, item::BOTTLE)).collect();
        checks.push(chest(3, item::BOTTLE_LETTER));
        checks.push(chest(4, cows::VANILLA));
        checks.extend((5..13).map(|n| ItemCheck {
            holder: cows::HOLDER.into(),
            ..chest(n, cows::VANILLA)
        }));
        checks.extend((13..20).map(|n| chest(n, "Item_A")));
        checks
    }

    const STARTING_BOTTLES: [Item; 5] = [
        Item::Bottle1,
        Item::Bottle2,
        Item::Bottle3,
        Item::Bottle4,
        Item::Bottle5,
    ];

    #[test]
    fn the_pool_deals_five_bottles_less_the_starting_ones() {
        needs_names!();
        let checks = bottle_checks();
        let none = Fixed::new();
        let moved = |start: &[Item]| NewGame {
            on: Words::of([Setting::KingZoraMoved]),
            ..game(false, start)
        };
        let slots = |d: &Deal| d.items.iter().filter(|i| bottles::is_bottle(i)).count();
        let letters = |d: &Deal| {
            d.items
                .iter()
                .filter(|&&i| i == item::BOTTLE_LETTER.get())
                .count()
        };
        let rupees = |d: &Deal| d.items.iter().filter(|&&i| i == bottles::COW.get()).count();
        for n in 0..=5 {
            let start = &STARTING_BOTTLES[..n];
            let dealt = deal(&checks, &none, &moved(start)).unwrap();
            assert_eq!(dealt.items.len(), 20);
            assert_eq!(slots(&dealt), 5 - n, "{n} started, King Zora moved");
            assert_eq!(letters(&dealt), 0);
            assert_eq!(rupees(&dealt), 8, "each cow brings a rupee");
            if n < 5 {
                let dealt = deal(&checks, &none, &game(false, start)).unwrap();
                assert_eq!(slots(&dealt), 5 - n, "{n} started");
                assert_eq!(letters(&dealt), 1, "{n} started: the letter stays");
            }
        }
    }

    #[test]
    fn plando_bottles_past_the_room_are_refused() {
        needs_names!();
        let checks = bottle_checks();
        let fixed = Fixed::from([
            (13, item::BOTTLE.to_string()),
            (14, item::BOTTLE.to_string()),
        ]);
        let dealt = deal(&checks, &fixed, &game(false, &STARTING_BOTTLES[..2])).unwrap();
        assert_eq!(
            dealt.items.iter().filter(|i| bottles::is_bottle(i)).count(),
            1
        );
        let err = deal(&checks, &fixed, &game(false, &STARTING_BOTTLES[..4]))
            .err()
            .unwrap();
        assert!(err.to_string().contains("room for 1"), "{err}");
    }

    #[test]
    fn king_zora_moved_deals_the_letter_as_a_bottle() {
        needs_names!();
        let checks = [chest(1, item::BOTTLE_LETTER), chest(2, "Item_A")];
        let none = Fixed::new();
        let count = |d: &Deal, i: &str| d.items.iter().filter(|&&x| x == i).count();
        let dealt = deal(&checks, &none, &game(false, &[])).unwrap();
        assert_eq!(count(&dealt, item::BOTTLE_LETTER), 1);
        let moved = NewGame {
            on: Words::of([Setting::KingZoraMoved]),
            ..game(false, &[])
        };
        let dealt = deal(&checks, &none, &moved).unwrap();
        assert_eq!(count(&dealt, item::BOTTLE_LETTER), 0);
        let normal = |i: &str| bottles::CONTENTS.iter().any(|c| c.get() == i);
        assert_eq!(dealt.items.iter().filter(|i| normal(i)).count(), 1);
    }
}
