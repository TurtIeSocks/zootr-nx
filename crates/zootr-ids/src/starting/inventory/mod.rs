//! What a new game starts holding: the Inventory panel's grid, the save
//! editor's own, run on a fresh save. The setting keeps it as words
//! (`hookshot: 1`, `bombs: 20`), so neither it nor `--start` needs the
//! game's names, and an old config upgrades before any dump is open.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::buildings::BUILDINGS;
use crate::grid::{self, Held};
use crate::known::ItemName;
use crate::living::SOULS;
use crate::settings::{Setting, Settings};
use crate::vocab::Item;

mod fresh_save;
mod grants;
mod words;
pub use grants::{Grant, cell_actor, cell_name, chest_item, granted, grid_actor};
pub use words::item_of;
pub use words::{
    BARRED, Given, NotAnItem, given, parse, seed_gives, startable, ungiven, upgrade, word_list,
};
use words::{actor_of, check_count};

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
}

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
}
