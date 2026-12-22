//! What Link's pouch holds of each counted item: the game's own table of
//! bags and caps, as a seed changes it.

use std::borrow::Cow;
use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{BymlDoc, Save, murmur3};
use ounce_romfs::Romfs;

use crate::actors::POUCH_ACTOR_INFO;
use crate::ammo::BOMBCHU_BAGS;
use crate::known::{Name, actor, field, item, ours};
use crate::prices::CAPS;
use crate::rsdb::ROW_ID;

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
pub enum Cap {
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
        let small = item::WALLET_SMALL.get();
        if let Some((group, _)) = self.bags.get(small).cloned() {
            let copy = (group, CAPS[0]);
            self.bags.insert(ours::KOKIRI_WALLET.to_owned(), copy);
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
            a if BOMBCHU_BAGS.contains(&a) => self.bag_cap(a).is_some(),
            ours::KOKIRI_WALLET => self.no_wallet,
            a => !self.lacks.iter().any(|l| l.get() == a),
        }
    }

    /// What every new game holds: the Kokiri Wallet unless it's in the
    /// pool, and the abilities the seed doesn't shuffle.
    pub fn new_game_holds(&self) -> Vec<&'static Name> {
        let wallet = (!self.no_wallet).then_some(item::WALLET_SMALL);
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

    /// The group `bag` is in and the cap it gives, none for a bag the table
    /// lacks.
    pub fn bag(&self, bag: &str) -> Option<(&str, i32)> {
        self.bags
            .get(bag)
            .map(|(group, cap)| (group.as_str(), *cap))
    }

    /// The smallest bag of `group`, and its cap.
    pub fn smallest(&self, group: &str) -> Option<(&str, i32)> {
        (self.bags.iter())
            .filter(|(_, (g, _))| g == group)
            .min_by_key(|(_, (_, cap))| *cap)
            .map(|(bag, (_, cap))| (bag.as_str(), *cap))
    }

    /// Where counted `actor`'s cap comes from.
    pub fn cap_from(&self, actor: &str) -> Option<&Cap> {
        self.caps.get(actor)
    }

    /// The group whose cap `bag` gives, none for a bag the table lacks.
    pub fn group(&self, bag: &str) -> Option<&str> {
        self.bag(bag).map(|(group, _)| group)
    }

    /// The cap `bag` gives, none for a bag the table lacks: a seed without
    /// Bombchu Bags has none.
    pub fn bag_cap(&self, bag: &str) -> Option<i32> {
        self.bag(bag).map(|(_, cap)| cap)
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
    pub fn expansion(group: &str) -> u32 {
        murmur3(format!("CurrentExpansionActor_{group}").as_bytes())
    }

    /// The bag the save names for `group`, empty for none.
    pub fn bag_in<'a>(save: &'a impl Texts, group: &str) -> Option<Cow<'a, str>> {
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
    pub fn group_cap(&self, group: &str, save: &impl Texts) -> i32 {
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

/// A made-up table: three bomb bags, two bullet bags and a fixed cap.
#[cfg(test)]
pub(crate) fn fake() -> Pouch {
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

#[cfg(test)]
mod tests {
    use super::*;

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
