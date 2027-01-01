//! What a grant hands over: the chest item a grid actor stands for,
//! equipped if a child carries it, and what comes with it. `Start`'s own
//! grants, in grid order, are here too.

use crate::ammo::BOMBCHU_BAGS;
use crate::bottles::FIELDS;
use crate::buildings;
use crate::grid::{self, STAND_INS, Section};
use crate::known::ours::name as ours;
use crate::known::{ItemName, item};
use crate::living;
use crate::pouch::Pouch;
use crate::progressive;
use crate::vocab::Item;

use super::{BASE_HEARTS, HEARTS, Start, item_of};

/// Grid actors whose chest item has another name: what a new game is
/// granted, what leaves the pool and what logic counts. The upgrade lines
/// (`progressive::LINES`) and each [`Item`] held by another name than its
/// slot's name theirs too.
const DROPS: &[(&ItemName, &ItemName)] = &[
    (item::WEAPON_SWORD_GIANT, item::SWORD_GIANT),
    (item::WEAPON_SHIELD_DEKU, item::T_BOX_SHIELD_DEKU),
    (item::WEAPON_SHIELD_HYLIAN, item::T_BOX_SHIELD_HYLIAN),
    (item::ARMOR_CHILD_MASK_KEATON, item::MASK_KEATON),
    (item::ARMOR_CHILD_MASK_SPOOKY, item::MASK_SPOOKY),
    (item::ARMOR_CHILD_MASK_BUNNY, item::MASK_BUNNY),
    (item::ARMOR_CHILD_MASK_GORON, item::MASK_GORON),
    (item::ARMOR_CHILD_MASK_ZORA, item::MASK_ZORA),
    (item::ARMOR_CHILD_MASK_GERUDO, item::MASK_GERUDO),
    (FIELDS[0], item::BOTTLE),
    (FIELDS[1], item::BOTTLE),
    (FIELDS[2], item::BOTTLE),
    (FIELDS[3], item::BOTTLE),
    (FIELDS[4], item::BOTTLE),
];

/// Granted equipped: the sword and shield a child carries.
const EQUIPPED: [&ItemName; 2] = [item::SWORD_KOKIRI, item::T_BOX_SHIELD_DEKU];

/// Granted right after it, e.g. the Slingshot's bullet bag, which the
/// game's own pickup adds but a quiet grant doesn't.
const WITH: [(&ItemName, &ItemName); 1] = [(item::RANGE_SLING_SHOT, item::BULLET_BAG_SMALL)];

/// Each grid actor and the chest item that stands for it.
fn stand_ins() -> impl Iterator<Item = (&'static ItemName, &'static ItemName)> {
    let lines = (progressive::LINES.iter().flat_map(|l| l.iter())).map(|&(d, p)| (p, d));
    let held = (Item::ALL.iter())
        .filter_map(|i| i.slot().zip(i.held()))
        .filter(|(slot, held)| slot != held);
    lines.chain(DROPS.iter().copied()).chain(held)
}

/// The chest item a grid actor stands for.
pub fn chest_item(actor: &'static ItemName) -> &'static ItemName {
    stand_ins()
        .find(|&(pouch, _)| pouch == actor)
        .map_or(actor, |(_, d)| d)
}

/// The grid actor chest item `item` stands for, if it's another name.
pub fn grid_actor(item: &ItemName) -> Option<&'static ItemName> {
    stand_ins()
        .find(|&(_, d)| d == item)
        .map(|(pouch, _)| pouch)
}

/// Gear the pool names apart from its grid cell, and that cell's actor.
/// [`STAND_INS`] and [`grid_actor`] name the rest.
const POOL_NAMES: [(&ItemName, &ItemName); 3] = [
    (item::OBJ_ARMOR_GORON, item::ARMOR_ADULT_GORON),
    (item::OBJ_ARMOR_ZORA, item::ARMOR_ADULT_ZORA),
    (item::OBJ_SHIELD_DEKU, item::WEAPON_SHIELD_DEKU),
];

/// The grid actor `item` gives when the pool names it otherwise.
pub fn cell_actor(item: &ItemName) -> Option<&'static ItemName> {
    let ours = STAND_INS.iter().map(|&(cell, ours)| (ours, cell));
    let mut gear = POOL_NAMES.iter().copied().chain(ours);
    let gear = gear.find(|g| g.0 == item).map(|g| g.1);
    gear.or_else(|| grid_actor(item))
}

/// The grid actor `item` gives, or `item` when the pool names it the same.
pub fn cell_name(item: &ItemName) -> &ItemName {
    cell_actor(item).unwrap_or(item)
}

/// One grant in the opening.
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub item: ItemName,
    pub num: i32,
    pub equip: bool,
}

impl Grant {
    pub(super) fn new(item: &ItemName, num: i32) -> Self {
        Self {
            item: *item,
            num,
            equip: EQUIPPED.contains(&item),
        }
    }
}

/// What giving `item` grants: the item, equipped if a child carries it,
/// then what comes with it.
pub fn granted(item: &ItemName, num: i32) -> Vec<Grant> {
    let with = WITH.iter().filter(|(a, _)| *a == item);
    let mut out = vec![Grant::new(item, num)];
    out.extend(with.map(|(_, w)| Grant::new(w, 1)));
    out
}

/// The ammo a weapon's grant brings with it, which no remove takes back.
const BROUGHT: [(&ItemName, &ItemName, i32); 2] = [
    (item::WEAPON_RANGE_BOW, item::ARROW_NORMAL, 30),
    (item::WEAPON_RANGE_SLING_SHOT, item::DEKU_SEED, 30),
];

/// The actors of `items` (of [`Start::items`]), the bags [`Start::brought`]
/// fills.
fn bags(items: &[Grant]) -> Vec<&ItemName> {
    items.iter().map(|g| &g.item).collect()
}

impl Start {
    /// The opening's grants. Items in grid order, so the Hookshot comes
    /// before the Longshot. Then the ammo, past what its weapon and bags
    /// bring. Then a heart container per heart past a new game's, one
    /// grant each: a heart container's grant adds one whatever its count,
    /// and a granted heart piece adds none (live, 2026-11-23: eight pieces
    /// left three hearts), so the pieces' hearts come as containers too.
    pub fn grants(&self, pouch: &Pouch) -> Vec<Grant> {
        let mut out = self.items();
        let bags = bags(&out);
        let ammo: Vec<_> = (self.held().into_iter())
            .filter(|(h, _)| h.ammo)
            .map(|(h, n)| (h.actor, n - self.brought(h.actor, pouch, &bags)))
            .filter(|&(_, n)| n > 0)
            .collect();
        out.extend(ammo.into_iter().map(|(a, n)| Grant::new(a, n)));
        let container = || Grant::new(item::OBJ_HEART_CONTAINER, 1);
        out.extend((BASE_HEARTS..self.hearts()).map(|_| container()));
        out
    }

    /// The grants of everything but ammo, in grid order. What comes with an
    /// item comes only when the grid doesn't hold it already.
    fn items(&self) -> Vec<Grant> {
        let held: Vec<_> = self.held().into_iter().filter(|(h, _)| !h.ammo).collect();
        let drops: Vec<ItemName> = (held.iter()).map(|(h, _)| *chest_item(h.actor)).collect();
        let mut out = Vec::new();
        for ((_, n), d) in held.iter().zip(&drops) {
            let mut grants = granted(d, *n).into_iter();
            out.extend(grants.next());
            out.extend(grants.filter(|w| !drops.contains(&w.item)));
        }
        out
    }

    /// The ammo `a` its held weapon and bags (`bags`, of [`Self::items`])
    /// bring: the weapon its own, a bag past the first fills it.
    fn brought(&self, a: &ItemName, pouch: &Pouch, bags: &[&ItemName]) -> i32 {
        let weapon = (BROUGHT.iter())
            .filter(|(weapon, ammo, _)| *ammo == a && self.in_slot(weapon) > 0)
            .map(|(_, _, n)| *n);
        weapon.chain([pouch.filled(a, bags)]).max().unwrap_or(0)
    }

    /// It holding at least the ammo its weapons and bags bring, as the
    /// game gives it.
    pub fn floored(mut self, pouch: &Pouch) -> Self {
        let items = self.items();
        let bags = bags(&items);
        let floors: Vec<_> = Item::all_slots()
            .map(|(item, a)| (item, self.brought(a, pouch, &bags)))
            .filter(|&(_, n)| n > 0)
            .collect();
        (floors.into_iter()).for_each(|(item, n)| self.at_least(item, n));
        self
    }

    /// Fit it to a seed whose pouch table is `pouch` (`inventory::seeded`):
    /// hold each smallest bag the seed's new games do, and each the ammo
    /// it holds brings, drop a Bombchu Bag, a boss's or a person's soul or a
    /// building's key the seed doesn't have, and bring each ammo down to the room its
    /// bags leave. Returns what came down or went, as `word: was -> now`: not
    /// an unshuffled Kokiri Wallet, which every new game holds anyway and the
    /// game ships no pack to grant.
    pub fn settle(&mut self, pouch: &Pouch) -> Vec<String> {
        if !pouch.deals(ours::KOKIRI_WALLET) {
            self.take(Item::KokiriWallet);
        }
        let held = self.held();
        let with_ammo = (held.iter()).filter_map(|(h, _)| pouch.bag_with(h.actor));
        for bag in pouch.brought_bags().chain(with_ammo) {
            if let Some((item, _)) = Item::all_slots().find(|(_, a)| *a == bag) {
                self.0.entry(item.word().to_owned()).or_insert(1);
            }
        }
        let mut notes = Vec::new();
        let mut note = |i: Item, was: i32, now: i32| notes.push(format!("{i}: {was} -> {now}"));
        for (item, a) in Item::all_slots() {
            let some = BOMBCHU_BAGS.contains(&a)
                || grid::section(a) == Some(Section::Souls)
                || living::is_soul(a)
                || buildings::is_key(a);
            let lacked = some && !pouch.deals(a);
            if lacked && let Some(was) = self.0.remove(item.word()) {
                note(item, was, 0);
            }
        }
        let held = self.held();
        let bags: Vec<&ItemName> = (held.iter().map(|(h, _)| h.actor))
            .filter(|a| pouch.bag_cap(a).is_some())
            .collect();
        for (h, n) in &held {
            let room = pouch.room(h.actor, &bags).unwrap_or(*n);
            if *n > room {
                let item = item_of(h.actor).expect("a grid actor");
                self.put(item.word(), room);
                note(item, *n, room);
            }
        }
        notes
    }

    /// What Link owns from the start, once per unit: what leaves the pool
    /// and what logic counts. Ammo is neither.
    pub fn owned(&self) -> Vec<ItemName> {
        let containers = self.at(HEARTS).max(0);
        (self.held().into_iter())
            .filter(|(h, _)| !h.ammo)
            .map(|(h, n)| (chest_item(h.actor), n))
            .chain([(item::OBJ_HEART_CONTAINER, containers)])
            .flat_map(|(d, n)| std::iter::repeat_n(*d, n as usize))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid;

    /// `start` with `n` heart containers.
    fn hearts(mut start: Start, n: i32) -> Start {
        start.0.insert(HEARTS.into(), n);
        start
    }

    #[test]
    fn grid_drops_are_pouch_items_a_grant_can_give() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for h in grid::held() {
            let d = chest_item(h.actor);
            if crate::known::is_ours(d) {
                continue;
            }
            assert!(crate::items::get(&romfs, d).unwrap().is_some(), "{d}");
        }
    }

    #[test]
    fn a_bigger_wallet_brings_the_kokiri_wallet_only_where_its_shuffled() {
        needs_names!();
        let mut s = Start::default();
        s.add(Item::GiantsWallet, 1).unwrap();
        let bigger = [(Item::AdultsWallet, 1), (Item::GiantsWallet, 1)];
        let mut unshuffled = s.clone();
        assert!(unshuffled.settle(&Pouch::default()).is_empty());
        assert_eq!(unshuffled, Start::counted(&bigger));
        let mut pouch = Pouch::default();
        pouch.take_wallet();
        assert!(s.settle(&pouch).is_empty());
        let every = [&[(Item::KokiriWallet, 1)], &bigger[..]].concat();
        assert_eq!(s, Start::counted(&every));
        // Our copy is what the pool deals, not the game's own.
        assert!(s.owned().contains(ours::KOKIRI_WALLET));
        assert!(!s.owned().contains(item::WALLET_SMALL));
        assert_eq!(s.grants(&pouch)[0], Grant::new(ours::KOKIRI_WALLET, 1));
        assert!(Start::default().add_word("child-wallet", 1).is_err());
    }

    #[test]
    fn grants_follow_the_grid_then_the_ammo_then_the_hearts() {
        needs_names!();
        let items = [
            (Item::Bombs, 20),
            (Item::BombBag, 1),
            (Item::BigBombBag, 1),
            (Item::Longshot, 1),
            (Item::Hookshot, 1),
            (Item::KokiriSword, 1),
            (Item::HeartPieces, 5),
        ];
        let s = hearts(Start::counted(&items), 1);
        let got: Vec<_> = (s.grants(&Pouch::default()).into_iter())
            .map(|g| (g.item, g.num, g.equip))
            .collect();
        let want = [
            (item::BOMB_BAG_SMALL, 1, false),
            (item::BOMB_BAG_MEDIUM, 1, false),
            (item::HOOKSHOT, 1, false),
            (item::LONGSHOT, 1, false),
            (item::SWORD_KOKIRI, 1, true),
            (item::OBJ_HEART_PIECE, 5, false),
            (item::BOMB, 20, false),
            (item::OBJ_HEART_CONTAINER, 1, false),
            (item::OBJ_HEART_CONTAINER, 1, false),
        ];
        assert_eq!(got, want.map(|(i, n, e)| (*i, n, e)));
        let none = hearts(Start::default(), 0).grants(&Pouch::default());
        assert!(none.is_empty(), "{none:?}");
    }

    /// A pouch table with the quivers' group, for tests.
    fn quivers() -> Pouch {
        let bags = [
            (item::QUIVER_SMALL, "Arrow", 30),
            (item::QUIVER_MEDIUM, "Arrow", 40),
        ];
        Pouch::of(&bags, &[(item::ARROW_NORMAL, "Arrow")])
    }

    #[test]
    fn ammo_is_granted_past_what_its_weapon_and_bags_bring() {
        needs_names!();
        let arrows = |items: &[(Item, i32)]| {
            (Start::counted(items).grants(&quivers()).into_iter())
                .filter(|g| g.item == item::ARROW_NORMAL)
                .map(|g| g.num)
                .collect::<Vec<_>>()
        };
        // The Bow brings 30, a quiver past the first fills to its cap.
        assert_eq!(
            arrows(&[(Item::Bow, 1), (Item::Quiver, 1), (Item::Arrows, 30)]),
            [0; 0]
        );
        assert_eq!(
            arrows(&[(Item::Bow, 1), (Item::Quiver, 1), (Item::Arrows, 40)]),
            [10]
        );
        let big = [
            (Item::Bow, 1),
            (Item::Quiver, 1),
            (Item::BigQuiver, 1),
            (Item::Arrows, 40),
        ];
        assert_eq!(arrows(&big), [0; 0]);
        assert_eq!(arrows(&[(Item::Quiver, 1), (Item::Arrows, 20)]), [20]);
    }

    #[test]
    fn the_grid_shows_the_ammo_its_weapons_and_bags_bring() {
        needs_names!();
        let floored = |items: &[(Item, i32)]| Start::counted(items).floored(&quivers());
        let s = floored(&[(Item::Slingshot, 1), (Item::DekuSeeds, 10), (Item::Bow, 1)]);
        assert_eq!((s.count(Item::DekuSeeds), s.count(Item::Arrows)), (30, 30));
        let more = floored(&[(Item::Bow, 1), (Item::Arrows, 35)]);
        assert_eq!(more.count(Item::Arrows), 35);
        let big = floored(&[(Item::Quiver, 1), (Item::BigQuiver, 1)]);
        assert_eq!(big.count(Item::Arrows), 40);
        assert!(!floored(&[(Item::Quiver, 1)]).holds(Item::Arrows));
    }

    #[test]
    fn the_slingshot_brings_its_bag_unless_the_grid_has_one() {
        needs_names!();
        let actors = |s: Start| {
            s.grants(&Pouch::default())
                .into_iter()
                .map(|g| g.item)
                .collect::<Vec<_>>()
        };
        let alone = actors(Start::counted(&[(Item::Slingshot, 1)]));
        assert_eq!(
            alone,
            [item::RANGE_SLING_SHOT.get(), item::BULLET_BAG_SMALL.get()]
        );
        let bagged = actors(Start::counted(&[
            (Item::Slingshot, 1),
            (Item::BulletBag, 1),
            (Item::BigBulletBag, 1),
        ]));
        let bags = bagged
            .iter()
            .filter(|a| *a == item::BULLET_BAG_SMALL.get())
            .count();
        assert_eq!(bags, 1);
        assert!(bagged.contains(item::BULLET_BAG_MEDIUM));
    }

    #[test]
    fn a_starting_bombchu_bag_leaves_the_pool_and_is_granted() {
        needs_names!();
        let s = Start::counted(&[(Item::BombchuBag, 1), (Item::BigBombchuBag, 1)]);
        let bags = [BOMBCHU_BAGS[0], BOMBCHU_BAGS[1]];
        assert_eq!(s.owned(), bags);
        let granted: Vec<_> = s
            .grants(&Pouch::default())
            .into_iter()
            .map(|g| g.item)
            .collect();
        assert_eq!(granted, bags);
    }

    #[test]
    fn owned_counts_each_unit_but_no_ammo() {
        needs_names!();
        let items = [
            (Item::Bombs, 20),
            (Item::BombBag, 1),
            (Item::HeartPieces, 3),
            (Item::Bottle1, 1),
            (Item::Bottle2, 1),
        ];
        let s = hearts(Start::counted(&items), 2);
        let mut owned = s.owned();
        owned.sort();
        let mut want = vec![*item::BOMB_BAG_SMALL, *item::BOTTLE, *item::BOTTLE];
        want.extend([*item::OBJ_HEART_PIECE; 3]);
        want.extend([*item::OBJ_HEART_CONTAINER; 2]);
        want.sort();
        assert_eq!(owned, want);
    }
}
