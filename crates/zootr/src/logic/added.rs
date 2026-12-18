//! What the solver adds to a check that no rule file says: whether its
//! holder is there, what Link pays, its kind's word, and the keys, the
//! carpenters' quest and the silver rupees past its doors. The world's
//! build asks each piece here, and dev mode's card lists them, each with
//! the code that adds it.

use anyhow::{Result, ensure};
use ounce_formats::murmur3;

use super::STUN_SCRUB;
use crate::checks::ItemCheck;
use crate::damage::breaks;
use crate::prices::{self, Seller};
use crate::rules::{ALWAYS, Book, CheckEntry, Ctx, Need};
use crate::{gifts, keys, pickups, scrubs, shops, silver};

/// One thing the solver adds to a check.
pub struct Added {
    /// What it is, in words: `small keys`.
    pub what: &'static str,
    /// The rule word it adds, when it's one: a scrub's `stun-scrub`.
    pub word: Option<String>,
    /// The code that works it out.
    pub code: &'static str,
    /// Where the solver asks for it: this file, and the line.
    pub file: &'static str,
    pub line: u32,
    pub need: Need,
}

/// An [`Added`] asked for here, at this line.
macro_rules! added {
    ($what:expr, $code:expr, $word:expr, $need:expr) => {
        Added {
            what: $what,
            word: $word,
            code: $code,
            file: file!(),
            line: line!(),
            need: $need,
        }
    };
}

/// Every piece the solver adds to `check` beyond its rule, in the order
/// it adds them. `slots` are the shops' ([`shops::slots`]).
pub fn of(book: &Book, ctx: &Ctx, check: &ItemCheck, slots: &[shops::Slot]) -> Result<Vec<Added>> {
    let slot = slots.iter().find(|s| s.hash() == check.hash);
    let mut out: Vec<Added> = presence(check).into_iter().collect();
    out.extend(keeper(book, ctx, slot)?);
    out.extend(cost(ctx, check, slot)?);
    out.extend(kind(book, ctx, check, book.check(check.hash))?);
    out.extend(keys(book, ctx, check, None)?);
    Ok(out)
}

/// The flag its holder needs to be there at all.
pub(super) fn presence(check: &ItemCheck) -> Option<Added> {
    match &check.presence {
        Some(p) if !p.negated => Some(added!(
            "its holder's presence flag",
            "checks::ItemCheck::presence",
            None,
            Need::Flag(p.flag.clone())
        )),
        _ => None,
    }
}

/// A shelf sells only while its keeper stands there.
pub(super) fn keeper(book: &Book, ctx: &Ctx, slot: Option<&shops::Slot>) -> Result<Option<Added>> {
    let Some(gate) = slot.and_then(|s| s.gate.as_ref()) else {
        return Ok(None);
    };
    Ok(Some(added!(
        "its shopkeeper",
        "rules::Book::keeper",
        None,
        book.keeper(&gate.flag, ctx)?
    )))
}

/// The wallet for what Link pays there: a Great Fairy's offering, or what
/// a shop slot, a scrub or a merchant asks on this seed.
pub(super) fn cost(
    ctx: &Ctx,
    check: &ItemCheck,
    slot: Option<&shops::Slot>,
) -> Result<Option<Added>> {
    ensure!(
        slot.is_some() || !shops::is_shop(check),
        "shop check {} has no slot",
        check.hash
    );
    let need = match sale(check, slot) {
        // Each player's world rolls the price: a word per check names its
        // tier, and each tier asks its wallet.
        Some(_) if ctx.carried_prices => Need::Any(
            (prices::TIERS.iter().enumerate())
                .map(|(tier, (_, high))| {
                    let word = Need::Setting(price_word(check.hash, tier));
                    Ok(Need::All(vec![word, ctx.wallet(*high)?]))
                })
                .collect::<Result<_>>()?,
        ),
        Some((seller, vanilla)) => {
            let asking = ctx.prices_on(ctx.prices.of(seller));
            ctx.wallet(asking.of(check.hash, vanilla))?
        }
        None => match shops::offering(check.hash) {
            Some(rupees) => ctx.wallet(rupees)?,
            None => return Ok(None),
        },
    };
    Ok(Some(added!(
        "a wallet for its price",
        "rules::Ctx::wallet",
        None,
        need
    )))
}

/// Who sells `check` and what its replaced sale asked: a shop slot, a
/// scrub or a merchant. `None` for a check nobody prices.
pub(crate) fn sale(check: &ItemCheck, slot: Option<&shops::Slot>) -> Option<(Seller, i32)> {
    match (slot, scrubs::of(check), gifts::sale_price(check.hash)) {
        (Some(slot), ..) => Some((Seller::Shop, slot.vanilla)),
        (_, Some(scrub), _) => Some((Seller::Scrub, scrub.vanilla)),
        (.., Some(vanilla)) => Some((Seller::Merchant, vanilla)),
        _ => None,
    }
}

/// The word naming check `hash`'s price tier ([`prices::TIERS`]), which an
/// Archipelago world sets once it has rolled the price.
pub fn price_word(hash: u64, tier: usize) -> String {
    format!("price@{hash}={tier}")
}

/// Its kind's word: a scrub's `stun-scrub`, a beehive's, or what breaks
/// a pot, a crate, a small rock or grass (its kind row, from the damage
/// model). A room rule measured what breaks those from where Link stands
/// and what hits a gold skulltula, which the kind's blanket word would
/// only narrow. It measures reaching a boulder or a beehive, not
/// lifting or knocking it down, so their words stand.
pub(super) fn kind(
    book: &Book,
    ctx: &Ctx,
    check: &ItemCheck,
    rule: Option<&CheckEntry>,
) -> Result<Option<Added>> {
    let derived = pickups::broken(&check.holder) && breaks::modeled(&check.holder);
    let measured = rule.is_some_and(|r| r.room)
        && !pickups::seats::holds(check)
        && (derived || !pickups::lifted(check))
        && !pickups::HIVES.holds(check);
    let (word, code) = match scrubs::of(check) {
        Some(_) => (Some(STUN_SCRUB.to_owned()), "scrubs::of"),
        None if measured => (None, ""),
        None if derived => {
            let hash = murmur3(check.holder.as_bytes());
            let row = book.kinds.iter().find(|k| k.hash == hash);
            (row.map(|k| k.needs.clone()), "damage::breaks")
        }
        None => (
            pickups::kind_of(check)
                .and_then(|k| k.needs)
                .map(str::to_owned),
            "pickups::kind_of",
        ),
    };
    let Some(word) = word.filter(|w| w != ALWAYS) else {
        return Ok(None);
    };
    let need = book.resolve(&word, ctx)?;
    Ok(Some(added!("its kind's word", code, Some(word), need)))
}

/// What its dungeon's doors and quests ask: small keys, by the rule of
/// its part at `at` where its dungeon's are derived, the carpenters'
/// quest, a puzzle's silver rupees. With no place (dev mode's card), the
/// small keys are the hand table's.
pub(super) fn keys(
    book: &Book,
    ctx: &Ctx,
    check: &ItemCheck,
    at: Option<(&super::rooms::RoomPlaces, &super::Place)>,
) -> Result<Vec<Added>> {
    let derived = at.map(|(rooms, place)| super::worst::small_keys(book, rooms, place, ctx));
    // Past a boss door, the door asked them.
    let past = at.is_some_and(|(rooms, (place, _))| super::doorways::past(rooms, place));
    let small = match derived.transpose()?.flatten() {
        _ if past => None,
        Some(_) if keys::keeps_own_key(check, ctx) => None,
        Some(rule) => rule.map(|n| added!("small keys", "logic::worst::small_keys", None, n)),
        None => keys::dungeon_need(check, ctx)
            .map(|n| added!("small keys", "keys::dungeon_need", None, n)),
    };
    let carpenters =
        crate::carpenters::logic::check_need(book, ctx, check.hash, &check.item)?.map(|n| {
            added!(
                "the carpenters' quest",
                "carpenters::logic::check_need",
                None,
                n
            )
        });
    let silver = silver::need_behind(|p| p.behind(check), ctx)
        .map(|n| added!("silver rupees", "silver::need_behind", None, n));
    Ok([small, carpenters, silver].into_iter().flatten().collect())
}
