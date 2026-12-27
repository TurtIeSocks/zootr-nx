//! What a deal's pool holds: each free check's item at its level, what
//! settings add, less what Link starts with, its bottles and keys settled.

use std::collections::HashSet;

use anyhow::Result;

use super::{Fixed, Placement, Pool, Started, pooled, unique_chests};
use crate::checks::{Filler, ItemCheck};
use crate::filler::{self, Filled};
use crate::keys::KeyModes;
use crate::known::{ItemName, item};
use crate::narrowing::{Let, allowed, shuffleable, stays_vanilla};
use crate::progressive::Lines;
use crate::settings::{Fillers, MapsCompasses, NewGame, Setting, SilverModes};
use crate::{bottles, cows, gifts, keys, map_copies, packs, pool, starting};

/// Some checks, by reference.
type Checks<'a> = Vec<&'a ItemCheck>;

/// What a deal reads: the checks, plando's placements and the settings.
pub(super) struct Dealer<'a, 'n> {
    pub(super) checks: &'a [ItemCheck],
    pub(super) fixed: &'n Fixed,
    pub(super) new_game: &'n NewGame,
    /// Checks left out of the shuffle, holding their own item.
    pub(super) left: &'n HashSet<u64>,
    pub(super) lines: Lines,
    pub(super) open: Let,
}

impl<'a> Dealer<'a, '_> {
    /// `item` at the level the pool holds it: its line's first with
    /// progressive items on.
    pub(super) fn level(&self, item: &ItemName) -> ItemName {
        match self.new_game.on.has(Setting::ProgressiveItems) {
            true => *self.lines.first(item),
            false => *item,
        }
    }

    /// What `c` brings to the pool. With every map and compass held from the
    /// start, a map or compass chest brings a filler instead of its copy. A
    /// map isn't a key, so it takes the started items' filler
    /// ([`starting::FILLER`]) rather than the key chest's stand-in, which
    /// only exists to hold a slot for a dealt key copy ([`keys::swap_in`]).
    pub(super) fn pooled(&self, c: &ItemCheck) -> ItemName {
        match self.open.maps {
            MapsCompasses::Start if map_copies::pooled(c).is_some() => *starting::FILLER,
            _ => self.packed(pooled(c)),
        }
    }

    /// `item` as the pool holds it at the seed's Pack Sizes.
    pub(super) fn packed(&self, item: &ItemName) -> ItemName {
        *packs::given(self.new_game.packs.sizes, item).unwrap_or(item)
    }

    /// `c`'s own item as it's dealt. Gifts come in a fixed order, Saria's
    /// first, so they keep their own item rather than a line's first level
    /// they couldn't swap.
    pub(super) fn own(&self, c: &ItemCheck) -> ItemName {
        match gifts::is_gift(c) {
            true => *pooled(c),
            false => self.level(pooled(c)),
        }
    }

    /// The checks kept holding their own item, the free checks, and the
    /// pool to deal them: one item per free check, less what `placed` took.
    pub(super) fn pool(&self, placed: &[Placement<'a>]) -> Result<(Checks<'a>, Checks<'a>, Pool)> {
        let (new_game, open) = (self.new_game, self.open);
        let occupied: HashSet<_> = placed.iter().map(|p| p.check.hash).collect();
        // With chests kept, a gift that may not hold its own item keeps it
        // too: only chests could take it off its hands. The minigame prize
        // chests follow Chests, and the gifts no setting deals (Saria's and
        // Zelda's ocarinas) follow NPC Gifts, so with every kind off nothing
        // moves (#531). Bonooru's song is kept ahead of every pick: the game
        // grants it nowhere else, and every check behind Pierre reads it.
        let keeps = |c: &ItemCheck| {
            let held = allowed(c, &self.level(pooled(c)));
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
        let level = |c: &ItemCheck| self.level(&self.pooled(c));
        let mut pool = Pool::of(&chests, level);
        // A copy dealt later is in the pool as its stand-in: placed, it
        // takes one, and leaves every other item to the deal.
        let (mut copies, mut joining) = (self.dealt(), self.joining());
        let stands = |of: &mut Vec<ItemName>, item: &ItemName| {
            let at = of.iter().position(|i| i == item);
            at.map(|at| of.swap_remove(at)).is_some()
        };
        let mut added = Vec::new();
        for p in placed.iter().filter(|p| shuffleable(p.check, open)) {
            let (item, own) = (self.level(&p.item), level(p.check));
            if stands(&mut copies, &p.item) {
                pool.take(keys::INSTEAD, &own);
            } else if stands(&mut joining, &item) {
                added.push(item);
            } else {
                pool.take(&item, &own);
            }
        }
        // An item a setting adds trades in for junk, so placed it takes
        // that junk with it and leaves its check's own item. It goes
        // after the rest, which may name the junk, and is refused where
        // the pool has none, as one the pool deals is. With every check
        // placed nothing is left to trade for.
        if pool.items.len() > added.len() {
            let mut slots = pool::swap_in(&mut pool.items, &added, copies.len())?;
            slots.sort_unstable_by_key(|&(at, _)| std::cmp::Reverse(at));
            slots.into_iter().for_each(|(at, _)| pool.remove(at));
        } else {
            added.iter().for_each(|item| pool.take(item, item));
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
    pub(super) fn owned(&self) -> Vec<ItemName> {
        let mut owned = self.new_game.start.owned();
        if self.new_game.on.has(Setting::MetZelda) {
            // Met Zelda leaves nothing for the cucco to wake.
            owned.push(*item::ALARM_CUCCO);
        }
        owned
    }

    /// What settings add to the pool (`pool::added`), at the level the
    /// pool holds each.
    fn joining(&self) -> Vec<ItemName> {
        let added = pool::added(self.new_game);
        added.iter().map(|i| self.level(i)).collect()
    }

    /// What settings add to the pool ([`Self::joining`]), less what Link
    /// starts with and what plando already `placed`, and what Link starts
    /// with less those. An added item Link owns never joins the pool, so
    /// it takes no junk rupee's slot. One a check holds doesn't join
    /// either: [`Self::pool`] took its junk with the check's slot. A key
    /// plando placed stands for a copy [`Self::finish`] deals before it
    /// stands for a spare added here.
    pub(super) fn added(&self, placed: &[Placement<'a>]) -> (Vec<ItemName>, Vec<ItemName>) {
        let mut added = self.joining();
        let fixed = placed.iter().map(|p| p.item);
        for item in keys::unplaced(fixed, &self.dealt()) {
            if let Some(at) = added.iter().position(|a| *a == self.level(&item)) {
                added.remove(at);
            }
        }
        pool::less_owned(added, self.owned(), |i| self.level(i))
    }

    /// How many key and silver rupee copies [`Self::finish`] deals, each in
    /// a Red Rupee's place, past those `placed` already holds.
    pub(super) fn copies(&self, placed: &[Placement<'a>]) -> usize {
        let fixed: Vec<_> = placed.iter().map(|p| p.item).collect();
        keys::unplaced(self.dealt(), &fixed).count()
    }

    /// Each key and silver rupee copy the seed deals.
    fn dealt(&self) -> Vec<ItemName> {
        let modes = KeyModes::of(self.new_game);
        keys::dealt(&modes).chain(self.silver()).collect()
    }

    /// The silver rupee or pouch copies the seed deals.
    fn silver(&self) -> impl Iterator<Item = ItemName> + use<> {
        crate::silver::dealt(&SilverModes::of(self.new_game)).into_iter()
    }

    /// Take `owned` (the starting items `added` left) out of `pool` and the
    /// `kept` checks' own items, deal the letter as its bottle once King
    /// Zora has moved, and place the kept checks. Then deal the pool's
    /// bottles (`bottles`) and its key copies. Returns each starting item
    /// with the check whose slot it left, the items to deal, and what
    /// filled each one's slot, with the rupee each added item `traded` still in
    /// its own.
    pub(super) fn finish(
        &self,
        kept: Checks<'a>,
        pool: Pool,
        owned: Vec<ItemName>,
        traded: &[(usize, ItemName)],
        placed: &mut Vec<Placement<'a>>,
    ) -> Result<(Started, Vec<ItemName>, Filled)> {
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
            for i in all.items.iter_mut().filter(|i| *i == item::BOTTLE_LETTER) {
                *i = *item::BOTTLE;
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
        bottles.apply(&mut items, cow, placed.iter().map(|p| &p.item))?;
        let fixed: Vec<_> = placed.iter().map(|p| p.item).collect();
        let before = items.clone();
        keys::deal_copies(&mut items, &KeyModes::of(new_game), &fixed)?;
        if !items.is_empty() {
            keys::swap_in(&mut items, self.silver(), &fixed, "silver rupee spots")?;
        }
        let untraded = |of: &[ItemName]| {
            let mut of = of.to_vec();
            traded.iter().for_each(|&(at, rupee)| of[at] = rupee);
            of
        };
        let filled = filler::sources(self.checks, &from, &untraded(&before), &untraded(&items));
        if self.fills() {
            let by = filler::sources(self.checks, &from, &before, &items).by;
            filler::settle(&new_game.fillers, &mut items, &by, new_game.seed);
        }
        Ok((started, items, filled))
    }

    /// Whether the seed's filler is any but the usual.
    fn fills(&self) -> bool {
        !self.new_game.vanilla && self.new_game.fillers != Fillers::default()
    }

    /// The picks for the `kept` checks whose own item left them: a key the
    /// seed deals, or one Link starts with. The others keep theirs.
    fn fill_kept(&self, kept: &[&ItemCheck], items: &mut [ItemName]) {
        if !self.fills() {
            return;
        }
        let from: Vec<_> = kept.iter().map(|c| c.hash).collect();
        let mut sources = filler::sources(self.checks, &from, items, items).by;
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
    use crate::bombchu_bags;
    use crate::checks::chest;
    use crate::dungeon::Dungeon;
    use crate::holders::{pickups, roster};
    use crate::settings::{
        Bombchus, BossKeys, DungeonKeys, FortressKeys, GerudoFortress, KeyMode, KeyRings,
        SilverMode, SilverRupees, Words,
    };
    use crate::silver::{self, PER_PUZZLE, PUZZLES};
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
        checks.extend((13..20).map(|n| chest(n, &ItemName::of("Item_A"))));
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
        let letters = |d: &Deal| d.items.iter().filter(|i| *i == item::BOTTLE_LETTER).count();
        let rupees = |d: &Deal| d.items.iter().filter(|i| *i == bottles::COW).count();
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

    /// Archipelago's world trades the rupees `junk` names, so one the deal
    /// makes after its own trade isn't there.
    #[test]
    fn a_cow_s_rupee_comes_too_late_for_an_added_item() {
        needs_names!();
        let mut checks = bottle_checks();
        checks.push(chest(20, item::T_BOX_RUPEE_RED));
        let none = Fixed::new();
        let dealt = deal(&checks, &none, &game(false, &[])).unwrap();
        assert!(dealt.items.contains(bottles::COW));
        assert_eq!(dealt.junk, [*item::T_BOX_RUPEE_RED]);
    }

    /// Archipelago's world trades by the rupees' sources, so a slot an
    /// added item took keeps what filled its rupee.
    #[test]
    fn a_traded_slot_keeps_its_rupee_s_source() {
        needs_names!();
        let fish = ItemCheck {
            filler: Some(Filler::Fish),
            ..chest(1, pool::JUNK[1])
        };
        let checks = [fish, chest(2, pool::JUNK[1]), chest(3, keys::SMALL)];
        let none = Fixed::new();
        let on = NewGame {
            keys: DungeonKeys::Start,
            on: Words::of([Setting::ShuffleMagicMeter]),
            ..NewGame::default()
        };
        let dealt = deal(&checks, &none, &on).unwrap();
        assert_eq!(dealt.traded.len(), 1);
        assert_eq!(dealt.items[0], dealt.added[0]);
        let want = [Some(Filler::Fish), None, Some(Filler::Keys)];
        assert_eq!(dealt.filled.by, want);
    }

    /// A copy plando sets at a key chest takes that chest's Red Rupee,
    /// its own place in the pool, and no other item's.
    #[test]
    fn a_placed_key_copy_takes_a_red_rupee_and_no_other_item() {
        needs_names!();
        let new_game = NewGame {
            keys: DungeonKeys::Anywhere,
            key_rings: KeyRings::On,
            ..NewGame::default()
        };
        let copies: Vec<_> = keys::dealt(&KeyModes::of(&new_game)).collect();
        let other = ItemName::of("Item_A");
        let key = copies.iter().map(|_| *keys::SMALL);
        let checks: Vec<_> = (key.chain([other]).enumerate())
            .map(|(n, i)| chest(n as u64, &i))
            .collect();
        let fixed: Fixed = (copies.iter().enumerate())
            .map(|(n, copy)| (n as u64, copy.to_string()))
            .collect();
        let dealt = deal(&checks, &fixed, &new_game).unwrap();
        assert_eq!(dealt.items, [other]);
    }

    /// A spare small key takes a junk item's place. A copy plando sets
    /// stands for one a key chest brought before it stands for the spare.
    #[test]
    fn a_spare_key_joins_the_pool_past_the_copies_plando_set() {
        needs_names!();
        let new_game = NewGame {
            keys: DungeonKeys::Anywhere,
            on: Words::of([Setting::SpareSmallKeys]),
            ..NewGame::default()
        };
        let modes = KeyModes::of(&new_game);
        let copies: Vec<_> = keys::dealt(&modes).collect();
        let spares = modes.spares();
        assert_eq!(spares.len(), 2);
        let key = copies.iter().map(|_| *keys::SMALL);
        let junk = spares.iter().map(|_| *pool::JUNK[0]);
        let checks: Vec<_> = (key.chain(junk).enumerate())
            .map(|(n, i)| chest(n as u64, &i))
            .collect();
        let (water, pool) = (spares[0], modes.pool(Dungeon::WaterTemple) as usize);
        let held = |d: &Deal| d.items.iter().filter(|i| **i == water).count();
        let dealt = deal(&checks, &Fixed::new(), &new_game).unwrap();
        assert_eq!(held(&dealt), pool);
        assert_eq!(dealt.items.len(), copies.len() + spares.len());
        // One set by hand: the pool deals the rest, the spare with them.
        let fixed: Fixed = [(0, water.to_string())].into_iter().collect();
        assert_eq!(held(&deal(&checks, &fixed, &new_game).unwrap()), pool - 1);
        // All of them set by hand: none is left to add.
        let fixed: Fixed = (0..pool).map(|n| (n as u64, water.to_string())).collect();
        assert_eq!(held(&deal(&checks, &fixed, &new_game).unwrap()), 0);
    }

    /// A spare key a check holds takes the junk it would have taken in the
    /// pool, the last of a dungeon's copies set there: that check's own
    /// item stays to be dealt.
    #[test]
    fn a_placed_spare_key_takes_junk_and_leaves_the_check_its_item() {
        needs_names!();
        let new_game = NewGame {
            keys: DungeonKeys::Anywhere,
            on: Words::of([Setting::SpareSmallKeys]),
            ..NewGame::default()
        };
        let modes = KeyModes::of(&new_game);
        let (copies, spares) = (keys::dealt(&modes).count(), modes.spares());
        let other = ItemName::of("Item_A");
        let key = (0..copies).map(|_| *keys::SMALL);
        let junk = spares.iter().map(|_| *pool::JUNK[0]);
        let checks: Vec<_> = (key.chain(junk).chain([other]).enumerate())
            .map(|(n, i)| chest(n as u64, &i))
            .collect();
        // Every copy of the Water Temple's set by hand, the last where
        // the other item lies.
        let (water, last) = (spares[0], checks.len() as u64 - 1);
        let at = (1..modes.pool(Dungeon::WaterTemple) as u64).chain([last]);
        let fixed: Fixed = at.map(|n| (n, water.to_string())).collect();
        let dealt = deal(&checks, &fixed, &new_game).unwrap();
        assert!(dealt.items.contains(&other), "{:?}", dealt.items);
        assert!(!dealt.items.contains(pool::JUNK[0]), "{:?}", dealt.items);
        assert_eq!(dealt.items.len(), checks.len() - fixed.len());
    }

    /// So does any item a setting adds: a Magic Meter plando sets takes
    /// the rupee, and the item of the check it lies at is dealt. A rupee
    /// plando names is that placement's, so the meter takes another. With
    /// no junk the meter is refused like one the pool deals, unless every
    /// check is placed and nothing is left to deal.
    #[test]
    fn a_placed_added_item_takes_junk() {
        needs_names!();
        let (a, b) = (ItemName::of("Item_A"), ItemName::of("Item_B"));
        let on = NewGame {
            keys: DungeonKeys::Start,
            on: Words::of([Setting::ShuffleMagicMeter]),
            ..NewGame::default()
        };
        let [meter] = pool::added(&on)[..] else {
            panic!("one added item");
        };
        let sorted = |mut items: Vec<ItemName>| {
            items.sort_unstable();
            items
        };
        let dealt = |checks: &[ItemCheck], fixed: &[(u64, &ItemName)]| {
            let fixed: Fixed = fixed.iter().map(|(n, i)| (*n, i.to_string())).collect();
            deal(checks, &fixed, &on).map(|d| sorted(d.items))
        };
        let (blue, green) = (pool::JUNK[1], pool::JUNK[0]);
        let checks = [chest(1, blue), chest(2, &a)];
        assert_eq!(dealt(&checks, &[(2, &meter)]).unwrap(), vec![a]);
        let checks = [chest(1, blue), chest(2, &a), chest(3, green), chest(4, &b)];
        let named = dealt(&checks, &[(1, &meter), (2, green)]).unwrap();
        assert_eq!(named, sorted(vec![a, b]));
        let checks = [chest(1, &a), chest(2, &b)];
        let refused = dealt(&checks, &[(1, &meter)]).unwrap_err();
        let refused = format!("{refused:#}");
        assert!(refused.ends_with(keys::NEEDS_ROOM), "{refused}");
        assert!(dealt(&checks, &[(1, &meter), (2, &b)]).unwrap().is_empty());
    }

    #[test]
    fn added_items_leave_the_red_rupees_the_keys_take() {
        needs_names!();
        let new_game = NewGame {
            keys: DungeonKeys::Anywhere,
            key_rings: KeyRings::On,
            boss_keys: BossKeys::Anywhere,
            on: Words::of([Setting::ShuffleBossSouls]),
            ..NewGame::default()
        };
        let copies: Vec<_> = keys::dealt(&KeyModes::of(&new_game)).collect();
        let souls = pool::added(&new_game);
        // A key chest for each copy, and a purple rupee for each soul.
        let key = copies.iter().map(|_| *keys::SMALL);
        let purple = souls.iter().map(|_| *item::T_BOX_RUPEE_PURPLE);
        let checks: Vec<_> = (key.chain(purple).enumerate())
            .map(|(n, i)| chest(n as u64, &i))
            .collect();
        let none = Fixed::new();
        let mut items = deal(&checks, &none, &new_game).unwrap().items;
        let mut want = [copies, souls].concat();
        items.sort();
        want.sort();
        assert_eq!(items, want);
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
        let checks = [
            chest(1, item::BOTTLE_LETTER),
            chest(2, &ItemName::of("Item_A")),
        ];
        let none = Fixed::new();
        let count = |d: &Deal, i: &ItemName| d.items.iter().filter(|x| *x == i).count();
        let dealt = deal(&checks, &none, &game(false, &[])).unwrap();
        assert_eq!(count(&dealt, item::BOTTLE_LETTER), 1);
        let moved = NewGame {
            on: Words::of([Setting::KingZoraMoved]),
            ..game(false, &[])
        };
        let dealt = deal(&checks, &none, &moved).unwrap();
        assert_eq!(count(&dealt, item::BOTTLE_LETTER), 0);
        let normal = |i: &ItemName| bottles::CONTENTS.contains(&i);
        assert_eq!(dealt.items.iter().filter(|i| normal(i)).count(), 1);
    }

    /// The checks `new_game` leaves free in the game itself, and the pool
    /// dealt to them. None without a dump.
    fn dealt(new_game: &NewGame) -> Option<(Vec<ItemCheck>, Vec<ItemName>)> {
        let romfs = crate::game::dev_dump()?;
        let checks = roster::dealt(&romfs, new_game).unwrap();
        let fixed = Fixed::new();
        let deal = deal(&checks, &fixed, new_game).unwrap();
        Some((deal.free.into_iter().cloned().collect(), deal.items))
    }

    fn count(items: &[ItemName], item: &ItemName) -> usize {
        items.iter().filter(|i| *i == item).count()
    }

    /// The 37 small and 6 boss key chests, and the 2 loose keys.
    #[test]
    fn moved_keys_open_every_key_chest_and_leave_no_key_the_game_counts() {
        let keys = |keys, key_rings, boss_keys| {
            let new_game = NewGame {
                keys,
                key_rings,
                boss_keys,
                ..NewGame::default()
            };
            let (checks, items) = dealt(&new_game)?;
            let held = checks.iter().filter(|c| keys::is_key(&c.item)).count();
            Some((held, items.iter().filter(|i| keys::is_key(i)).count()))
        };
        let Some(start) = keys(DungeonKeys::Start, KeyRings::Off, BossKeys::Start) else {
            return;
        };
        assert_eq!(start, (45, 0));
        let mixed = keys(DungeonKeys::Anywhere, KeyRings::Random, BossKeys::Anywhere);
        assert_eq!(mixed, Some((45, 0)));
        let vanilla = keys(DungeonKeys::Vanilla, KeyRings::Off, BossKeys::Vanilla);
        assert_eq!(vanilla, Some((0, 0)));
    }

    #[test]
    fn a_mixed_seed_deals_one_ring_or_every_key_by_dungeon() {
        let new_game = NewGame {
            keys: DungeonKeys::Anywhere,
            key_rings: KeyRings::Random,
            boss_keys: BossKeys::Anywhere,
            seed: 7,
            ..NewGame::default()
        };
        let Some((_, items)) = dealt(&new_game) else {
            return;
        };
        let modes = KeyModes::of(&new_game);
        let rings = modes.rings().len();
        assert!(rings > 0 && rings < keys::DUNGEONS.len());
        for d in keys::DUNGEONS {
            let want = match modes.mode(d) {
                KeyMode::Rings => 1,
                KeyMode::Singles => d.keys() as usize,
            };
            assert_eq!(count(&items, &keys::ring(d)), want, "{d}");
            let boss = usize::from(d.boss_key());
            assert_eq!(count(&items, &keys::boss_copy(d)), boss, "{d}");
        }
    }

    /// On Keyrings: the boss key chests are still checks, and a temple with
    /// a ring deals no boss key of its own.
    #[test]
    fn a_boss_key_on_its_ring_leaves_its_chest_a_check_and_the_pool_a_rupee() {
        for key_rings in [KeyRings::On, KeyRings::Random] {
            let deal = |boss_keys| {
                let new_game = NewGame {
                    keys: DungeonKeys::Anywhere,
                    key_rings,
                    boss_keys,
                    seed: 7,
                    ..NewGame::default()
                };
                let modes = KeyModes::of(&new_game);
                dealt(&new_game).map(|(checks, items)| (checks.len(), items, modes))
            };
            let (Some((checks, items, modes)), Some((shuffled, all, _))) =
                (deal(BossKeys::Rings), deal(BossKeys::Anywhere))
            else {
                return;
            };
            assert_eq!((checks, items.len()), (shuffled, all.len()));
            let dungeons = keys::DUNGEONS.into_iter();
            let rings = dungeons.filter(|d| modes.boss_on_ring(*d)).count();
            assert!(rings > 0);
            let rupees = |i: &[ItemName]| count(i, keys::INSTEAD);
            assert_eq!(rupees(&items), rupees(&all) + rings);
            for d in keys::DUNGEONS.into_iter().filter(|d| d.boss_key()) {
                let own = usize::from(!modes.boss_on_ring(d));
                assert_eq!(count(&items, &keys::boss_copy(d)), own, "{d}");
            }
        }
    }

    /// A freed cell takes its thief and her key out of the pool
    /// (maintainer, 2026-11-27). A ring opens every cell.
    #[test]
    fn the_fortress_deals_a_thief_and_a_key_for_each_jailed_cell() {
        for (mode, keys, thieves, copies) in [
            (GerudoFortress::Normal, FortressKeys::Singles, 4, 4),
            (GerudoFortress::Normal, FortressKeys::Rings, 4, 1),
            (GerudoFortress::Normal, FortressKeys::Start, 4, 0),
            (GerudoFortress::Fast, FortressKeys::Singles, 1, 1),
            (GerudoFortress::Freed, FortressKeys::Singles, 0, 0),
        ] {
            let new_game = NewGame {
                gerudo_fortress: mode,
                fortress_keys: keys,
                ..NewGame::default()
            };
            let Some((checks, items)) = dealt(&new_game) else {
                return;
            };
            let held = checks.iter().filter(|c| c.holder == pickups::THIEF);
            let got = (held.count(), count(&items, &keys::fortress()));
            assert_eq!(got, (thieves, copies), "{mode:?} {keys:?}");
        }
    }

    #[test]
    fn every_map_and_compass_is_dealt_as_a_copy_or_held() {
        for pick in [MapsCompasses::Start, MapsCompasses::Anywhere] {
            let new_game = NewGame {
                maps: pick,
                ..NewGame::default()
            };
            let Some((_, items)) = dealt(&new_game) else {
                return;
            };
            let copies = items.iter().filter(|i| map_copies::is_copy(i)).count();
            assert_eq!(copies, usize::from(pick.dealt()) * 20, "{pick:?}");
            let own = crate::narrowing::MAPS_COMPASSES;
            assert!(!items.iter().any(|i| own.contains(&i)), "{pick:?}");
        }
    }

    /// Pouches leave 68 of their spots Red Rupees.
    #[test]
    fn silver_rupees_deal_five_or_one_pouch_a_puzzle() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spots = silver::spots(&romfs).unwrap();
        let of = |mode| {
            let new_game = NewGame {
                silver_rupees: mode,
                seed: 7,
                ..NewGame::default()
            };
            let (checks, items) = dealt(&new_game).unwrap();
            let open = |hash| checks.iter().any(|c| c.hash == hash);
            let modes = SilverModes::of(&new_game);
            let mut copies = vec![0; PUZZLES.len()];
            for (nn, pouch) in items.iter().filter_map(silver::copy_of) {
                assert_eq!(pouch, modes.mode(nn) == Some(SilverMode::Pouches));
                copies[nn - 1] += 1;
            }
            let open = spots.iter().filter(|s| open(s.2)).count();
            (open, copies, count(&items, keys::INSTEAD))
        };
        let each = |n: usize| vec![n; PUZZLES.len()];
        let (open, copies, red) = of(SilverRupees::Shuffled);
        assert_eq!((open, copies), (spots.len(), each(PER_PUZZLE)));
        let (open, copies, more) = of(SilverRupees::Pouches);
        assert_eq!((open, copies), (spots.len(), each(1)));
        assert_eq!(more, red + 68);
        let (open, copies, some) = of(SilverRupees::Mixed);
        let pouches = copies.iter().filter(|n| **n == 1).count();
        assert!(pouches > 0 && pouches < PUZZLES.len());
        assert!(copies.iter().all(|n| [1, PER_PUZZLE].contains(n)));
        assert_eq!((open, some), (spots.len(), red + 4 * pouches));
        let (open, copies, _) = of(SilverRupees::Vanilla);
        assert_eq!((open, copies), (0, each(0)));
    }

    #[test]
    fn every_bag_joins_the_pool_with_its_setting() {
        let new_game = NewGame {
            bombchus: Bombchus::Bag,
            on: Words::of([Setting::ShuffleNutBag, Setting::ShuffleStickBag]),
            ..NewGame::default()
        };
        let Some((_, items)) = dealt(&new_game) else {
            return;
        };
        let (_, none) = dealt(&NewGame::default()).unwrap();
        let nuts_and_sticks = [item::NUT_BAG_SMALL, item::STICK_BAG_SMALL];
        for bag in (bombchu_bags::BAGS.iter()).chain(&nuts_and_sticks) {
            let bag = ItemName::of(bag.get());
            assert_eq!((count(&items, &bag), count(&none, &bag)), (1, 0), "{bag}");
        }
    }
}
