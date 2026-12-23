//! What Link's pouch holds of each counted item: the game's own table of
//! bags and caps, as a seed changes it.

use std::borrow::Cow;
use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{BymlDoc, Fields, Save, murmur3, paths};
use ounce_romfs::Romfs;

use crate::actors::POUCH_ACTOR_INFO;
use crate::ammo::BOMBCHU_BAGS;
use crate::known::{ItemName, field, item, ours};
use crate::prices::CAPS;
use crate::rsdb::ROW_ID;
use crate::starting::MAX_PIECES;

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

/// Where a counted item's cap comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Cap {
    Fixed(i32),
    /// The bag the save names for this group.
    Bag(String),
}

/// What the pouch table says about counts, and what a seed changes of it.
#[derive(Clone, Debug, Default)]
pub struct Pouch {
    /// Each bag's group and the cap it gives.
    bags: HashMap<ItemName, (String, i32)>,
    /// Where each counted item's cap comes from.
    caps: HashMap<ItemName, Cap>,
    /// The smallest bag of each group whose first ammo brings it
    /// (`IsAbleToGetBagIfGet`), by group.
    brings: HashMap<String, ItemName>,
    /// Whether a new game waits for that first ammo.
    waits: bool,
    /// Whether a new game lacks its Kokiri Wallet.
    no_wallet: bool,
    /// What else a new game holds.
    holds: Vec<&'static ItemName>,
    /// What the seed lacks.
    lacks: Vec<&'static ItemName>,
}

impl Pouch {
    pub fn load(romfs: &Romfs) -> Result<Self> {
        let doc = BymlDoc::parse(&romfs.read(POUCH_ACTOR_INFO)?)?;
        let mut pouch = Self::default();
        for row in doc.root.as_array()? {
            let row = row.as_map()?;
            let text = |key: &str| row.text(key).map(|s| s.to_string());
            let int = |key: &str| row.get(key).and_then(|v| v.as_int::<i32>().ok());
            let Some(id) = row.text(ROW_ID) else { continue };
            let item = ItemName::of(id);
            let group = text(field::MAX_NUM_GAME_DATA);
            if row.flag(field::IS_ABLE_TO_GET_BAG_IF_GET) == Some(true)
                && let (Some(group), Some(bag)) = (&group, text(field::SMALL_BAG_ACTOR))
            {
                (pouch.brings).insert(group.clone(), ItemName::of(paths::stem(&bag)));
            }
            match (
                group,
                int(field::AFTER_EXPANSION_MAX_NUM.get()),
                int(field::FIXED_MAX_NUM.get()),
            ) {
                (Some(group), Some(cap), _) => {
                    pouch.bags.insert(item, (group, cap));
                }
                (_, _, Some(cap)) => {
                    pouch.caps.insert(item, Cap::Fixed(cap));
                }
                (Some(group), None, None) => {
                    pouch.caps.insert(item, Cap::Bag(group));
                }
                _ => {}
            }
        }
        // The table gives heart pieces no cap, but the game hides 36.
        (pouch.caps.entry(*item::OBJ_HEART_PIECE)).or_insert(Cap::Fixed(MAX_PIECES));
        Ok(pouch)
    }

    /// Cap `item` at `n`, whatever bag Link holds.
    pub fn fix(&mut self, item: ItemName, n: i32) {
        self.caps.insert(item, Cap::Fixed(n));
    }

    /// Cap `item` by `group`, whose `bags` each give the cap of the bag
    /// they copy.
    pub fn bag_by(&mut self, item: ItemName, group: &str, bags: &[(ItemName, &ItemName)]) {
        self.caps.insert(item, Cap::Bag(group.to_owned()));
        for &(bag, like) in bags {
            let cap = self.bag_cap(like).unwrap_or(0);
            self.bags.insert(bag, (group.to_owned(), cap));
        }
    }

    /// `group`'s ammo stops bringing its smallest bag.
    pub fn keep_bag(&mut self, group: &str) {
        self.brings.remove(group);
    }

    /// A new game holds no bag its first ammo brings, as the game ships.
    pub fn wait_for_ammo(&mut self) {
        self.waits = true;
    }

    /// A new game holds no Kokiri Wallet: it's in the pool, as our copy,
    /// a wallet of the game's that holds what the Kokiri Wallet does.
    pub fn take_wallet(&mut self) {
        self.no_wallet = true;
        if let Some((group, _)) = self.bags.get(item::WALLET_SMALL).cloned() {
            let copy = (group, CAPS[0]);
            self.bags.insert(*ours::name::KOKIRI_WALLET, copy);
        }
    }

    /// A new game holds `actor`, an ability the seed doesn't shuffle.
    pub fn hold(&mut self, actor: &'static ItemName) {
        self.holds.push(actor);
    }

    /// The seed has no `actor`, an ability Link has without it.
    pub fn lack(&mut self, actor: &'static ItemName) {
        self.lacks.push(actor);
    }

    /// Whether a seed with this pouch has `item`, an item of our own
    /// only some seeds add: the Bombchu Bags with their bags, our Kokiri
    /// Wallet with the game's in the pool, an ability's item unless the
    /// seed lacks it.
    pub fn deals(&self, item: &ItemName) -> bool {
        match item {
            i if BOMBCHU_BAGS.contains(&i) => self.bag_cap(i).is_some(),
            i if i == ours::name::KOKIRI_WALLET => self.no_wallet,
            i => !self.lacks.contains(&i),
        }
    }

    /// What every new game holds: the Kokiri Wallet unless it's in the
    /// pool, and the abilities the seed doesn't shuffle.
    pub fn new_game_holds(&self) -> Vec<&'static ItemName> {
        let wallet = (!self.no_wallet).then_some(item::WALLET_SMALL);
        wallet
            .into_iter()
            .chain(self.holds.iter().copied())
            .collect()
    }

    /// Whether `tiers`' first is held by every new game, so its cell never
    /// goes to none.
    pub fn floors(&self, tiers: &[&ItemName]) -> bool {
        tiers
            .first()
            .is_some_and(|t| self.new_game_holds().contains(t))
    }

    /// The smallest bags a group's first ammo brings, which a new game
    /// starts holding: no pool deals them. None where it waits for the
    /// ammo.
    pub fn brought_bags(&self) -> impl Iterator<Item = &ItemName> {
        let held = (!self.waits).then(|| self.brings.values());
        held.into_iter().flatten()
    }

    /// The smallest bag the first of counted `ammo` brings.
    pub fn bag_with(&self, ammo: &ItemName) -> Option<&ItemName> {
        let Cap::Bag(group) = self.caps.get(ammo)? else {
            return None;
        };
        self.brings.get(group)
    }

    /// The group `bag` is in and the cap it gives, none for a bag the table
    /// lacks.
    pub fn bag(&self, bag: &ItemName) -> Option<(&str, i32)> {
        self.bags
            .get(bag)
            .map(|(group, cap)| (group.as_str(), *cap))
    }

    /// The smallest bag of `group`, and its cap.
    pub fn smallest(&self, group: &str) -> Option<(&ItemName, i32)> {
        (self.bags.iter())
            .filter(|(_, (g, _))| g == group)
            .min_by_key(|(_, (_, cap))| *cap)
            .map(|(bag, (_, cap))| (bag, *cap))
    }

    /// Where counted `item`'s cap comes from.
    pub fn cap_from(&self, item: &ItemName) -> Option<&Cap> {
        self.caps.get(item)
    }

    /// The group whose cap `bag` gives, none for a bag the table lacks.
    pub fn group(&self, bag: &ItemName) -> Option<&str> {
        self.bag(bag).map(|(group, _)| group)
    }

    /// The cap `bag` gives, none for a bag the table lacks: a seed without
    /// Bombchu Bags has none.
    pub fn bag_cap(&self, bag: &ItemName) -> Option<i32> {
        self.bag(bag).map(|(_, cap)| cap)
    }

    /// How many of counted `item` Link can hold with `held` among his
    /// bags: its fixed cap, else its group's biggest held bag's, else 0.
    /// `None` for an item nothing caps.
    pub fn room(&self, item: &ItemName, held: &[&ItemName]) -> Option<i32> {
        match self.caps.get(item)? {
            Cap::Fixed(n) => Some(*n),
            Cap::Bag(group) => {
                let bags = held.iter().filter_map(|b| self.bag(b));
                let caps = bags.filter(|(g, _)| g == group).map(|(_, cap)| cap);
                Some(caps.max().unwrap_or(0))
            }
        }
    }

    /// The name of the saved entry holding the bag a group's cap comes from.
    pub fn expansion_entry(group: &str) -> String {
        format!("CurrentExpansionActor_{group}")
    }

    /// [`Self::expansion_entry`]'s hash.
    pub fn expansion(group: &str) -> u32 {
        murmur3(Self::expansion_entry(group))
    }

    /// The bag the save names for `group`, if it names one.
    pub fn bag_in(save: &impl Texts, group: &str) -> Option<ItemName> {
        let bag = save.text(Self::expansion(group))?;
        (!bag.is_empty()).then(|| ItemName::of(&bag))
    }

    /// How many of `item` the save lets Link hold, for a counted item.
    pub fn cap(&self, item: &ItemName, save: &impl Texts) -> Option<i32> {
        match self.caps.get(item)? {
            Cap::Fixed(n) => Some(*n),
            Cap::Bag(group) => Some(self.group_cap(group, save)),
        }
    }

    /// The cap the bag `save` names for `group` gives: 0 with none.
    pub fn group_cap(&self, group: &str, save: &impl Texts) -> i32 {
        Self::bag_in(save, group)
            .and_then(|bag| self.bag_cap(&bag))
            .unwrap_or(0)
    }

    /// The cap of the group `bag` belongs to, as `save` stands: what the
    /// wallet allows, given any wallet.
    pub fn cap_of_bag(&self, bag: &ItemName, save: &impl Texts) -> Option<i32> {
        Some(self.group_cap(self.group(bag)?, save))
    }

    /// What getting the bags in `held` fills `ammo` to: a bag bigger than
    /// its group's first fills it to its cap (live, 2026-11-19).
    pub fn filled(&self, ammo: &ItemName, held: &[&ItemName]) -> i32 {
        let Some(Cap::Bag(group)) = self.caps.get(ammo) else {
            return 0;
        };
        let first = self.smallest(group).map_or(0, |(_, cap)| cap);
        (self.room(ammo, held))
            .filter(|&room| room > first)
            .unwrap_or(0)
    }

    /// A pouch table of `bags` (bag, group, cap) and `counted` (item,
    /// group), for tests.
    #[cfg(any(test, feature = "fixture"))]
    pub fn of(bags: &[(&ItemName, &str, i32)], counted: &[(&ItemName, &str)]) -> Self {
        Self {
            bags: (bags.iter())
                .map(|&(b, g, n)| (*b, (g.to_string(), n)))
                .collect(),
            caps: (counted.iter())
                .map(|&(i, g)| (*i, Cap::Bag(g.to_string())))
                .collect(),
            ..Self::default()
        }
    }
}

/// A made-up table: three bomb bags, two bullet bags and a fixed cap.
#[cfg(any(test, feature = "fixture"))]
pub fn fake() -> Pouch {
    let bag = |a: &ItemName, cap| (*a, ("FakeBomb".to_string(), cap));
    let seed_bag = |a: &ItemName, cap| (*a, ("FakeSeed".to_string(), cap));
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
            (*item::BOMB, Cap::Bag("FakeBomb".into())),
            (*item::DEKU_SEED, Cap::Bag("FakeSeed".into())),
            (*item::TOKEN_GOLD, Cap::Fixed(100)),
        ]
        .into(),
        ..Pouch::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_pouch_table_gives_bags_and_fixed_caps() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pouch = Pouch::load(&romfs).unwrap();
        let bag = |a: &ItemName| pouch.bag_cap(a);
        assert_eq!(
            [
                item::BOMB_BAG_SMALL,
                item::BOMB_BAG_MEDIUM,
                item::BOMB_BAG_LARGE
            ]
            .map(bag),
            [Some(20), Some(30), Some(40)]
        );
        let from = |a: &ItemName| pouch.cap_from(a);
        assert_eq!(from(item::TOKEN_GOLD), Some(&Cap::Fixed(100)));
        assert_eq!(from(item::SCRUB_BUSINESS_SEED), Some(&Cap::Fixed(30)));
        let bombs = pouch.group(item::BOMB_BAG_SMALL).unwrap();
        assert_eq!(from(item::BOMB), Some(&Cap::Bag(bombs.to_owned())));
        assert!(bag(item::WALLET_LARGE).is_some());
    }
}
