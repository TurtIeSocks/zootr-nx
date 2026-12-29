//! What a new game starts holding: the Inventory panel's grid, the save
//! editor's own, run on a fresh save. The setting keeps it as words
//! (`hookshot: 1`, `bombs: 20`), so neither it nor `--start` needs the
//! game's names, and an old config upgrades before any dump is open.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};
use oot_api::{Step, SubEventGetScarecrow};
use serde::{Deserialize, Serialize};

use crate::ammo::BOMBCHU_BAGS;
use crate::buildings::{self, BUILDINGS};
use crate::gamedata::got_flag;
use crate::grid::{self, Held, Section};
use crate::grid::{NUT_BAGS, STICK_BAGS};
use crate::known::ours::name as ours;
use crate::known::{FlagName, ItemName, flag, item};
use crate::living::{self, SOULS};
use crate::npcs::{Npc, hylians, kokiri};
use crate::pouch::Pouch;
use crate::saved::{self, MAX_HEARTS, RUPEES};
use crate::savefile::Edit;
use crate::settings::{Setting, Settings};
use crate::steps;
use crate::vocab::Item;

/// The `--start` word for starting with nothing, whatever the favorite starts with.
pub const NONE: &str = "none";

/// The `--start` word for all of Link's gear at its top tier, full ammo,
/// every song, every trade item and twenty hearts (every heart container
/// and piece): the kit room logic is measured with.
pub const ARSENAL: &str = "arsenal";

/// What [`ARSENAL`] holds of each item, beside every building's key, the
/// heart containers and the biggest wallet's rupees.
#[rustfmt::skip]
const KIT: &[(Item, i32)] = &[
    (Item::KokiriSword, 1), (Item::MasterSword, 1), (Item::BiggoronsSword, 1),
    (Item::DekuShield, 1), (Item::HylianShield, 1), (Item::MirrorShield, 1),
    (Item::GoronTunic, 1), (Item::ZoraTunic, 1), (Item::IronBoots, 1), (Item::HoverBoots, 1), (Item::RocsFeather, 1),
    (Item::GoldenGauntlets, 1), (Item::GoldenScale, 1),
    (Item::Bow, 1), (Item::BiggestQuiver, 1), (Item::Arrows, 50),
    (Item::FireArrows, 1), (Item::IceArrows, 1), (Item::LightArrows, 1),
    (Item::Slingshot, 1), (Item::BiggestBulletBag, 1), (Item::DekuSeeds, 50),
    (Item::BiggestBombBag, 1), (Item::Bombs, 40), (Item::BiggestBombchuBag, 1), (Item::Bombchus, 40),
    (Item::BiggestStickBag, 1), (Item::DekuSticks, 30), (Item::BiggestNutBag, 1), (Item::DekuNuts, 40),
    (Item::Longshot, 1), (Item::Boomerang, 1), (Item::MegatonHammer, 1), (Item::LensOfTruth, 1),
    (Item::DinsFire, 1), (Item::FaroresWind, 1), (Item::NayrusLove, 1), (Item::DoubleMagic, 1), (Item::ImprovedSpin, 1),
    (Item::OcarinaOfTime, 1), (Item::MagicBeans, 10),
    (Item::Bottle1, 1), (Item::Bottle2, 1), (Item::Bottle3, 1), (Item::Bottle4, 1), (Item::Bottle5, 1),
    (Item::BusinessScrubSeeds, 30),
    (Item::KeatonMask, 1), (Item::SkullMask, 1), (Item::SpookyMask, 1), (Item::BunnyHood, 1),
    (Item::GoronMask, 1), (Item::ZoraMask, 1), (Item::GerudoMask, 1), (Item::MaskOfTruth, 1),
    (Item::WeirdEgg, 1), (Item::Cucco, 1), (Item::ZeldasLetter, 1),
    (Item::PocketEgg, 1), (Item::PocketCucco, 1), (Item::Cojiro, 1), (Item::OddMushroom, 1), (Item::OddPowder, 1),
    (Item::PoachersSaw, 1), (Item::BrokenSword, 1), (Item::Prescription, 1), (Item::EyeballFrog, 1),
    (Item::EyeDrops, 1), (Item::ClaimCheck, 1),
    (Item::StoneOfAgony, 1), (Item::GerudoCard, 1), (Item::DoubleDefense, 1), (Item::GoldSkulltulaTokens, 100),
    (Item::GiantsWallet, 1), (Item::HeartPieces, MAX_PIECES),
    (Item::ZeldasLullaby, 1), (Item::EponasSong, 1), (Item::SariasSong, 1), (Item::SunsSong, 1),
    (Item::SongOfTime, 1), (Item::SongOfStorms, 1), (Item::ScarecrowsSong, 1), (Item::MinuetOfForest, 1), (Item::BoleroOfFire, 1),
    (Item::SerenadeOfWater, 1), (Item::RequiemOfSpirit, 1), (Item::NocturneOfShadow, 1), (Item::PreludeOfLight, 1),
    (Item::GohmaSoul, 1), (Item::KingDodongoSoul, 1), (Item::BarinadeSoul, 1), (Item::PhantomGanonSoul, 1), (Item::VolvagiaSoul, 1),
    (Item::MorphaSoul, 1), (Item::BongoBongoSoul, 1), (Item::TwinrovaSoul, 1), (Item::GanonSoul, 1),
];

/// The ammo a weapon's grant brings with it, which no remove takes back.
const BROUGHT: [(&ItemName, &ItemName, i32); 2] = [
    (item::WEAPON_RANGE_BOW, item::ARROW_NORMAL, 30),
    (item::WEAPON_RANGE_SLING_SHOT, item::DEKU_SEED, 30),
];

/// Heart containers, past the three hearts every new game has.
pub const HEARTS: &str = "heart-containers";
/// The hearts every new game has.
pub const BASE_HEARTS: i32 = 3;
/// The heart containers the game hides, one per boss.
pub const CONTAINERS: i32 = 8;
/// The heart pieces the game hides.
pub const MAX_PIECES: i32 = 36;
/// Heart pieces that make a heart.
pub const PER_HEART: i32 = 4;
/// The most hearts Link can have.
pub const MOST_HEARTS: i32 = BASE_HEARTS + CONTAINERS + MAX_PIECES / PER_HEART;
/// Quarters of life per heart, as the Status life fields count it.
pub const LIFE_PER_HEART: i32 = 4;
pub const RUPEE_WORD: &str = "rupees";

/// Ammo whose first pickup also gives its bag, with that bag's tiers. A
/// bag held from the start marks its ammo got, or the menu hides the slot
/// and the first pickup shows its first-time text, as though no bag were
/// held.
const BAGGED: [(&ItemName, [&ItemName; 3]); 2] =
    [(item::DEKU_NUT, NUT_BAGS), (item::DEKU_STICK, STICK_BAGS)];

/// Set as the child plays for Bonooru. Until then the adult's playing is
/// free play to him.
const LISTENS: &FlagName = flag::ASK_BONOORU_LISTENTOTHESONG;
/// The Scarecrow's quest with the child's half done.
const RECORDED: Step = SubEventGetScarecrow::IntoTheFuture;

/// What a new game starts holding, by word.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(transparent, rename = "StartInventory")]
pub struct Start(pub BTreeMap<String, i32>);

/// As a setting holds it.
impl From<&Start> for serde_json::Value {
    fn from(start: &Start) -> Self {
        serde_json::to_value(start).expect("a start is plain words and counts")
    }
}

impl Start {
    /// So many of each of `items`, as a saved start holds them, for tests.
    #[cfg(any(test, feature = "fixture"))]
    pub fn counted(items: &[(Item, i32)]) -> Self {
        Self(
            (items.iter())
                .map(|&(i, n)| (i.word().to_owned(), n))
                .collect(),
        )
    }

    /// The setting's value, nothing when unset.
    pub fn from_settings(settings: &Settings) -> Result<Self> {
        let start: Self = match settings.get(Setting::StartInventory) {
            Some(v) => {
                serde_json::from_value(v.clone()).context("reading the starting inventory")?
            }
            None => Self::default(),
        };
        start.check()?;
        Ok(start)
    }

    /// A new game holding each of `items` once. Each must be one a new game
    /// can start with, as in a const list.
    pub fn of(items: &[Item]) -> Self {
        let mut start = Self::default();
        (items.iter()).for_each(|&i| start.add(i, 1).expect("a starting item"));
        start
    }

    /// Fails on a word that isn't an item, a heart count or rupees, or
    /// names a stone or medallion, and on a count its word can't hold.
    pub fn check(&self) -> Result<()> {
        (self.0.iter()).try_for_each(|(w, &n)| check_count(w, n).and(actor_of(w).map(|_| ())))
    }

    /// How many bottles it holds.
    pub fn bottles(&self) -> usize {
        (crate::bottles::FIELDS.iter())
            .filter(|f| self.in_slot(f) > 0)
            .count()
    }

    /// Its count at `word`, 0 when it doesn't name it.
    pub fn at(&self, word: &str) -> i32 {
        self.0.get(word).copied().unwrap_or(0)
    }

    /// `word` at `n`, left out at none.
    pub fn put(&mut self, word: &str, n: i32) {
        match n {
            0 => self.0.remove(word),
            n => self.0.insert(word.into(), n),
        };
    }

    /// The rupees it starts with, 0 when it names none.
    pub fn rupees(&self) -> i32 {
        self.at(RUPEE_WORD)
    }

    /// At least `n` rupees.
    pub fn at_least_rupees(&mut self, n: i32) {
        self.raise(RUPEE_WORD, n);
    }

    /// Whether `item` is held at all.
    pub fn holds(&self, item: Item) -> bool {
        self.count(item) > 0
    }

    /// How many of `item` it holds.
    pub fn count(&self, item: Item) -> i32 {
        self.at(item.word())
    }

    /// `item` taken out. Whether it was held.
    pub fn take(&mut self, item: Item) -> bool {
        self.0.remove(item.word()).is_some_and(|n| n > 0)
    }

    /// At least `n` of `item`, with none of the tiers below it.
    pub fn at_least(&mut self, item: Item, n: i32) {
        self.raise(item.word(), n);
    }

    /// `word` at `n` when it holds fewer.
    fn raise(&mut self, word: &str, n: i32) {
        let held = self.0.entry(word.into()).or_default();
        *held = (*held).max(n);
    }

    /// `item` held `n` times: every tier below it too, as a click does, unless
    /// `n` is 0.
    pub fn add(&mut self, item: Item, n: i32) -> Result<()> {
        self.add_word(item.word(), n)
    }

    /// [`Self::add_word`] for each of `words`, but [`NONE`].
    pub fn add_words(&mut self, words: &[(String, i32)]) -> Result<()> {
        (words.iter().filter(|(w, _)| w != NONE)).try_for_each(|(w, n)| self.add_word(w, *n))
    }

    /// [`Self::add`] for any word `--start` takes: an item's, a count of
    /// hearts or rupees, a progressive line's or [`ARSENAL`].
    pub fn add_word(&mut self, word: &str, n: i32) -> Result<()> {
        if word == ARSENAL {
            let keys = BUILDINGS.iter().map(|b| (b.item, 1));
            let souls = SOULS.iter().map(|s| (s.item, 1));
            (KIT.iter().copied().chain(souls).chain(keys)).try_for_each(|(i, n)| self.add(i, n))?;
            self.add_word(HEARTS, CONTAINERS)?;
            return self.add_word(RUPEE_WORD, crate::prices::MOST);
        }
        if let Some(line) = crate::progressive::by_word(word) {
            return self.climb(word, line, n);
        }
        check_count(word, n)?;
        // None of an item brings none of the tiers below it either.
        if let Some(actor) = actor_of(word)?.filter(|_| n > 0) {
            for lower in grid::below(actor) {
                self.at_least(item_of(lower)?, 1);
            }
        }
        self.0.insert(word.into(), n);
        Ok(())
    }

    /// The first `n` levels of `line`, each by its own word: the levels a
    /// new game can start with, lowest first.
    fn climb(&mut self, word: &str, line: &crate::progressive::Line, n: i32) -> Result<()> {
        let levels = line
            .levels
            .iter()
            .filter_map(|&(_, pouch)| Item::from_slot(pouch));
        let levels: Vec<_> = levels.filter(|i| startable(i.word()).is_ok()).collect();
        let fits = usize::try_from(n).is_ok_and(|n| (1..=levels.len()).contains(&n));
        if !fits {
            bail!(
                "{word} takes 1 to {} levels: {}",
                levels.len(),
                levels
                    .iter()
                    .map(|i| i.word())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        levels[..n as usize]
            .iter()
            .try_for_each(|&i| self.add(i, 1))
    }

    /// The hearts it starts with: a new game's three, one per heart
    /// container and one per four pieces.
    pub fn hearts(&self) -> i32 {
        BASE_HEARTS + self.at(HEARTS) + self.count(Item::HeartPieces) / PER_HEART
    }

    /// How many of grid actor `a` it holds.
    pub fn in_slot(&self, a: &ItemName) -> i32 {
        Item::from_slot(a).map_or(0, |item| self.count(item))
    }

    /// Each grid actor held and its count, in grid order.
    pub fn held(&self) -> Vec<(Held, i32)> {
        (grid::held().into_iter())
            .map(|h| (h, self.in_slot(h.actor)))
            .filter(|&(_, n)| n > 0)
            .collect()
    }

    /// [`Self::held`], each by its actor alone.
    pub fn held_actors(&self) -> Vec<(&'static ItemName, i32)> {
        (self.held().into_iter())
            .map(|(h, n)| (h.actor, n))
            .collect()
    }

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

    /// GameData default edits for a seed: the rupees, and the ammo a held
    /// bag marks got (`BAGGED`). A new game sets its own health, so heart
    /// containers are granted.
    pub fn defaults(&self) -> Vec<String> {
        let rupees = self.0.get(RUPEE_WORD);
        (rupees.iter())
            .map(|n| format!("{RUPEES}={n}"))
            .chain(self.bagged())
            .chain(self.plays_for_pierre().then(|| format!("{LISTENS}=true")))
            .collect()
    }

    /// The quest steps it moves, as `(challenge, step)`: the Scarecrow's
    /// Song starts with the child's half done, one step before the adult
    /// plays for Bonooru. Past that step Bonooru gives nothing.
    pub fn progress(&self) -> Vec<(String, String)> {
        (self.plays_for_pierre())
            .then(|| steps::named(RECORDED))
            .into_iter()
            .collect()
    }

    /// Whether it holds the Scarecrow's Song. The hook teaches its melody
    /// the first time the ocarina comes out (`songs::GIVEN_MELODY`).
    fn plays_for_pierre(&self) -> bool {
        self.holds(Item::ScarecrowsSong)
    }

    /// The ammo a held bag marks got (`BAGGED`), as default edits.
    pub fn bagged(&self) -> impl Iterator<Item = String> + '_ {
        (BAGGED.iter())
            .filter(|(_, bags)| bags.iter().any(|b| self.in_slot(b) > 0))
            .map(|(ammo, _)| format!("{}=true", got_flag(ammo)))
    }

    /// The Status edits the panel's save takes: its hearts past a new
    /// game's, with health full, and the rupees.
    pub fn status(&self) -> Vec<Edit> {
        let quarters = self.hearts() * LIFE_PER_HEART;
        let hearts = (self.hearts() > BASE_HEARTS)
            .then_some([(MAX_HEARTS, quarters), (saved::HEARTS, quarters)]);
        let rupees = self.0.get(RUPEE_WORD).map(|&n| (RUPEES, n));
        (hearts.into_iter().flatten().chain(rupees))
            .map(|(id, n)| Edit {
                hash: id.id(),
                index: 0,
                value: n.to_string(),
            })
            .collect()
    }
}

/// The souls split up since, by the word each had, and those it became.
fn split_souls() -> [(&'static str, Vec<Item>); 3] {
    let skull_kids = vec![Item::StumpSkullKidSoul, Item::OcarinaSkullKidsSoul];
    let each = |people: &[Npc]| people.iter().map(|n| n.soul.item).collect();
    [
        ("skull-kids-soul", skull_kids),
        ("kokiri-soul", each(&kokiri::PEOPLE)),
        ("hylians-soul", each(&hylians::PEOPLE)),
    ]
}

/// Brings a saved starting inventory up to date: the stones and
/// medallions it may hold, which no new game starts with now, are dropped.
/// A soul split up since becomes each of those it was split into.
/// A heart count past [`CONTAINERS`] is from when the word counted every
/// heart, and becomes the containers and pieces that make as many.
pub fn upgrade(start: &mut serde_json::Value) {
    let Some(words) = start.as_object_mut() else {
        return;
    };
    words.retain(|w, _| !(Item::from_word(w).and_then(Item::slot)).is_some_and(barred));
    for (old, new) in split_souls() {
        if let Some(n) = words.remove(old) {
            for item in new {
                words.entry(item.word()).or_insert_with(|| n.clone());
            }
        }
    }
    let old = words.get(HEARTS).and_then(serde_json::Value::as_i64);
    if let Some(hearts) = old.filter(|&h| h > i64::from(CONTAINERS)) {
        let past = hearts - i64::from(BASE_HEARTS);
        let containers = past.min(CONTAINERS.into());
        let pieces = (past - containers).saturating_mul(PER_HEART.into());
        let word = Item::HeartPieces.word();
        let held = words.get(word).and_then(serde_json::Value::as_i64);
        let pieces = held.unwrap_or(0).max(pieces).clamp(0, MAX_PIECES.into());
        words.insert(HEARTS.into(), containers.into());
        words.insert(word.into(), pieces.into());
    }
}

/// Fails on a count `word` can't start with: heart containers and pieces
/// up to what the game hides, anything else up to any count, none below 0.
fn check_count(word: &str, n: i32) -> Result<()> {
    let max = match (word, Item::from_word(word)) {
        (HEARTS, _) => Some(CONTAINERS),
        (_, Some(Item::HeartPieces)) => Some(MAX_PIECES),
        _ => None,
    };
    match max {
        Some(max) => ensure!(
            (0..=max).contains(&n),
            "a new game starts with 0 to {max} {word}, not {n}"
        ),
        None => ensure!(n >= 0, "a new game can't start with {n} {word}"),
    }
    Ok(())
}

/// The actors of `items` (of [`Start::items`]), the bags [`Start::brought`]
/// fills.
fn bags(items: &[Grant]) -> Vec<&ItemName> {
    items.iter().map(|g| &g.item).collect()
}

mod grants;
mod words;
pub use grants::{Grant, cell_actor, cell_name, chest_item, granted, grid_actor};
pub use words::item_of;
pub use words::{
    BARRED, Given, NotAnItem, given, parse, seed_gives, startable, ungiven, word_list,
};
use words::{actor_of, barred};

#[cfg(test)]
mod tests {
    use super::words::words;
    use super::*;

    /// One saved by `words`, whatever they are.
    fn saved(words: &[(&str, i32)]) -> Start {
        Start(words.iter().map(|&(w, n)| (w.to_owned(), n)).collect())
    }

    /// `start` with `n` heart containers.
    fn hearts(mut start: Start, n: i32) -> Start {
        start.0.insert(HEARTS.into(), n);
        start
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
    fn the_arsenal_holds_every_kit_word_and_no_word_of_its_own() {
        needs_names!();
        let mut s = Start::default();
        s.add_word(ARSENAL, 1).unwrap();
        s.check().unwrap();
        assert!(!s.0.contains_key(ARSENAL));
        for &(item, n) in KIT {
            assert_eq!(s.count(item), n, "{item}");
        }
        assert!(BUILDINGS.iter().all(|b| s.holds(b.item)));
        assert!(SOULS.iter().all(|o| s.holds(o.item)));
        assert_eq!((s.0[HEARTS], s.rupees()), (CONTAINERS, crate::prices::MOST));
        // A top tier brings the tiers below it.
        for item in [
            Item::Hookshot,
            Item::SilverGauntlets,
            Item::GoronBracelet,
            Item::SilverScale,
        ] {
            assert!(s.holds(item), "{item}");
        }
        assert_eq!(parse(ARSENAL).unwrap(), (ARSENAL.into(), 1));
    }

    /// Every start word is in the arsenal, itself or as a tier below one,
    /// but the tunic every game has, the words that aren't items and the
    /// progressive lines, which name tiers it holds. Roc's Feather was once
    /// left out, so the start's All button never added it.
    #[test]
    fn the_arsenal_leaves_out_no_gear() {
        needs_names!();
        let mut s = Start::default();
        s.add_word(ARSENAL, 1).unwrap();
        let lines: Vec<_> = crate::progressive::NAMED.iter().map(|l| l.word()).collect();
        let kept = |w: &String| {
            [Item::KokiriTunic.word(), NONE, ARSENAL].contains(&w.as_str()) || lines.contains(w)
        };
        let missing: Vec<String> = (words::word_list().into_iter())
            .filter(|w| !kept(w) && !s.0.contains_key(w))
            .collect();
        assert_eq!(missing, Vec::<String>::new());
    }

    /// The song alone calls Pierre, but Bonooru needs the child's half done
    /// and the quest short of its end to teach it (live, 2026-12-17).
    #[test]
    fn the_scarecrows_song_starts_with_the_childs_half_done() {
        needs_names!();
        let with = Start::of(&[Item::ScarecrowsSong]);
        assert_eq!(with.owned(), [*item::MELODY_SCARECROW_SONG]);
        assert_eq!(with.defaults(), [format!("{LISTENS}=true")]);
        assert_eq!(with.progress(), [steps::named(RECORDED)]);
        let without = Start::of(&[Item::SongOfStorms]);
        assert!(without.defaults().is_empty() && without.progress().is_empty());
    }

    #[test]
    fn every_listed_word_is_one_a_start_takes() {
        needs_names!();
        let listed = word_list();
        assert_eq!(listed.join(", "), words(), "the help lists the same");
        for word in &listed {
            assert!(parse(word).is_ok(), "{word}");
        }
        for word in [NONE, ARSENAL, HEARTS, RUPEE_WORD] {
            assert!(listed.iter().any(|w| w == word), "{word}");
        }
    }

    #[test]
    fn unknown_words_are_refused() {
        assert!(hearts(Start::of(&[Item::Hookshot]), 5).check().is_ok());
        assert!(Start::default().add_word(HEARTS, CONTAINERS + 1).is_err());
        let err = saved(&[("hookshoot", 1)]).check().unwrap_err();
        assert!(err.to_string().contains("hookshoot"));
        let settings =
            Settings::from([(Setting::StartInventory, serde_json::json!({ "nope": 1 }))]);
        assert!(Start::from_settings(&settings).is_err());
        let pieces = Item::HeartPieces.word();
        for bad in [
            (HEARTS, 100),
            (pieces, MAX_PIECES + 1),
            (RUPEE_WORD, -5),
            (Item::Bombs.word(), -1),
        ] {
            assert!(saved(&[bad]).check().is_err(), "{bad:?}");
            assert!(Start::default().add_word(bad.0, bad.1).is_err(), "{bad:?}");
        }
        let most = saved(&[(pieces, MAX_PIECES), (RUPEE_WORD, 0)]);
        assert!(most.check().is_ok());
        assert_eq!(
            Start::from_settings(&Settings::new()).unwrap(),
            Start::default()
        );
        let none = Settings::from([(Setting::StartInventory, serde_json::json!({}))]);
        assert_eq!(Start::from_settings(&none).unwrap(), Start::default());
    }

    #[test]
    fn a_lines_word_starts_with_its_first_levels() {
        needs_names!();
        let mut bow = Start::default();
        bow.add_word("progressive-bow", 2).unwrap();
        assert_eq!(bow, Start::of(&[Item::Bow, Item::BigQuiver]));
        let mut hook = Start::default();
        hook.add_word("progressive-hookshot", 2).unwrap();
        assert_eq!(hook, Start::of(&[Item::Longshot]));
        let err = parse("progressive-hookshot=3").unwrap_err();
        assert!(err.to_string().contains("1 to 2 levels"), "{err}");
        assert!(words().contains("progressive-bombchu-bag"));
    }

    #[test]
    fn no_new_game_starts_with_a_stone_or_medallion() {
        for item in [
            Item::KokiriEmerald,
            Item::ForestMedallion,
            Item::LightMedallion,
        ] {
            let w = item.word();
            assert!(parse(w).is_err(), "{w}");
            assert!(Start::counted(&[(item, 1)]).check().is_err(), "{w}");
            assert!(!words().split(", ").any(|k| k == w), "{w}");
        }
        let mut old = serde_json::json!({ "goron-ruby": 1, "spirit-medallion": 1, "hookshot": 1 });
        upgrade(&mut old);
        assert_eq!(old, serde_json::json!({ "hookshot": 1 }));
    }

    #[test]
    fn a_soul_split_up_since_is_each_it_was_split_into() {
        for (old, new) in split_souls() {
            let mut start = serde_json::json!({ old: 1, "hookshot": 1 });
            upgrade(&mut start);
            let mut want = serde_json::json!({ "hookshot": 1 });
            for item in new {
                want[item.word()] = 1.into();
            }
            assert_eq!(start, want, "{old}");
        }
    }

    /// None of an item is none of what comes below it either.
    #[test]
    fn none_of_a_word_brings_no_tiers() {
        needs_names!();
        let mut start = Start::default();
        start.add(Item::Longshot, 0).unwrap();
        assert!(!start.holds(Item::Longshot) && !start.holds(Item::Hookshot));
    }

    #[test]
    fn a_word_brings_the_tiers_below_it() {
        let mut s = Start::default();
        s.add(Item::Longshot, 1).unwrap();
        s.add(Item::GoldSkulltulaTokens, 10).unwrap();
        assert_eq!(
            s,
            Start::counted(&[
                (Item::GoldSkulltulaTokens, 10),
                (Item::Hookshot, 1),
                (Item::Longshot, 1)
            ])
        );
        assert!(s.add_word("nope", 1).is_err());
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
    fn hearts_are_three_and_each_container_and_each_four_pieces() {
        assert_eq!(Start::default().hearts(), 3);
        assert_eq!(
            hearts(Start::counted(&[(Item::HeartPieces, 7)]), 2).hearts(),
            6
        );
        let mut all = Start::default();
        all.add_word(ARSENAL, 1).unwrap();
        assert_eq!(all.hearts(), 20);
    }

    #[test]
    fn an_old_heart_count_becomes_containers_and_pieces() {
        let up = |old: serde_json::Value| {
            let mut v = old;
            upgrade(&mut v);
            v
        };
        let twenty = serde_json::json!({ "heart-containers": 8, "heart-pieces": 36 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 20 })), twenty);
        let twelve = serde_json::json!({ "heart-containers": 8, "heart-pieces": 4 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 12 })), twelve);
        let nine = serde_json::json!({ "heart-containers": 6, "heart-pieces": 0 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 9 })), nine);
        let ten = serde_json::json!({ "heart-containers": 7, "heart-pieces": 0 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 10 })), ten);
        let eleven = serde_json::json!({ "heart-containers": 8, "heart-pieces": 0 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 11 })), eleven);
        let held = serde_json::json!({ "heart-containers": 9, "heart-pieces": 3 });
        assert_eq!(
            up(held),
            serde_json::json!({ "heart-containers": 6, "heart-pieces": 3 })
        );
        let huge = serde_json::json!({ "heart-containers": i64::MAX, "heart-pieces": -5 });
        assert_eq!(up(huge), twenty);
        let now = serde_json::json!({ "heart-containers": 5 });
        assert_eq!(up(now.clone()), now);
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

    #[test]
    fn rupees_are_a_default_by_hash() {
        let s = saved(&[(HEARTS, 5), (RUPEE_WORD, 99)]);
        assert_eq!(s.defaults(), [format!("{RUPEES}=99")]);
        assert_eq!(crate::savefile::hash_of(&RUPEES.to_string()), RUPEES.id());
    }

    #[test]
    fn a_starting_nut_or_stick_bag_marks_its_ammo_got() {
        let got = |a: &ItemName| format!("{}=true", got_flag(a));
        assert!(
            Start::counted(&[(Item::NutBag, 1)])
                .defaults()
                .contains(&got(item::DEKU_NUT))
        );
        let big = Start::counted(&[(Item::BigStickBag, 1)]).defaults();
        assert!(big.contains(&got(item::DEKU_STICK)));
        assert!(!big.contains(&got(item::DEKU_NUT)));
        assert!(Start::counted(&[(Item::BombBag, 1)]).defaults().is_empty());
    }
}
