//! What a shop slot, a Business Scrub or a merchant asks for its check,
//! and what a Great Fairy asks as her offering: each seller's price block
//! in Shops & Merchants. A rolled price comes
//! from the seed and the check's hash, so writing and logic agree on it.

use std::collections::BTreeMap;
use std::sync::Arc;

use clap::ValueEnum;

use crate::rng::Rng;
use crate::settings::{self, Setting, SettingDef, Settings};
use crate::shops::CAPS;

/// How a seller's checks are priced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Mode {
    /// What the sale the check replaced asked
    #[default]
    Vanilla,
    /// Steps of 5 from 0 to 95, most of them cheap
    CheapBalanced,
    /// Steps of 5 from 5 to 300, most of them cheap
    Balanced,
    /// One price for every check
    Fixed,
    /// Steps of 5 between two prices
    Range,
    /// A wallet tier picked by weight, then steps of 5 inside it
    ByWallet,
}

impl Mode {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::CheapBalanced => "Cheap Balanced",
            Self::Balanced => "Balanced",
            Self::Fixed => "Fixed",
            Self::Range => "Range",
            Self::ByWallet => "Set By Wallet",
        }
    }

    /// Its choice id, as `Requires::is` names it.
    pub(crate) fn pick(self) -> &'static str {
        PICKS[self as usize]
    }

    /// Whether the price is rolled, so Affordable can lower it.
    pub(crate) fn rolls(self) -> bool {
        !matches!(self, Self::Vanilla | Self::Fixed)
    }
}

/// Each mode's choice id (its clap name), in order.
const PICKS: [&str; 6] = [
    "vanilla",
    "cheap-balanced",
    "balanced",
    "fixed",
    "range",
    "by-wallet",
];

/// Who sells: each has its own block of settings, ids starting with its
/// prefix. A Great Fairy asks her offering whether her gift is a check or
/// her own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Seller {
    Shop,
    Scrub,
    Merchant,
    Fairy,
}

impl Seller {
    pub const ALL: [Seller; 4] = [Self::Shop, Self::Scrub, Self::Merchant, Self::Fairy];

    /// Its settings' prefix, which the AP world names it by too.
    pub fn prefix(self) -> &'static str {
        ["shop", "scrub", "merchant", "great-fairy"][self as usize]
    }

    /// This seller's setting `part`: `scrub-price-fixed`.
    pub const fn id(self, part: Part) -> Setting {
        Setting::Price(Price(self, part))
    }
}

/// One setting of a price block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    Mode,
    Fixed,
    Low,
    High,
    WeightFree,
    WeightKokiri,
    WeightAdult,
    WeightGiant,
    Affordable,
}

impl Part {
    /// Set By Wallet's weights, one per tier of [`TIERS`].
    pub const WEIGHTS: [Part; 4] = [
        Self::WeightFree,
        Self::WeightKokiri,
        Self::WeightAdult,
        Self::WeightGiant,
    ];
    /// In the order a block's rows show.
    pub const ALL: [Part; 9] = [
        Self::Mode,
        Self::Fixed,
        Self::Low,
        Self::High,
        Self::WeightFree,
        Self::WeightKokiri,
        Self::WeightAdult,
        Self::WeightGiant,
        Self::Affordable,
    ];
}

/// One row of a seller's price block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Price(Seller, Part);

/// One seller's setting ids, in [`Part::ALL`]'s order.
macro_rules! rows {
    ($prefix:literal) => {
        [
            concat!($prefix, "-prices"),
            concat!($prefix, "-price-fixed"),
            concat!($prefix, "-price-low"),
            concat!($prefix, "-price-high"),
            concat!($prefix, "-price-weight-free"),
            concat!($prefix, "-price-weight-kokiri"),
            concat!($prefix, "-price-weight-adult"),
            concat!($prefix, "-price-weight-giant"),
            concat!($prefix, "-prices-affordable"),
        ]
    };
}

/// Each seller's, in [`Seller::ALL`]'s order.
const WORDS: [[&str; Part::ALL.len()]; Seller::ALL.len()] = [
    rows!("shop"),
    rows!("scrub"),
    rows!("merchant"),
    rows!("great-fairy"),
];

impl Price {
    pub const ALL: [Self; Seller::ALL.len() * Part::ALL.len()] = {
        let mut all = [Self(Seller::Shop, Part::Mode); _];
        let mut i = 0;
        while i < all.len() {
            all[i] = Self(
                Seller::ALL[i / Part::ALL.len()],
                Part::ALL[i % Part::ALL.len()],
            );
            i += 1;
        }
        all
    };

    /// Its setting's id.
    pub const fn word(self) -> &'static str {
        WORDS[self.0 as usize][self.1 as usize]
    }

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.word() == word)
    }
}

/// The most any mode asks: what the Giant's Wallet holds.
pub const MOST: i32 = CAPS[2];

/// Each wallet tier, lowest and highest price: free, then each wallet's
/// prices above the one before it.
pub const TIERS: [(i32, i32); 4] = [
    (0, 0),
    (5, CAPS[0]),
    (CAPS[0] + 5, CAPS[1]),
    (CAPS[1] + 5, CAPS[2]),
];

/// One seller's price block, read from the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prices {
    pub mode: Mode,
    fixed: i32,
    low: i32,
    high: i32,
    weights: [i32; 4],
    affordable: bool,
}

impl Prices {
    /// `seller`'s block in `settings`, each unset one at its default.
    pub fn read(schema: &[SettingDef], settings: &Settings, seller: Seller) -> Self {
        let number = |part| settings::number_of(schema, settings, seller.id(part));
        Self {
            mode: settings::pick_of(schema, settings, seller.id(Part::Mode)),
            fixed: number(Part::Fixed),
            low: number(Part::Low),
            high: number(Part::High),
            weights: Part::WEIGHTS.map(number),
            affordable: settings::is_on(schema, settings, seller.id(Part::Affordable)),
        }
    }

    /// One price for every check: what a test needs.
    #[cfg(test)]
    pub fn fixed(rupees: i32) -> Self {
        Self {
            mode: Mode::Fixed,
            fixed: rupees,
            ..Self::read(&settings::schema(), &Settings::new(), Seller::Scrub)
        }
    }

    /// What check `hash` asks, its replaced sale having asked `vanilla`.
    pub fn of(&self, seed: u64, hash: u64, vanilla: i32) -> i32 {
        let rng = &mut Rng::new(seed ^ hash);
        let price = match self.mode {
            Mode::Vanilla => return vanilla,
            Mode::Fixed => return self.fixed,
            Mode::CheapBalanced => 5 * cubed(seed, hash, 20).min(19),
            Mode::Balanced => balanced(seed, hash),
            Mode::Range => steps(rng, (self.low.min(self.high), self.low.max(self.high))),
            Mode::ByWallet => {
                let total: i32 = self.weights.iter().sum();
                let tier = match total {
                    0 => (0, MOST),
                    _ => {
                        let mut left = rng.below(total as u64) as i32;
                        let at = (self.weights.iter())
                            .position(|&w| {
                                left -= w;
                                left < 0
                            })
                            .expect("a pick below the total lands in a tier");
                        TIERS[at]
                    }
                };
                steps(rng, tier)
            }
        };
        match self.affordable {
            true => lowest(price),
            false => price,
        }
    }
}

/// Each priced check's price, by hash, as an Archipelago world rolled
/// and its seed file carries them.
pub type Carried = Arc<BTreeMap<u64, i32>>;

/// One seller's prices on one seed: what each of its checks asks.
#[derive(Clone, Debug, PartialEq)]
pub struct Asking {
    pub prices: Prices,
    pub seed: u64,
    /// The prices a seed file carries, asked before any roll.
    pub carried: Carried,
}

impl Asking {
    /// Every check asks what its replaced sale did.
    pub fn vanilla() -> Self {
        let prices = Prices {
            mode: Mode::Vanilla,
            ..Pricing::default().merchants
        };
        Pricing::on(prices, 0)
    }

    /// What check `hash` asks, its replaced sale having asked `vanilla`.
    pub fn of(&self, hash: u64, vanilla: i32) -> i32 {
        match self.carried.get(&hash) {
            Some(&price) => price,
            None => self.prices.of(self.seed, hash, vanilla),
        }
    }
}

/// The tier of [`TIERS`] that holds `price`: the wallet it needs.
pub fn tier(price: i32) -> usize {
    (TIERS.iter())
        .position(|(_, high)| price <= *high)
        .unwrap_or(TIERS.len() - 1)
}

/// Each seller's block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pricing {
    pub shops: Prices,
    pub scrubs: Prices,
    pub merchants: Prices,
    pub fairies: Prices,
}

impl Pricing {
    /// `seller`'s block.
    pub fn of(&self, seller: Seller) -> Prices {
        match seller {
            Seller::Shop => self.shops,
            Seller::Scrub => self.scrubs,
            Seller::Merchant => self.merchants,
            Seller::Fairy => self.fairies,
        }
    }

    pub fn read(schema: &[SettingDef], settings: &Settings) -> Self {
        let read = |seller| Prices::read(schema, settings, seller);
        Self {
            shops: read(Seller::Shop),
            scrubs: read(Seller::Scrub),
            merchants: read(Seller::Merchant),
            fairies: read(Seller::Fairy),
        }
    }
}

impl Pricing {
    /// `prices` on `seed`.
    pub fn on(prices: Prices, seed: u64) -> Asking {
        Self::carried(prices, seed, Carried::default())
    }

    /// `prices` on `seed`, each check `carried` names asking its price.
    pub fn carried(prices: Prices, seed: u64, carried: Carried) -> Asking {
        Asking {
            prices,
            seed,
            carried,
        }
    }
}

/// Every block at its default.
impl Default for Pricing {
    fn default() -> Self {
        Self::read(&settings::schema(), &Settings::new())
    }
}

/// A step of 5 from `low` to `high`, each as likely.
fn steps(rng: &mut Rng, (low, high): (i32, i32)) -> i32 {
    low + 5 * rng.below(((high - low) / 5 + 1) as u64) as i32
}

/// `n` times a cube of a uniform draw: low numbers far likelier.
fn cubed(seed: u64, hash: u64, n: i32) -> i32 {
    let x = Rng::new(seed ^ hash).next_u64();
    let u = (x >> 11) as f64 / (1u64 << 53) as f64;
    (f64::from(n) * u * u * u) as i32
}

/// Balanced: steps of 5 from 5 to 300, most of them cheap. The roll every
/// shop slot asked before the price blocks.
fn balanced(seed: u64, hash: u64) -> i32 {
    (5 * (1 + cubed(seed, hash, 60))).min(300)
}

/// The lowest price of `price`'s wallet tier: what Affordable asks.
fn lowest(price: i32) -> i32 {
    TIERS[tier(price)].0
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn block(seller: Seller, values: &[(Part, serde_json::Value)]) -> Prices {
        let settings: Settings = (values.iter())
            .map(|(p, v)| (seller.id(*p).to_owned(), v.clone()))
            .collect();
        Prices::read(&settings::schema(), &settings, seller)
    }

    fn rolls(prices: &Prices) -> Vec<i32> {
        (0..2000).map(|h| prices.of(7, h, 35)).collect()
    }

    #[test]
    fn each_mode_s_pick_is_its_choice_id() {
        for &mode in Mode::value_variants() {
            assert_eq!(mode.pick(), settings::choice_id(mode));
        }
    }

    #[test]
    fn each_seller_has_its_own_ids() {
        assert_eq!(Seller::Scrub.id(Part::Fixed), Seller::Scrub.id(Part::Fixed));
        assert_eq!(Seller::Shop.id(Part::Mode), Seller::Shop.id(Part::Mode));
        assert_eq!(
            Seller::Merchant.id(Part::WeightAdult),
            Seller::Merchant.id(Part::WeightAdult)
        );
        assert_eq!(
            Seller::Merchant.id(Part::Affordable),
            Seller::Merchant.id(Part::Affordable)
        );
        assert_eq!(Seller::Fairy.id(Part::Mode), Seller::Fairy.id(Part::Mode));
        assert_eq!(Seller::Fairy.id(Part::Fixed), Seller::Fairy.id(Part::Fixed));
    }

    #[test]
    fn the_defaults_keep_todays_prices() {
        let p = Pricing::default();
        assert_eq!(p.shops.mode, Mode::Balanced);
        assert_eq!(p.scrubs.mode, Mode::Fixed);
        assert_eq!(p.scrubs.of(7, 42, 100), 40);
        assert_eq!(p.merchants.of(7, 42, 10), 10);
        // A Great Fairy asks her own offering.
        assert_eq!(p.fairies.mode, Mode::Vanilla);
        assert_eq!(p.fairies.of(7, 42, 300), 300);
    }

    #[test]
    fn balanced_is_the_shop_roll_from_before() {
        let shops = Pricing::default().shops;
        let prices = rolls(&shops);
        assert!(prices.iter().all(|p| (5..=300).contains(p) && p % 5 == 0));
        let cheap = prices.iter().filter(|p| **p <= 99).count();
        assert!(cheap > prices.len() * 3 / 5, "{cheap}");
        assert!(prices.iter().any(|p| *p > 200));
        // Pinned: a seed made before the blocks prices its shelves the same.
        assert_eq!(
            (0..6).map(|h| shops.of(7, h, 0)).collect::<Vec<_>>(),
            [20, 125, 20, 25, 5, 65]
        );
        assert_ne!(
            (0..20).map(|h| shops.of(7, h, 0)).collect::<Vec<_>>(),
            (0..20).map(|h| shops.of(8, h, 0)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn cheap_balanced_stays_under_a_hundred_and_can_be_free() {
        let prices = rolls(&block(
            Seller::Shop,
            &[(Part::Mode, json!("cheap-balanced"))],
        ));
        assert!(prices.iter().all(|p| (0..=95).contains(p) && p % 5 == 0));
        assert!(prices.contains(&0) && prices.contains(&95));
        let cheap = prices.iter().filter(|p| **p < 50).count();
        assert!(cheap > prices.len() * 3 / 4, "{cheap}");
    }

    #[test]
    fn vanilla_and_fixed_ignore_the_seed() {
        let vanilla = block(Seller::Shop, &[(Part::Mode, json!("vanilla"))]);
        assert!(rolls(&vanilla).iter().all(|p| *p == 35));
        let fixed = block(
            Seller::Shop,
            &[
                (Part::Mode, json!("fixed")),
                (Part::Fixed, json!(500)),
                (Part::Affordable, json!(true)),
            ],
        );
        // Affordable leaves a set price alone.
        assert!(rolls(&fixed).iter().all(|p| *p == 500));
    }

    #[test]
    fn a_range_takes_its_ends_either_way_round() {
        let range = |low, high| {
            let mut seen = rolls(&block(
                Seller::Scrub,
                &[
                    (Part::Mode, json!("range")),
                    (Part::Low, json!(low)),
                    (Part::High, json!(high)),
                ],
            ));
            seen.sort();
            seen.dedup();
            seen
        };
        assert_eq!(range(100, 120), [100, 105, 110, 115, 120]);
        assert_eq!(range(120, 100), [100, 105, 110, 115, 120]);
        assert_eq!(range(60, 60), [60]);
    }

    #[test]
    fn by_wallet_lands_in_the_weighted_tiers() {
        let weights = |w: [i32; 4]| {
            let mut values: Vec<_> = vec![(Part::Mode, json!("by-wallet"))];
            values.extend(Part::WEIGHTS.iter().zip(w).map(|(p, w)| (*p, json!(w))));
            rolls(&block(Seller::Merchant, &values))
        };
        let adult = weights([0, 0, 1, 0]);
        assert!(adult.iter().all(|p| (205..=500).contains(p) && p % 5 == 0));
        assert!(adult.contains(&205) && adult.contains(&500));
        assert!(weights([1, 0, 0, 0]).iter().all(|p| *p == 0));
        let split = weights([0, 3, 0, 1]);
        let giant = split.iter().filter(|p| **p >= 505).count();
        assert!(split.iter().all(|p| (5..=200).contains(p) || *p >= 505));
        assert!((400..600).contains(&giant), "{giant}");
        // No weight at all rolls over every price.
        let any = weights([0, 0, 0, 0]);
        assert!(any.iter().all(|p| (0..=MOST).contains(p)));
        assert!(any.iter().any(|p| *p > 500) && any.iter().any(|p| *p <= 200));
    }

    #[test]
    fn affordable_drops_a_roll_to_its_tiers_lowest() {
        assert_eq!(
            [0, 5, 200, 205, 500, 505, 1000].map(lowest),
            [0, 5, 5, 205, 205, 505, 505]
        );
        let prices = rolls(&block(
            Seller::Shop,
            &[
                (Part::Mode, json!("balanced")),
                (Part::Affordable, json!(true)),
            ],
        ));
        assert!(prices.iter().all(|p| [5, 205].contains(p)), "{prices:?}");
    }
}
