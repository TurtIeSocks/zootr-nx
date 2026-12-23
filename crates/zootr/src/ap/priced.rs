//! Each priced check's sale: a shop slot, a scrub, a merchant or a Great
//! Fairy's offering. Each player's world rolls a price for it, as the app
//! rolls one from the seed.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::seed::Seed;
use crate::checks::ItemCheck;
use crate::holders::gifts;
use crate::logic::added::sale;
use crate::prices::{Part, Seller, TIERS};
use crate::settings::{NewGame, Setting};
use crate::shops::Slot;

/// Each check of `checks` someone sells: its hash, seller and what its
/// replaced sale asked. Every Great Fairy is there, her gift dealt or not:
/// she asks her offering either way.
fn sales<'a>(
    slots: &'a [Slot],
    checks: &'a [ItemCheck],
) -> impl Iterator<Item = (u64, Seller, i32)> + 'a {
    let dealt = checks.iter().filter_map(|check| {
        let slot = slots.iter().find(|s| s.hash() == check.hash);
        sale(check, slot).map(|(seller, vanilla)| (check.hash, seller, vanilla))
    });
    let fairies = (gifts::offerings())
        .filter(|(hash, _)| !checks.iter().any(|c| c.hash == *hash))
        .map(|(hash, vanilla)| (hash, Seller::Fairy, vanilla));
    dealt.chain(fairies)
}

/// world.json's `priced`: each wallet tier ([`TIERS`]), each check any of
/// `seeds` sells, by hash, with its seller (its settings' prefix) and
/// vanilla price, and the settings the draw reads, which no seed varies.
pub(super) fn table(slots: &[Slot], seeds: &[&Seed]) -> Value {
    let sales: BTreeMap<String, Value> = (seeds.iter())
        .flat_map(|seed| sales(slots, &seed.dealt.checks))
        .map(|(hash, seller, vanilla)| {
            let sale = json!({ "seller": seller.prefix(), "vanilla": vanilla });
            (hash.to_string(), sale)
        })
        .collect();
    let settings: Vec<Setting> = settings().collect();
    json!({ "tiers": TIERS, "sales": sales, "settings": settings })
}

/// Every price block's settings, which only the world's draw reads.
pub(super) fn settings() -> impl Iterator<Item = Setting> {
    (Seller::ALL.iter()).flat_map(|s| Part::ALL.iter().map(|p| s.id(*p)))
}

/// What each check of `checks` someone sells asks on `new_game`, by hash:
/// a golden case's prices, which the world takes instead of rolling.
pub(super) fn asked(
    slots: &[Slot],
    checks: &[ItemCheck],
    new_game: &NewGame,
) -> BTreeMap<String, i32> {
    (sales(slots, checks))
        .map(|(hash, seller, vanilla)| {
            let price = new_game
                .asking(new_game.prices.of(seller))
                .of(hash, vanilla);
            (hash.to_string(), price)
        })
        .collect()
}
