//! What the solver adds to a check that no rule file says: whether its
//! holder is there, whose soul it rests on, what Link pays, its kind's
//! word, and the keys, the carpenters' quest and the silver rupees past its
//! doors. The world's build asks each piece here, and dev mode's card lists
//! them, each with the code that adds it.

use anyhow::{Result, ensure};
use oot_api::{Ability, Check};
use ounce_formats::murmur3;
use zootr_ids::dogs::Dog;
use zootr_ids::living::Soul;

use crate::checks::ItemCheck;
use crate::damage::breaks;
use crate::foes;
use crate::gamedata::got_item;
use crate::holders::gifts::{self, offering, offerings};
use crate::holders::{pickups, scrubs, shops};
use crate::keys;
use crate::npcs::{self, Npc, Rests};
use crate::prices::{self, Seller};
use crate::rules::defeat::DEFEAT;
use crate::rules::{ALWAYS, Book, CheckEntry, Ctx, Need, SourceRule, Takes, silver};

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
/// it adds them. `slots` are the shops' ([`shops::slots`]). `rooms` and
/// `places` are a built world's and where it has `check`: its doors and
/// quests ask what [`keys`] gives at each place, a line for each that
/// differs. At no place, they ask what it gives with none.
pub fn of(
    book: &Book,
    ctx: &Ctx,
    check: &ItemCheck,
    slots: &[shops::Slot],
    rooms: &super::rooms::RoomPlaces,
    places: &[&super::Place],
) -> Result<Vec<Added>> {
    let slot = shops::slot(slots, check.hash);
    let mut out: Vec<Added> = presence(check).into_iter().collect();
    out.extend(keeper(book, ctx, slot)?);
    out.extend(souls(book, ctx, &resting(check))?);
    out.extend(cost(ctx, check, slot)?);
    out.extend(kind(book, ctx, check, book.check(check.placement()))?);
    let ats: Vec<_> = match places {
        [] => vec![None],
        places => places.iter().map(|&p| Some((rooms, p))).collect(),
    };
    for at in ats {
        for a in keys(book, ctx, check, at)? {
            if !out.iter().any(|o| o.what == a.what && o.need == a.need) {
                out.push(a);
            }
        }
    }
    Ok(out)
}

/// The flag its holder needs to be there at all: the item itself when the
/// flag says Link has had one.
pub(super) fn presence(check: &ItemCheck) -> Option<Added> {
    let flag = &check.presence.as_ref().filter(|p| !p.negated)?.flag;
    let need = match got_item(flag) {
        Some(item) => Need::Items {
            actors: vec![item.to_owned()],
            count: 1,
        },
        None => Need::Flag(flag.clone()),
    };
    Some(added!(
        "its holder's presence flag",
        "checks::ItemCheck::presence",
        None,
        need
    ))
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

/// A soul a check or a vanilla source rests on.
pub(super) struct Rest {
    what: &'static str,
    code: &'static str,
    word: Ability,
    /// The rule that asks for it.
    pub needs: String,
}

impl Rest {
    pub fn person((npc, rests): (&Npc, &Rests)) -> Self {
        Self {
            what: "a person's soul",
            code: "npcs::NPCS",
            word: npc.soul.word,
            needs: rests.needs(npc.soul.word),
        }
    }

    fn own(what: &'static str, code: &'static str, soul: &Soul) -> Self {
        Self {
            what,
            code,
            word: soul.word,
            needs: soul.word.to_string(),
        }
    }
}

/// Each soul `check` rests on: the people's behind it, the lost dog's, and
/// a Gold Skulltula's, whose rule says how Link kills and takes it. Any
/// other enemy's check asks to `defeat` it, whichever the seed drew.
pub(super) fn resting(check: &ItemCheck) -> Vec<Rest> {
    let people = npcs::behind_check(check.placement()).map(Rest::person);
    let gold = pickups::SKULLTULAS.holds(check);
    let gold = gold.then(|| foes::soul_of(&check.holder)).flatten();
    let gold = gold.map(|soul| Rest::own("its own soul", "foes::FOES", soul));
    let dog = (check.placement() == Check::MarketLostDog.hash())
        .then(|| Rest::own("the lost dog's soul", "dogs::SOULS", Dog::Richard.soul()));
    people.chain(dog).chain(gold).collect()
}

/// What asking for each of `rests` adds.
pub(super) fn souls(book: &Book, ctx: &Ctx, rests: &[Rest]) -> Result<Vec<Added>> {
    let asked = rests.iter().map(|r| {
        let need = book.resolve(&r.needs, ctx)?;
        Ok(added!(r.what, r.code, Some(r.word.to_string()), need))
    });
    asked.collect()
}

/// The wallet for what Link pays there: what a shop slot, a scrub, a
/// merchant or a Great Fairy asks on this seed.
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
    let Some((seller, vanilla)) = sale(check, slot) else {
        return Ok(None);
    };
    let need = priced(ctx, check.hash, seller, vanilla)?;
    Ok(Some(added!(
        "a wallet for its price",
        "rules::Ctx::wallet",
        None,
        need
    )))
}

/// The wallet check `hash`'s price needs, `seller` asking it in place of
/// `vanilla`.
pub(super) fn priced(ctx: &Ctx, hash: u64, seller: Seller, vanilla: i32) -> Result<Need> {
    if !ctx.carried_prices {
        return ctx.wallet(ctx.prices_on(ctx.prices.of(seller)).of(hash, vanilla));
    }
    // Each player's world rolls the price: a word per check names its tier,
    // and each tier asks its wallet.
    let tiers = (prices::TIERS.iter().enumerate()).map(|(tier, (_, high))| {
        let word = Need::Setting(price_word(hash, tier));
        Ok(Need::All(vec![word, ctx.wallet(*high)?]))
    });
    Ok(Need::Any(tiers.collect::<Result<_>>()?))
}

/// The wallet a Great Fairy's fountain `source` asks for, when her gift
/// isn't a check: she asks her offering all the same. `None` for any other
/// source, and for a price Link's first wallet holds.
pub(super) fn fairy_pay(book: &Book, ctx: &Ctx, source: &SourceRule) -> Result<Option<Need>> {
    let Some((hash, vanilla)) = fairy_of(book, source) else {
        return Ok(None);
    };
    let pay = priced(ctx, hash, Seller::Fairy, vanilla)?;
    Ok((pay != Need::Always).then_some(pay))
}

/// The Great Fairy whose fountain `source` stands in, by its region: her
/// check's hash and offering. A source in no region stands in none (the
/// Requiem of Spirit beside the Colossus fountain).
fn fairy_of(book: &Book, source: &SourceRule) -> Option<(u64, i32)> {
    source.region.as_ref()?;
    offerings().find(|(hash, _)| {
        book.check(*hash).is_some_and(|e| {
            e.places.iter().any(|(p, _)| *p == source.place) && e.region == source.region
        })
    })
}

/// Who sells `check` and what its replaced sale asked: a shop slot, a
/// scrub, a merchant, or a Great Fairy's offering. `None` for a check
/// nobody prices.
pub fn sale(check: &ItemCheck, slot: Option<&shops::Slot>) -> Option<(Seller, i32)> {
    match (slot, scrubs::of(check), gifts::sale_price(check.hash)) {
        (Some(slot), ..) => Some((Seller::Shop, slot.vanilla)),
        (_, Some(scrub), _) => Some((Seller::Scrub, scrub.vanilla)),
        (.., Some(vanilla)) => Some((Seller::Merchant, vanilla)),
        _ => offering(check.hash).map(|rupees| (Seller::Fairy, rupees)),
    }
}

/// The word naming check `hash`'s price tier ([`prices::TIERS`]), which an
/// Archipelago world sets once it has rolled the price.
pub fn price_word(hash: u64, tier: usize) -> String {
    format!("price@{hash}={tier}")
}

/// Its kind's need as rule text, whatever its room measured: a scrub's
/// `stun-scrub`, what breaks a pot, a crate, a small rock, grass or a bush
/// (its kind row, from the damage model), else its pickup kind's word
/// (a beehive's, a tree's), an enemy's what beats it. With the code that works it out. `None` for a
/// kind that asks nothing past reaching it. Logic, `logic show` and the
/// map's card all read a check's kind need here (hand-owned places spec,
/// A1).
pub fn kind_need(book: &Book, check: &ItemCheck) -> Option<(String, &'static str)> {
    let (word, code) = match scrubs::of(check) {
        Some(_) => (Some(Ability::StunScrub.to_string()), "holders::scrubs::of"),
        // Whichever kind the seed drew there, and its soul.
        None if pickups::foes::holds(check) => (
            Some(format!("{DEFEAT}:{}", check.placement())),
            "rules::defeat",
        ),
        None if derived_kind(check) => {
            let hash = murmur3(&check.holder);
            let row = book.kinds.iter().find(|k| k.hash == hash);
            (row.map(|k| k.needs.clone()), "damage::breaks")
        }
        None => (
            pickups::kind_of(check)
                .and_then(|k| k.needs)
                .map(str::to_owned),
            "holders::pickups::kind_of",
        ),
    };
    word.filter(|w| w != ALWAYS).map(|w| (w, code))
}

/// Whether what breaks `check`'s holder is its kind row's, from the
/// damage model.
fn derived_kind(check: &ItemCheck) -> bool {
    pickups::broken(&check.holder) && breaks::modeled(&check.holder)
}

/// Its kind's word, by how its `rule` takes it ([`Takes`]). In a moved
/// place, a rule of its own replaces it, and a check without one takes it.
/// Elsewhere, a room rule measured what breaks a pot, a crate, a small
/// rock or grass from where Link stands and what hits a gold skulltula,
/// which the kind's blanket word would only narrow. It measures reaching
/// a boulder, a beehive, a butterfly or an enemy, not lifting, knocking it
/// down, turning it or beating it, so their words stand, as a scrub's does.
pub fn kind(
    book: &Book,
    ctx: &Ctx,
    check: &ItemCheck,
    rule: Option<&CheckEntry>,
) -> Result<Option<Added>> {
    let measured = |r: &CheckEntry| {
        r.room
            && scrubs::of(check).is_none()
            && !pickups::seats::holds(check)
            && (derived_kind(check) || !pickups::lifted(check))
            && !pickups::HIVES.holds(check)
            && !pickups::BUTTERFLIES.holds(check)
            && !pickups::foes::holds(check)
    };
    let takes = match rule {
        Some(r) if r.takes == Takes::Own => false,
        Some(r) if r.takes == Takes::Measured => !measured(r),
        _ => true,
    };
    let Some((word, code)) = kind_need(book, check).filter(|_| takes) else {
        return Ok(None);
    };
    let need = book.resolve(&word, ctx)?;
    Ok(Some(added!("its kind's word", code, Some(word), need)))
}

/// What its dungeon's doors and quests ask: its small keys
/// ([`small_keys`]), then what its quests do ([`quests`]).
pub(super) fn keys(
    book: &Book,
    ctx: &Ctx,
    check: &ItemCheck,
    at: Option<(&super::rooms::RoomPlaces, &super::Place)>,
) -> Result<Vec<Added>> {
    let small = small_keys(book, ctx, check, at)?;
    Ok(small.into_iter().chain(quests(book, ctx, check)?).collect())
}

/// The small keys its dungeon's doors ask, by the rule of its part at
/// `at` where its dungeon's are derived. With no place (a check no world
/// has anywhere), they are [`keys::dungeon_need`]'s: a hand table's
/// count, or every key.
pub(super) fn small_keys(
    book: &Book,
    ctx: &Ctx,
    check: &ItemCheck,
    at: Option<(&super::rooms::RoomPlaces, &super::Place)>,
) -> Result<Option<Added>> {
    let hand = || keys::dungeon_need(check, ctx);
    let own = keys::keeps_own_key(check, ctx);
    let by_hand =
        keys::dungeon_in(&check.area).is_some_and(|d| keys::by_hand(d, ctx.keys.setting()));
    let derived = at.map(|(rooms, place)| super::worst::small_keys(book, rooms, place, ctx, hand));
    // Past a boss door, the door asked them.
    let past = at.is_some_and(|(rooms, (place, _))| super::doorways::past(rooms, place));
    Ok(match derived.transpose()?.flatten() {
        _ if past => None,
        Some(_) if own && !by_hand => None,
        Some(rule) => rule.map(|n| added!("small keys", "logic::worst::small_keys", None, n)),
        None => hand().map(|n| added!("small keys", "keys::dungeon_need", None, n)),
    })
}

/// What its quests ask: the carpenters' quest, a puzzle's silver rupees,
/// Richard found.
pub(super) fn quests(book: &Book, ctx: &Ctx, check: &ItemCheck) -> Result<Vec<Added>> {
    let carpenters = super::carpenters::check_need(book, ctx, check.hash, &check.item)?.map(|n| {
        added!(
            "the carpenters' quest",
            "logic::carpenters::check_need",
            None,
            n
        )
    });
    let silver = silver::need_behind(|p| p.behind(check), ctx)
        .map(|n| added!("silver rupees", "rules::silver::need_behind", None, n));
    let dog = crate::dog_spots::check_need(ctx, check.hash)
        .map(|n| added!("the lost dog", "dog_spots::check_need", None, n));
    Ok([carpenters, silver, dog].into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::known::AreaName;

    use crate::settings::NewGame;
    use crate::world::Presence;

    /// A check of `holder`'s, and a room rule for it that takes its kind
    /// as `takes` does.
    fn held(holder: &str, takes: Takes) -> (ItemCheck, CheckEntry) {
        let check = ItemCheck {
            file: String::new(),
            area: AreaName::of(""),
            hash: 1,
            copy: None,
            holder: holder.to_owned(),
            item: crate::known::ItemName::of(""),
            filler: None,
            get_event: None,
            substitute: None,
            presence: None,
            watched: Default::default(),
            cleared: None,
            room: None,
        };
        let rule = CheckEntry {
            name: String::new(),
            needs: crate::rules::parse(ALWAYS).unwrap(),
            written: ALWAYS.to_owned(),
            parts: vec![],
            places: vec![],
            region: None,
            optional: true,
            room: true,
            takes,
            quest_gate_ok: None,
            origin: Default::default(),
        };
        (check, rule)
    }

    /// Two of Hyrule Field's Poes stand on the flag of a Hookshot had.
    #[test]
    fn a_holder_that_stands_once_an_item_is_had_asks_for_the_item() {
        let need = |flag: &str, negated| {
            let mut check = held("", Takes::Own).0;
            check.presence = Some(Presence {
                flag: flag.to_owned(),
                negated,
            });
            presence(&check).map(|a| a.need)
        };
        let item = Need::Items {
            actors: vec!["Item_Fake".into()],
            count: 1,
        };
        assert_eq!(need("IsGet.Item_Fake", false), Some(item));
        assert_eq!(need("IsGet.Item_Fake", true), None);
        assert_eq!(need("Fake", false), Some(Need::Flag("Fake".into())));
    }

    /// In a moved place, a check's own rule replaces its kind's need, and
    /// one without takes it. Elsewhere a room measured what breaks a pot,
    /// and not what knocks a beehive down (hand-owned places spec, A1).
    #[test]
    fn a_moved_places_check_takes_its_kinds_need_only_without_its_own() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let ctx = Ctx::unrolled(&NewGame::default());
        let word = |holder: &crate::known::ActorName, takes: Takes| {
            let (check, rule) = held(holder.get(), takes);
            kind(book, &ctx, &check, Some(&rule))
                .unwrap()
                .and_then(|a| a.word)
        };
        let hive = crate::known::actor::OBJ_KOKIRI_BEEHIVE_A_01;
        assert_eq!(word(hive, Takes::Own), None);
        assert_eq!(
            word(hive, Takes::Kind).as_deref(),
            Some(Ability::KnockDown.word())
        );
        assert_eq!(
            word(hive, Takes::Measured).as_deref(),
            Some(Ability::KnockDown.word())
        );
        let (check, _) = held(hive.get(), Takes::Kind);
        assert_eq!(
            kind_need(book, &check),
            Some((Ability::KnockDown.to_string(), "holders::pickups::kind_of"))
        );
        let pot = crate::known::actor::OBJ_POT_A_01;
        assert_eq!(word(pot, Takes::Measured), None);
        assert_eq!(word(pot, Takes::Own), None);
        let (check, _) = held(pot.get(), Takes::Kind);
        assert_eq!(
            word(pot, Takes::Kind),
            kind_need(book, &check).map(|(w, _)| w)
        );
    }
}
