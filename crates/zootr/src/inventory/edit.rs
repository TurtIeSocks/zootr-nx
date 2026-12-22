//! Changing what Link has from the grid: a click on a cell, as the save
//! edits it makes. A tier held keeps the ones below it, as the game does
//! (the Fairy and Time Ocarinas both stay in the pouch), except in an
//! egg's cell, where Link holds the egg or what hatches from it. A bag also names
//! itself as its group's cap, which is where the game reads the cap from.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::Inventory;
use crate::grid::{GRID, STAND_INS, Slot};
use crate::known::Name;
use crate::pouch::{Cap, Pouch, Texts};
use crate::savefile::Edit;
use crate::settings::NewGame;

/// What a click on a cell asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Intent {
    /// The next tier, wrapping to none after the last.
    Up,
    /// The tier before, wrapping from none to the last.
    Down,
    /// This many of a counted item, kept within its cap.
    Count(i32),
}

impl Inventory {
    /// Each cell's cap in [`Inventory::cells`]'s order: how many a counted
    /// cell can hold, `None` for the rest.
    pub fn caps(&self, pouch: &Pouch, save: &impl Texts) -> Vec<Option<i32>> {
        let grid = GRID
            .iter()
            .map(|s| s.count.and_then(|a| pouch.cap(a.get(), save)));
        grid.chain(self.dungeons.iter().map(|_| None)).collect()
    }

    /// The values each cell reads or a click on it writes, in
    /// [`Inventory::cells`]'s order: its pouch counts, their `IsGet`
    /// flags, and the cap a bag names.
    pub fn cell_hashes(&self, pouch: &Pouch) -> Vec<Vec<u32>> {
        let grid = GRID.iter().map(|s| {
            let stand_ins = STAND_INS
                .iter()
                .filter(|(t, _)| s.tiers.contains(t))
                .map(|(_, a)| a);
            let actors = || s.tiers.iter().chain(&s.count).chain(stand_ins.clone());
            let keys: Vec<u32> = actors().filter_map(|a| self.keys.get(a).copied()).collect();
            let flags = keys.iter().filter_map(|k| self.owned.get(k).copied());
            let caps = actors()
                .filter_map(|a| pouch.bag(a.get()))
                .map(|(group, _)| Pouch::expansion(group));
            let more: Vec<u32> = flags.chain(caps).collect();
            [keys, more].concat()
        });
        let dungeons = self.dungeons.iter().map(|k| k.key.into_iter().collect());
        (grid.chain(dungeons).enumerate())
            .map(|(at, hashes): (usize, Vec<u32>)| [hashes, self.follow_hashes(at)].concat())
            .collect()
    }

    /// The edits a click on cell `at`, in [`Inventory::cells`]'s order,
    /// makes to `save`, which the grid was last loaded from, with what
    /// they owe past the counts ([`Inventory::follows`]).
    pub fn edits(
        &self,
        pouch: &Pouch,
        save: &impl Texts,
        at: usize,
        intent: Intent,
    ) -> Result<Vec<Edit>> {
        let mut out = self.cell_edits(pouch, save, at, intent)?;
        out.extend(self.owning(&out, intent));
        out.extend(self.follows(at, &out));
        Ok(out)
    }

    /// The edits that leave a fresh save holding `held`, each grid actor at
    /// its count: the count or `IsGet` itself, the `IsGet` that owns a
    /// count, and each group's cap named after the biggest bag held.
    pub fn holding(&self, pouch: &Pouch, held: &[(&Name, i32)]) -> Result<Vec<Edit>> {
        let mut out = Vec::new();
        let mut bags: HashMap<&str, (&str, i32)> = HashMap::new();
        for &(actor, n) in held {
            let key = *self
                .keys
                .get(actor)
                .with_context(|| format!("{actor} isn't in the grid"))?;
            out.push(Edit::new(key, n.to_string()));
            if n <= 0 {
                continue;
            }
            if let Some(&flag) = self.owned.get(&key) {
                out.push(Edit::new(flag, "true"));
            }
            if let Some((group, cap)) = pouch.bag(actor.get()) {
                let biggest = bags.entry(group).or_insert(("", 0));
                if cap > biggest.1 {
                    *biggest = (actor.get(), cap);
                }
            }
        }
        let caps = bags
            .into_iter()
            .map(|(group, (bag, _))| Edit::new(Pouch::expansion(group), bag));
        out.extend(caps);
        Ok(out)
    }

    /// Every grid actor's count or `IsGet`, as the grid was last loaded.
    pub fn values(&self) -> HashMap<&'static Name, i32> {
        self.keys.keys().map(|&a| (a, self.value(a))).collect()
    }

    /// The `IsGet` flags kept with the pouch counts `edits` set: on for a
    /// count above none, off for a tier the click takes away. A count typed
    /// down to none leaves it on, as Link still owns an empty bomb bag.
    fn owning(&self, edits: &[Edit], intent: Intent) -> Vec<Edit> {
        let typed = matches!(intent, Intent::Count(_));
        (edits.iter())
            .filter_map(|e| {
                let flag = *self.owned.get(&e.hash)?;
                let held = e.value != "0";
                (held || !typed).then(|| Edit::new(flag, held.to_string()))
            })
            .collect()
    }

    fn cell_edits(
        &self,
        pouch: &Pouch,
        save: &impl Texts,
        at: usize,
        intent: Intent,
    ) -> Result<Vec<Edit>> {
        if let Some(slot) = GRID.get(at) {
            return self.slot_edits(pouch, save, slot, intent);
        }
        let kept = (self.dungeons.get(at - GRID.len())).context("no such cell")?;
        let key = kept.key.context("this dungeon has none")?;
        let now = self.values.get(&key).copied().unwrap_or(0);
        let next = match intent {
            Intent::Count(n) if kept.small => n.max(0),
            Intent::Count(_) => bail!("{} isn't counted", kept.label),
            _ => i32::from(now == 0),
        };
        Ok(vec![Edit::new(key, next.to_string())])
    }

    /// The tier `slot` is at: 0 for none.
    pub(super) fn tier(&self, slot: &Slot) -> usize {
        (slot.tiers.iter())
            .rposition(|a| self.value(a) > 0)
            .map_or(0, |i| i + 1)
    }

    fn slot_edits(
        &self,
        pouch: &Pouch,
        save: &impl Texts,
        slot: &Slot,
        intent: Intent,
    ) -> Result<Vec<Edit>> {
        let key = |a: &'static Name| self.keys[self.seat(a)];
        let n = slot.tiers.len();
        let from = |tier: usize| match intent {
            Intent::Down if pouch.floors(slot.tiers) => match tier {
                0 | 1 => n,
                t => t - 1,
            },
            Intent::Down => (tier + n) % (n + 1),
            _ if pouch.floors(slot.tiers) => tier % n + 1,
            _ => (tier + 1) % (n + 1),
        };
        let dealt = |i: usize| pouch.deals(slot.tiers[i].get());
        let next = match intent {
            Intent::Count(c) => {
                let actor = slot
                    .count
                    .with_context(|| format!("{} isn't counted", slot.label))?;
                let cap = pouch.cap(actor.get(), save).unwrap_or(i32::MAX);
                return Ok(vec![Edit::new(key(actor), c.clamp(0, cap).to_string())]);
            }
            // Past a tier the seed lacks, to none at the last.
            _ => {
                let mut next = from(self.tier(slot));
                while next > 0 && !dealt(next - 1) {
                    next = from(next);
                }
                next
            }
        };
        let held = |i: usize| match slot.exclusive {
            true => i + 1 == next,
            false => i < next,
        };
        let mut out: Vec<Edit> = (slot.tiers.iter().enumerate())
            .filter(|&(i, a)| held(i) != (self.value(a) > 0) && (dealt(i) || !held(i)))
            .map(|(i, a)| Edit::new(key(a), if held(i) { "1" } else { "0" }))
            .collect();

        // The highest bag held names the group's cap, and a count past the
        // new cap comes down to it.
        let bags = slot
            .tiers
            .iter()
            .enumerate()
            .map(|(i, &a)| (i, self.seat(a)))
            .filter_map(|(i, a)| Some((i, a, pouch.bag(a.get())?)));
        let mut groups: HashMap<&str, (&str, i32)> = HashMap::new();
        for (i, a, (group, cap)) in bags {
            let entry = groups.entry(group).or_insert(("", 0));
            if held(i) {
                *entry = (a.get(), cap);
            }
        }
        for (&group, &(bag, cap)) in &groups {
            if Pouch::bag_in(save, group).as_deref() != Some(bag) {
                out.push(Edit::new(Pouch::expansion(group), bag));
            }
            let capped = |a: &&Name| pouch.cap_from(a.get()) == Some(&Cap::Bag(group.into()));
            if let Some(actor) = slot.count.filter(capped)
                && self.value(actor) > cap
            {
                out.push(Edit::new(key(actor), cap.to_string()));
            }
        }

        // Taking ammo from none fills it, as finding it does. A count that
        // is the item itself, like a Gold Skulltula's, isn't ammo.
        if self.tier(slot) == 0
            && next > 0
            && let Some(actor) = slot.count
            && !slot.tiers.contains(&actor)
            && self.value(actor) == 0
        {
            out.extend(self.fill(pouch, save, actor, &groups));
        }
        Ok(out)
    }

    /// `actor` filled to its cap, with `held` the bag this click leaves
    /// each group at. With no bag, Link gets the group's smallest, as the
    /// Slingshot brings a Bullet Bag.
    fn fill(
        &self,
        pouch: &Pouch,
        save: &impl Texts,
        actor: &Name,
        held: &HashMap<&str, (&str, i32)>,
    ) -> Vec<Edit> {
        let count = |n: i32| Edit::new(self.keys[actor], n.to_string());
        let group = match pouch.cap_from(actor.get()) {
            Some(Cap::Fixed(n)) => return vec![count(*n)],
            Some(Cap::Bag(group)) => group.as_str(),
            None => return Vec::new(),
        };
        let now = (held.get(group).map(|b| b.1)).unwrap_or_else(|| pouch.group_cap(group, save));
        if now > 0 {
            return vec![count(now)];
        }
        let Some((bag, cap)) = pouch.smallest(group) else {
            return Vec::new();
        };
        let has = (self.keys.iter()).find(|(a, _)| a.get() == bag);
        let mut out: Vec<Edit> = has.map(|(_, &k)| Edit::new(k, "1")).into_iter().collect();
        out.push(Edit::new(Pouch::expansion(group), bag));
        out.push(count(cap));
        out
    }
}

/// `pouch` as a seed with `new_game` writes it: what its Bombchus and
/// starter bag settings change.
pub fn seeded(mut pouch: Pouch, new_game: &NewGame) -> Pouch {
    crate::bombchus::seed(&mut pouch, new_game.bombchus);
    crate::starter_bags::seed(&mut pouch, new_game);
    pouch
}

#[cfg(test)]
mod tests {
    use super::super::tests::{cell_at, inventory};
    use ounce_formats::{Save, murmur3};

    use super::*;
    use crate::gamedata::got_flag;
    use crate::known::item;
    use crate::pouch::fake as pouch;
    use crate::settings::{Bombchus, Settings};
    use crate::starting::Start;
    use crate::vocab::Item;

    /// A save holding `scalars` and, as a String64, `bomb_bag` as the bomb
    /// group's bag.
    fn save_of(scalars: &[(&Name, u32)], bomb_bag: &str) -> Save {
        let mut pairs = vec![(0, 2)];
        pairs.extend(scalars.iter().map(|&(a, v)| (murmur3(a.as_bytes()), v)));
        pairs.push((0, 16));
        pairs.push((Pouch::expansion("FakeBomb"), 0));
        let mut b = Save::fixture(&pairs);
        let at = b.len() as u32;
        let pair = b.len() - 4;
        b[pair..].copy_from_slice(&at.to_le_bytes());
        let mut text = bomb_bag.as_bytes().to_vec();
        text.resize(64, 0);
        b.extend(text);
        Save::parse(b).unwrap()
    }

    /// Each edit as `(hash, value)`.
    fn pairs(edits: Vec<Edit>) -> Vec<(u32, String)> {
        edits.into_iter().map(|e| (e.hash, e.value)).collect()
    }

    fn h(a: &Name) -> u32 {
        murmur3(a.as_bytes())
    }

    #[test]
    fn up_holds_the_next_tier_and_keeps_the_ones_below() {
        needs_names!();
        let save = save_of(&[(item::HOOKSHOT, 1)], "");
        let mut inv = inventory();
        inv.load(crate::savefile::in_save(&save));
        let hookshot = cell_at(&inv.cells(), "Hookshot");
        let up = inv.edits(&pouch(), &save, hookshot, Intent::Up).unwrap();
        assert_eq!(pairs(up), [(h(item::LONGSHOT), "1".into())]);
        let down = inv.edits(&pouch(), &save, hookshot, Intent::Down).unwrap();
        assert_eq!(pairs(down), [(h(item::HOOKSHOT), "0".into())]);
    }

    #[test]
    fn up_from_the_last_tier_wraps_to_none() {
        needs_names!();
        let save = save_of(&[(item::HOOKSHOT, 1), (item::LONGSHOT, 1)], "");
        let mut inv = inventory();
        inv.load(crate::savefile::in_save(&save));
        let up = inv.edits(
            &pouch(),
            &save,
            cell_at(&inv.cells(), "Hookshot"),
            Intent::Up,
        );
        assert_eq!(
            pairs(up.unwrap()),
            [
                (h(item::HOOKSHOT), "0".into()),
                (h(item::LONGSHOT), "0".into())
            ]
        );
    }

    #[test]
    fn an_egg_s_cell_holds_the_egg_or_its_hatch_alone() {
        needs_names!();
        let save = save_of(&[(item::POCKET_EGG, 1)], "");
        let mut inv = inventory();
        inv.load(crate::savefile::in_save(&save));
        let egg = cell_at(&inv.cells(), "Pocket Egg");
        let up = inv.edits(&pouch(), &save, egg, Intent::Up).unwrap();
        assert_eq!(
            pairs(up),
            [
                (h(item::POCKET_EGG), "0".into()),
                (h(item::POCKET_CUCCO), "1".into())
            ]
        );
        let down = inv.edits(&pouch(), &save, egg, Intent::Down).unwrap();
        assert_eq!(pairs(down), [(h(item::POCKET_EGG), "0".into())]);
    }

    #[test]
    fn a_running_games_bag_names_read_as_a_saves_do() {
        needs_names!();
        let held = [
            (item::BOMB_BAG_SMALL, 1),
            (item::BOMB_BAG_MEDIUM, 1),
            (item::BOMB, 30),
        ];
        let save = save_of(&held, item::BOMB_BAG_MEDIUM.get());
        let live = HashMap::from([(
            Pouch::expansion("FakeBomb"),
            item::BOMB_BAG_MEDIUM.to_string(),
        )]);
        let mut inv = inventory();
        inv.load(crate::savefile::in_save(&save));
        let bombs = cell_at(&inv.cells(), "Bombs");
        assert_eq!(inv.caps(&pouch(), &live), inv.caps(&pouch(), &save));
        for intent in [Intent::Up, Intent::Down, Intent::Count(99)] {
            assert_eq!(
                pairs(inv.edits(&pouch(), &live, bombs, intent).unwrap()),
                pairs(inv.edits(&pouch(), &save, bombs, intent).unwrap()),
            );
        }
    }

    #[test]
    fn a_smaller_bag_names_itself_and_brings_the_count_down() {
        needs_names!();
        let held = [
            (item::BOMB_BAG_SMALL, 1),
            (item::BOMB_BAG_MEDIUM, 1),
            (item::BOMB, 30),
        ];
        let save = save_of(&held, item::BOMB_BAG_MEDIUM.get());
        let mut inv = inventory();
        inv.load(crate::savefile::in_save(&save));
        let bombs = cell_at(&inv.cells(), "Bombs");
        assert_eq!(inv.caps(&pouch(), &save)[bombs], Some(30));
        let down = inv.edits(&pouch(), &save, bombs, Intent::Down).unwrap();
        assert_eq!(
            pairs(down),
            [
                (h(item::BOMB_BAG_MEDIUM), "0".into()),
                (
                    Pouch::expansion("FakeBomb"),
                    item::BOMB_BAG_SMALL.to_string()
                ),
                (h(item::BOMB), "20".into()),
            ]
        );
        let none = inv.edits(&pouch(), &save, bombs, Intent::Up).unwrap();
        assert!(pairs(none).contains(&(
            Pouch::expansion("FakeBomb"),
            item::BOMB_BAG_LARGE.to_string()
        )));
    }

    #[test]
    fn ammo_from_none_comes_full() {
        needs_names!();
        let save = save_of(&[], "");
        let mut inv = inventory();
        inv.load(crate::savefile::in_save(&save));
        let cells = inv.cells();
        let up = |label| {
            pairs(
                inv.edits(&pouch(), &save, cell_at(&cells, label), Intent::Up)
                    .unwrap(),
            )
        };
        let bombs = up("Bombs");
        assert!(bombs.contains(&(h(item::BOMB_BAG_SMALL), "1".into())));
        assert!(bombs.contains(&(h(item::BOMB), "20".into())));
        // No Bullet Bag yet: the Slingshot brings the smallest.
        let sling = up("Slingshot");
        assert!(sling.contains(&(h(item::BULLET_BAG_SMALL), "1".into())));
        assert!(sling.contains(&(
            Pouch::expansion("FakeSeed"),
            item::BULLET_BAG_SMALL.to_string()
        )));
        assert!(sling.contains(&(h(item::DEKU_SEED), "30".into())));
    }

    #[test]
    fn ammo_already_held_keeps_its_count() {
        needs_names!();
        let save = save_of(&[(item::DEKU_SEED, 7)], "");
        let mut inv = inventory();
        inv.load(crate::savefile::in_save(&save));
        let sling = cell_at(&inv.cells(), "Slingshot");
        let up = pairs(inv.edits(&pouch(), &save, sling, Intent::Up).unwrap());
        assert!(!up.iter().any(|(k, _)| *k == h(item::DEKU_SEED)), "{up:?}");
    }

    #[test]
    fn a_pouch_count_keeps_its_flag() {
        needs_names!();
        const HOOK: u32 = 1;
        const BOMB: u32 = 2;
        let at = |inv: &Inventory, label| cell_at(&inv.cells(), label);
        let of = |save: &Save| {
            let mut inv = inventory();
            inv.owned = HashMap::from([(h(item::HOOKSHOT), HOOK), (h(item::BOMB), BOMB)]);
            inv.load(crate::savefile::in_save(save));
            inv
        };
        let none = save_of(&[], "");
        let inv = of(&none);
        let up = pairs(
            inv.edits(&pouch(), &none, at(&inv, "Hookshot"), Intent::Up)
                .unwrap(),
        );
        assert!(up.contains(&(HOOK, "true".into())), "{up:?}");

        let held = save_of(&[(item::HOOKSHOT, 1), (item::BOMB, 5)], "");
        let inv = of(&held);
        let down = pairs(
            inv.edits(&pouch(), &held, at(&inv, "Hookshot"), Intent::Down)
                .unwrap(),
        );
        assert!(down.contains(&(HOOK, "false".into())), "{down:?}");
        let typed = inv.edits(&pouch(), &held, at(&inv, "Bombs"), Intent::Count(0));
        assert_eq!(pairs(typed.unwrap()), [(h(item::BOMB), "0".into())]);
    }

    #[test]
    fn a_cell_owns_its_flags_and_its_bags_cap() {
        needs_names!();
        let mut inv = inventory();
        inv.owned = HashMap::from([(h(item::BOMB), 1)]);
        let cells = inv.cells();
        let hashes = inv.cell_hashes(&pouch());
        let bombs = &hashes[cell_at(&cells, "Bombs")];
        for want in [h(item::BOMB), 1, Pouch::expansion("FakeBomb")] {
            assert!(bombs.contains(&want), "{want:08x} in {bombs:?}");
        }
    }

    #[test]
    fn a_count_stays_within_its_cap() {
        needs_names!();
        let save = save_of(&[(item::BOMB_BAG_SMALL, 1)], item::BOMB_BAG_SMALL.get());
        let mut inv = inventory();
        inv.load(crate::savefile::in_save(&save));
        let cells = inv.cells();
        let at = |label| cell_at(&cells, label);
        let count = |at, n| pairs(inv.edits(&pouch(), &save, at, Intent::Count(n)).unwrap());
        assert_eq!(count(at("Bombs"), 99), [(h(item::BOMB), "20".into())]);
        assert_eq!(count(at("Bombs"), -3), [(h(item::BOMB), "0".into())]);
        assert_eq!(
            count(at("Gold Skulltulas"), 120),
            [(h(item::TOKEN_GOLD), "100".into())]
        );
        assert!(
            inv.edits(&pouch(), &save, at("Hookshot"), Intent::Count(1))
                .is_err()
        );
    }

    #[test]
    fn a_dungeon_cell_toggles_or_counts_its_keys() {
        needs_names!();
        let inv = crate::inventory::tests::inventory_of(&[(
            crate::known::flag::FOREST_TEMPLE,
            item::DUNGEON_MAP,
        )]);
        let save = save_of(&[], "");
        let cells = inv.cells();
        let map = cell_at(&cells, "Forest Temple Map");
        let keys = cell_at(&cells, "Forest Temple Small Keys");
        assert_eq!(
            pairs(inv.edits(&pouch(), &save, map, Intent::Up).unwrap())[0].1,
            "1"
        );
        assert!(inv.edits(&pouch(), &save, map, Intent::Count(2)).is_err());
        assert!(inv.edits(&pouch(), &save, keys, Intent::Up).is_err());
    }

    #[test]
    fn settling_fits_the_start_to_the_seed_s_bags() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Pouch::load(&romfs).unwrap();
        let settle = |new_game: NewGame, items: &[(Item, i32)]| {
            let mut s = Start::counted(items);
            let notes = s.settle(&seeded(table.clone(), &new_game));
            (s, notes)
        };
        let chus = |bombchus| NewGame {
            bombchus,
            ..Default::default()
        };
        let bags = || chus(Bombchus::Bag);
        // Unshuffled bags come with a randomizer's new game.
        let randomizer = NewGame {
            randomized: true,
            ..Default::default()
        };
        let (held, notes) = settle(randomizer, &[]);
        assert_eq!(
            held,
            Start::counted(&[(Item::NutBag, 1), (Item::StickBag, 1)])
        );
        assert!(notes.is_empty());
        // In a Vanilla+ one each comes with its first ammo.
        let (held, notes) = settle(NewGame::default(), &[]);
        assert!(held == Start::default() && notes.is_empty());
        let (held, notes) = settle(NewGame::default(), &[(Item::DekuNuts, 5)]);
        assert_eq!(
            held,
            Start::counted(&[(Item::DekuNuts, 5), (Item::NutBag, 1)])
        );
        assert!(notes.is_empty());
        // Free bombchus hold 40 with no bag, and no Bombchu Bag is dealt.
        let (held, notes) = settle(
            chus(Bombchus::Free),
            &[(Item::Bombchus, 50), (Item::BombchuBag, 1)],
        );
        assert_eq!(held.count(Item::Bombchus), 40);
        assert!(!held.holds(Item::BombchuBag));
        assert_eq!(notes, ["bombchu-bag: 1 -> 0", "bombchus: 50 -> 40"]);
        // With Bombchu Bags, none fit before the first, and the bag's size after.
        let (held, notes) = settle(bags(), &[(Item::Bombchus, 20)]);
        assert!(!held.holds(Item::Bombchus));
        assert_eq!(notes, ["bombchus: 20 -> 0"]);
        let (held, _) = settle(
            bags(),
            &[
                (Item::Bombchus, 40),
                (Item::BombchuBag, 1),
                (Item::BigBombchuBag, 1),
            ],
        );
        assert_eq!(held.count(Item::Bombchus), 30);
        // A shuffled bag doesn't come with the game: nuts need one.
        let shuffled = NewGame {
            shuffle_nut_bag: true,
            randomized: true,
            ..Default::default()
        };
        let (held, _) = settle(shuffled, &[(Item::DekuNuts, 20)]);
        assert!(!held.holds(Item::NutBag) && !held.holds(Item::DekuNuts));
        assert_eq!(held.count(Item::StickBag), 1);
    }

    #[test]
    fn a_settled_start_marks_the_ammo_its_new_bags_hold() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let randomizer = crate::settings::favorites::randomizer();
        let mut new_game = NewGame::from_settings(&randomizer, &[]).unwrap();
        let nuts = format!("{}=true", got_flag(crate::known::item::DEKU_NUT));
        assert!(!new_game.defaults.contains(&nuts));
        let pouch = seeded(Pouch::load(&romfs).unwrap(), &new_game);
        new_game.settle_start(&pouch);
        assert!(new_game.start.holds(Item::NutBag));
        assert!(new_game.defaults.contains(&nuts), "{:?}", new_game.defaults);
        // With every setting off, the first nut brings its bag.
        let mut vanilla = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        let pouch = seeded(Pouch::load(&romfs).unwrap(), &vanilla);
        vanilla.settle_start(&pouch);
        assert_eq!(vanilla.start, Default::default());
        assert!(!vanilla.defaults.contains(&nuts), "{:?}", vanilla.defaults);
    }
}
