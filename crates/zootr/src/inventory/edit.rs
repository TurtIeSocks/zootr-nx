//! Changing what Link has from the grid: a click on a cell, as the save
//! edits it makes. A tier held keeps the ones below it, as the game does
//! (the Fairy and Time Ocarinas both stay in the pouch), except in an
//! egg's cell, where Link holds the egg or what hatches from it. A bag also names
//! itself as its group's cap, which is where the game reads the cap from.

use std::borrow::Cow;
use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use ounce_formats::{BymlDoc, Save, murmur3};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::{GRID, Inventory, STAND_INS, Slot};
use crate::known::{Name, actor, field};
use crate::rsdb::ROW_ID;
use crate::savefile::Edit;
use crate::settings::NewGame;
use crate::standins::POUCH_ACTOR_INFO;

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

/// Where the grid reads a String64 by hash: the bag each group's cap
/// comes from. A save holds them, and so does a running game, read into a
/// map.
pub trait Texts {
    fn text(&self, hash: u32) -> Option<Cow<'_, str>>;
}

impl Texts for Save {
    fn text(&self, hash: u32) -> Option<Cow<'_, str>> {
        let text = self.element(self.get(hash)?, 0)?;
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        std::str::from_utf8(&text[..end]).ok().map(Cow::Borrowed)
    }
}

impl Texts for HashMap<u32, String> {
    fn text(&self, hash: u32) -> Option<Cow<'_, str>> {
        self.get(&hash).map(|t| Cow::Borrowed(t.as_str()))
    }
}

/// The heart pieces the game hides.
const HEART_PIECES: i32 = 36;

/// Where a counted item's cap comes from.
#[derive(Clone, Debug, PartialEq)]
enum Cap {
    Fixed(i32),
    /// The bag the save names for this group.
    Bag(String),
}

/// What the pouch table says about counts: each bag's group and the cap it
/// gives, where each counted item's cap comes from, and the groups whose
/// first ammo brings their smallest bag (`IsAbleToGetBagIfGet`), by group,
/// whether a new game waits for that first ammo, whether it lacks its
/// Kokiri Wallet, what else it holds, and what the seed lacks.
#[derive(Clone, Debug, Default)]
pub struct Pouch {
    bags: HashMap<String, (String, i32)>,
    caps: HashMap<String, Cap>,
    brings: HashMap<String, String>,
    waits: bool,
    no_wallet: bool,
    holds: Vec<&'static Name>,
    lacks: Vec<&'static Name>,
}

impl Pouch {
    pub fn load(romfs: &Romfs) -> Result<Self> {
        let doc = BymlDoc::parse(&romfs.read(POUCH_ACTOR_INFO)?)?;
        let mut pouch = Self::default();
        for row in doc.root.as_array()? {
            let row = row.as_map()?;
            let text = |key: &str| {
                row.get(key)
                    .and_then(|v| v.as_string().ok())
                    .map(|s| s.to_string())
            };
            let int = |key: &str| {
                row.get(key)
                    .and_then(|v| v.as_int::<i64>().ok())
                    .map(|n| n as i32)
            };
            let Some(id) = text(ROW_ID) else { continue };
            let group = text(field::MAX_NUM_GAME_DATA.get());
            let brings = row.get(&**field::IS_ABLE_TO_GET_BAG_IF_GET);
            if brings.and_then(|b| b.as_bool().ok()) == Some(true)
                && let (Some(group), Some(bag)) = (&group, text(field::SMALL_BAG_ACTOR.get()))
                && let Some(bag) = actor_of(&bag)
            {
                pouch.brings.insert(group.clone(), bag.to_owned());
            }
            match (
                group,
                int(field::AFTER_EXPANSION_MAX_NUM.get()),
                int(field::FIXED_MAX_NUM.get()),
            ) {
                (Some(group), Some(cap), _) => {
                    pouch.bags.insert(id, (group, cap));
                }
                (_, _, Some(cap)) => {
                    pouch.caps.insert(id, Cap::Fixed(cap));
                }
                (Some(group), None, None) => {
                    pouch.caps.insert(id, Cap::Bag(group));
                }
                _ => {}
            }
        }
        // The table gives heart pieces no cap, but the game hides 36.
        let piece = actor::OBJ_HEART_PIECE.to_string();
        pouch.caps.entry(piece).or_insert(Cap::Fixed(HEART_PIECES));
        Ok(pouch)
    }

    /// The table as a seed with `new_game` writes it: what its Bombchus and
    /// starter bag settings change.
    pub fn seeded(mut self, new_game: &NewGame) -> Self {
        crate::bombchus::seed(&mut self, new_game.bombchus);
        crate::starter_bags::seed(&mut self, new_game);
        self
    }

    /// Cap `actor` at `n`, whatever bag Link holds.
    pub(crate) fn fix(&mut self, actor: &str, n: i32) {
        self.caps.insert(actor.to_owned(), Cap::Fixed(n));
    }

    /// Cap `actor` by `group`, whose `bags` each give the cap of the bag
    /// they copy.
    pub(crate) fn bag_by(&mut self, actor: &str, group: &str, bags: &[(&str, &Name)]) {
        self.caps
            .insert(actor.to_owned(), Cap::Bag(group.to_owned()));
        for &(bag, like) in bags {
            let cap = self.bags.get(like.get()).map_or(0, |b| b.1);
            self.bags.insert(bag.to_owned(), (group.to_owned(), cap));
        }
    }

    /// `group`'s ammo stops bringing its smallest bag.
    pub(crate) fn keep_bag(&mut self, group: &str) {
        self.brings.remove(group);
    }

    /// A new game holds no bag its first ammo brings, as the game ships.
    pub(crate) fn wait_for_ammo(&mut self) {
        self.waits = true;
    }

    /// A new game holds no Kokiri Wallet: it's in the pool, as our copy,
    /// a wallet of the game's that holds what the Kokiri Wallet does.
    pub(crate) fn take_wallet(&mut self) {
        self.no_wallet = true;
        let small = crate::known::item::WALLET_SMALL.get();
        if let Some((group, _)) = self.bags.get(small).cloned() {
            let copy = (group, crate::starter_bags::WALLET_CAP);
            self.bags
                .insert(crate::starter_bags::WALLET_NAME.to_owned(), copy);
        }
    }

    /// A new game holds `actor`, an ability the seed doesn't shuffle.
    pub(crate) fn hold(&mut self, actor: &'static Name) {
        self.holds.push(actor);
    }

    /// The seed has no `actor`, an ability Link has without it.
    pub(crate) fn lack(&mut self, actor: &'static Name) {
        self.lacks.push(actor);
    }

    /// Whether a seed with this pouch has `actor`, an item of our own
    /// only some seeds add: the Bombchu Bags with their bags, our Kokiri
    /// Wallet with the game's in the pool, an ability's item unless the
    /// seed lacks it.
    pub fn deals(&self, actor: &str) -> bool {
        match actor {
            a if crate::bombchu_bags::BAGS.contains(&a) => self.bag_cap(a).is_some(),
            crate::starter_bags::WALLET_NAME => self.no_wallet,
            a => !self.lacks.iter().any(|l| l.get() == a),
        }
    }

    /// What every new game holds: the Kokiri Wallet unless it's in the
    /// pool, and the abilities the seed doesn't shuffle.
    pub fn new_game_holds(&self) -> Vec<&'static Name> {
        let wallet = (!self.no_wallet).then_some(crate::known::item::WALLET_SMALL);
        wallet
            .into_iter()
            .chain(self.holds.iter().copied())
            .collect()
    }

    /// Whether `tiers`' first is held by every new game, so its cell never
    /// goes to none.
    pub(crate) fn floors(&self, tiers: &[&Name]) -> bool {
        tiers
            .first()
            .is_some_and(|t| self.new_game_holds().contains(t))
    }

    /// The smallest bags a group's first ammo brings, which a new game
    /// starts holding: no pool deals them. None where it waits for the
    /// ammo.
    pub fn brought_bags(&self) -> impl Iterator<Item = &str> {
        let held = (!self.waits).then(|| self.brings.values());
        held.into_iter().flatten().map(String::as_str)
    }

    /// The smallest bag the first of counted `ammo` brings.
    pub fn bag_with(&self, ammo: &str) -> Option<&str> {
        let Cap::Bag(group) = self.caps.get(ammo)? else {
            return None;
        };
        self.brings.get(group).map(String::as_str)
    }

    /// The group whose cap `bag` gives, none for a bag the table lacks.
    pub fn group(&self, bag: &str) -> Option<&str> {
        self.bags.get(bag).map(|b| b.0.as_str())
    }

    /// The cap `bag` gives, none for a bag the table lacks: a seed without
    /// Bombchu Bags has none.
    pub fn bag_cap(&self, bag: &str) -> Option<i32> {
        self.bags.get(bag).map(|b| b.1)
    }

    /// How many of counted `actor` Link can hold with `held` among his
    /// bags: its fixed cap, else its group's biggest held bag's, else 0.
    /// `None` for an item nothing caps.
    pub fn room(&self, actor: &str, held: &[&str]) -> Option<i32> {
        match self.caps.get(actor)? {
            Cap::Fixed(n) => Some(*n),
            Cap::Bag(group) => Some(
                (held.iter())
                    .filter_map(|b| self.bags.get(*b))
                    .filter(|(g, _)| g == group)
                    .map(|b| b.1)
                    .max()
                    .unwrap_or(0),
            ),
        }
    }

    /// The save's String64 naming the bag a group's cap comes from.
    fn expansion(group: &str) -> u32 {
        murmur3(format!("CurrentExpansionActor_{group}").as_bytes())
    }

    /// The bag the save names for `group`, empty for none.
    fn bag_in<'a>(save: &'a impl Texts, group: &str) -> Option<Cow<'a, str>> {
        save.text(Self::expansion(group))
    }

    /// How many of `actor` the save lets Link hold, for a counted item.
    pub fn cap(&self, actor: &str, save: &impl Texts) -> Option<i32> {
        match self.caps.get(actor)? {
            Cap::Fixed(n) => Some(*n),
            Cap::Bag(group) => Some(self.group_cap(group, save)),
        }
    }

    /// The cap the bag `save` names for `group` gives: 0 with none.
    fn group_cap(&self, group: &str, save: &impl Texts) -> i32 {
        Self::bag_in(save, group)
            .and_then(|bag| self.bags.get(bag.as_ref()))
            .map_or(0, |b| b.1)
    }

    /// The cap of the group `bag` belongs to, as `save` stands: what the
    /// wallet allows, given any wallet.
    pub fn cap_of_bag(&self, bag: &str, save: &impl Texts) -> Option<i32> {
        let (group, _) = self.bags.get(bag)?;
        Some(self.group_cap(group, save))
    }

    /// What getting the bags in `held` fills `ammo` to: a bag bigger than
    /// its group's first fills it to its cap (live, 2026-11-19).
    pub fn filled(&self, ammo: &str, held: &[&str]) -> i32 {
        let Some(Cap::Bag(group)) = self.caps.get(ammo) else {
            return 0;
        };
        let caps = |bags: Vec<&(String, i32)>| -> Vec<i32> {
            (bags.into_iter())
                .filter(|(g, _)| g == group)
                .map(|b| b.1)
                .collect()
        };
        let first = caps(self.bags.values().collect()).into_iter().min();
        let held = caps(held.iter().filter_map(|b| self.bags.get(*b)).collect());
        (held.into_iter())
            .filter(|&c| Some(c) > first)
            .max()
            .unwrap_or(0)
    }

    /// A pouch table of `bags` (bag, group, cap) and `counted` (item,
    /// group), for tests.
    #[cfg(test)]
    pub(crate) fn of(bags: &[(&str, &str, i32)], counted: &[(&str, &str)]) -> Self {
        Self {
            bags: (bags.iter())
                .map(|(b, g, n)| (b.to_string(), (g.to_string(), *n)))
                .collect(),
            caps: (counted.iter())
                .map(|(a, g)| (a.to_string(), Cap::Bag(g.to_string())))
                .collect(),
            ..Self::default()
        }
    }
}

/// The actor a pouch row's actor path names.
fn actor_of(path: &str) -> Option<&str> {
    let file = path.rsplit('/').next()?;
    file.split('.').next()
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
                .filter_map(|a| pouch.bags.get(a.get()))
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
            if let Some((group, cap)) = pouch.bags.get(actor.get()) {
                let biggest = bags.entry(group).or_insert(("", 0));
                if *cap > biggest.1 {
                    *biggest = (actor.get(), *cap);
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
            .filter_map(|(i, a)| Some((i, a, pouch.bags.get(a.get())?)));
        let mut groups: HashMap<&str, (&str, i32)> = HashMap::new();
        for (i, a, (group, cap)) in bags {
            let entry = groups.entry(group).or_insert(("", 0));
            if held(i) {
                *entry = (a.get(), *cap);
            }
        }
        for (&group, &(bag, cap)) in &groups {
            if Pouch::bag_in(save, group).as_deref() != Some(bag) {
                out.push(Edit::new(Pouch::expansion(group), bag));
            }
            let capped = |a: &&Name| pouch.caps.get(a.get()) == Some(&Cap::Bag(group.into()));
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
        let group = match pouch.caps.get(actor.get()) {
            Some(Cap::Fixed(n)) => return vec![count(*n)],
            Some(Cap::Bag(group)) => group.as_str(),
            None => return Vec::new(),
        };
        let now = (held.get(group).map(|b| b.1)).unwrap_or_else(|| pouch.group_cap(group, save));
        if now > 0 {
            return vec![count(now)];
        }
        let smallest = (pouch.bags.iter())
            .filter(|(_, (g, _))| g == group)
            .min_by_key(|(_, (_, cap))| *cap);
        let Some((bag, &(_, cap))) = smallest else {
            return Vec::new();
        };
        let has = (self.keys.iter()).find(|(a, _)| a.get() == bag.as_str());
        let mut out: Vec<Edit> = has.map(|(_, &k)| Edit::new(k, "1")).into_iter().collect();
        out.push(Edit::new(Pouch::expansion(group), bag.as_str()));
        out.push(count(cap));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{cell_at, inventory};
    use super::*;
    use crate::known::item;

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

    fn pouch() -> Pouch {
        let bag = |a: &Name, cap| (a.to_string(), ("FakeBomb".to_string(), cap));
        let seed_bag = |a: &Name, cap| (a.to_string(), ("FakeSeed".to_string(), cap));
        Pouch {
            bags: [
                bag(item::BOMB_BAG_SMALL, 20),
                bag(item::BOMB_BAG_MEDIUM, 30),
                bag(item::BOMB_BAG_LARGE, 40),
                seed_bag(item::BULLET_BAG_SMALL, 30),
                seed_bag(item::BULLET_BAG_MEDIUM, 40),
            ]
            .into(),
            caps: [
                (item::BOMB.to_string(), Cap::Bag("FakeBomb".into())),
                (item::DEKU_SEED.to_string(), Cap::Bag("FakeSeed".into())),
                (item::TOKEN_GOLD.to_string(), Cap::Fixed(100)),
            ]
            .into(),
            ..Pouch::default()
        }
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
        inv.load(crate::inventory::in_save(&save));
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
        inv.load(crate::inventory::in_save(&save));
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
        inv.load(crate::inventory::in_save(&save));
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
        inv.load(crate::inventory::in_save(&save));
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
        inv.load(crate::inventory::in_save(&save));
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
        inv.load(crate::inventory::in_save(&save));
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
        inv.load(crate::inventory::in_save(&save));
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
            inv.load(crate::inventory::in_save(save));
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
        inv.load(crate::inventory::in_save(&save));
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
    fn the_games_pouch_table_gives_bags_and_fixed_caps() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pouch = Pouch::load(&romfs).unwrap();
        let bag = |a: &Name| pouch.bags.get(a.get()).map(|b| b.1);
        assert_eq!(
            [
                item::BOMB_BAG_SMALL,
                item::BOMB_BAG_MEDIUM,
                item::BOMB_BAG_LARGE
            ]
            .map(bag),
            [Some(20), Some(30), Some(40)]
        );
        assert_eq!(
            pouch.caps.get(item::TOKEN_GOLD.get()),
            Some(&Cap::Fixed(100))
        );
        assert_eq!(
            pouch.caps.get(item::SCRUB_BUSINESS_SEED.get()),
            Some(&Cap::Fixed(30))
        );
        let bomb_group = &pouch.bags[item::BOMB_BAG_SMALL.get()].0;
        assert_eq!(
            pouch.caps.get(item::BOMB.get()),
            Some(&Cap::Bag(bomb_group.clone()))
        );
        assert!(pouch.bags.contains_key(item::WALLET_LARGE.get()));
    }
}
