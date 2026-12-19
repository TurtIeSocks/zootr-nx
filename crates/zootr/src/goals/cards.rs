//! A goal as the Settings builder shows it: cards, each an `and` of what
//! its grid holds, the cards joined by `or`. Only this module turns cards
//! into goal text and back, so the app never writes a goal word. See
//! `docs/superpowers/specs/2026-12-18-goal-builder-design.md`.

use std::collections::BTreeMap;

use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

use super::counted::{Counted, HEARTS, counted};
use super::{Goal, Part};
use crate::inventory::{below, pickups};
use crate::known::Name;
use crate::rules::vocab;
use crate::starting::WORDS;

/// The most cards a goal opens as. One that needs more, an `N of` a
/// written list spread out, shows read-only.
pub const MOST_CARDS: usize = 8;

/// The groups a card counts, each a stepper in the grid, in the order a
/// card's words name them. The `dungeons` group is the bosses again.
pub const STEPPED: [&str; 6] = [
    "rewards",
    "medallions",
    "stones",
    "songs",
    "bottles",
    "bosses",
];

/// One card: an `and` of all it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GoalCard {
    /// Each starting inventory word held and its count, a tier with each
    /// tier below it as the starting inventory holds them. The stones and
    /// medallions too, which a new game can't start with.
    pub items: BTreeMap<String, i32>,
    /// The bosses beaten, by rule word (`beat:gohma`).
    pub bosses: Vec<String>,
    /// How many of each group in [`STEPPED`] must hold. 0 is off.
    pub groups: BTreeMap<String, u32>,
    /// The hearts Link must have, pieces' included. 0 is off.
    pub hearts: u32,
}

/// A card with its words.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ShownCard {
    pub card: GoalCard,
    /// The card in plain words ([`Goal::reads`]).
    pub reads: String,
    /// What it holds that the seed's settings leave out, by the grid's
    /// labels. The seed won't build while any is.
    pub left_out: Vec<String>,
    /// Its picks as the grid draws them, the card's icons.
    pub held: Vec<crate::inventory::Cell>,
}

/// A goal's text as the builder opens it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind")]
pub enum GoalCards {
    Cards {
        cards: Vec<ShownCard>,
    },
    /// A goal the cards can't show: its words, or why it doesn't read.
    ReadOnly {
        reads: String,
        why: String,
    },
}

/// `text` as cards. Blank text is no cards.
pub fn cards(text: &str) -> GoalCards {
    let read_only = |reads: String, why: String| GoalCards::ReadOnly { reads, why };
    if text.trim().is_empty() {
        return GoalCards::Cards { cards: vec![] };
    }
    let goal = match Goal::parse(text) {
        Ok(goal) => goal,
        Err(e) => return read_only(text.trim().into(), format!("{e:#}")),
    };
    match spread(&goal.part) {
        Ok(cards) => GoalCards::Cards {
            cards: cards.into_iter().map(shown).collect(),
        },
        Err(e) => read_only(goal.reads(), format!("{e:#}")),
    }
}

/// `card` with its words, nothing left out yet.
fn shown(card: GoalCard) -> ShownCard {
    let reads = (card_text(&card).and_then(|t| Goal::parse(&t)))
        .map_or_else(|e| format!("{e:#}"), |g| g.reads());
    ShownCard {
        card,
        reads,
        left_out: vec![],
        held: vec![],
    }
}

/// The goal text `cards` make: each card's words joined by `and`, the
/// cards by `or`.
pub fn text(cards: &[GoalCard]) -> Result<String> {
    let each: Vec<String> = cards.iter().map(card_text).collect::<Result<_>>()?;
    Ok(match each.len() {
        1 => each[0].clone(),
        _ => (each.iter())
            .map(|t| match t.contains(" and ") {
                true => format!("({t})"),
                false => t.clone(),
            })
            .collect::<Vec<_>>()
            .join(" or "),
    })
}

/// One card's words: its groups, then its items in the grid's order, each
/// line by its top tier, then its bosses.
fn card_text(card: &GoalCard) -> Result<String> {
    let groups = (STEPPED.iter()).filter_map(|g| {
        card.groups
            .get(*g)
            .filter(|&&n| n > 0)
            .map(|n| format!("{n} of {g}"))
    });
    let held: Vec<(&str, &Name)> = (WORDS.iter())
        .filter(|(w, _)| card.items.get(*w).is_some_and(|&n| n > 0))
        .map(|&(w, a)| (w, a))
        .collect();
    let under: Vec<&Name> = held.iter().flat_map(|(_, a)| below(a)).collect();
    let mut items = Vec::new();
    for &(word, _) in held.iter().filter(|(_, a)| !under.contains(a)) {
        let Some(rule) = rule_word(word) else {
            bail!("a goal can't ask for {word}");
        };
        items.push(match card.items[word] {
            1 => format!("item:{rule}"),
            n => format!("item:{rule}*{n}"),
        });
    }
    let hearts = (card.hearts > 0).then(|| format!("{HEARTS}*{}", card.hearts));
    let bosses = card.bosses.iter().cloned();
    let words: Vec<String> = groups.chain(items).chain(hearts).chain(bosses).collect();
    ensure!(!words.is_empty(), "a card with nothing in it");
    Ok(words.join(" and "))
}

/// The rule word, without `item:`, a goal names starting inventory word
/// `word` by: the same word, else the one for its actor.
pub fn rule_word(word: &str) -> Option<&'static str> {
    let (start, actor) = WORDS.iter().find(|(w, _)| *w == word)?;
    let same = vocab::ITEMS.iter().find(|(w, _)| *w == word);
    let held = |n: &Name| n == *actor || pickups::grid_actor(n.get()) == Some(*actor);
    let rule = same.or_else(|| vocab::ITEMS.iter().find(|(_, n)| held(n)));
    // An item the rules have no word for goes by its starting inventory
    // word, which a goal reads by its actor.
    let named = || crate::rules::names_held(actor.get()).then_some(*start);
    rule.map(|(w, _)| *w).or_else(named)
}

/// The starting inventory word for rule word `rule` (without `item:`).
fn start_word(rule: &str) -> Option<&'static str> {
    if let Some((w, _)) = WORDS.iter().find(|(w, _)| *w == rule) {
        return Some(w);
    }
    let (_, name) = vocab::ITEMS.iter().find(|(w, _)| *w == rule)?;
    let held = pickups::grid_actor(name.get()).unwrap_or(name);
    WORDS.iter().find(|(_, a)| *a == held).map(|(w, _)| *w)
}

/// `part` as an `or` of cards, each an `and`.
fn spread(part: &Part) -> Result<Vec<GoalCard>> {
    let cards = match part {
        Part::Word(word) => vec![word_card(word)?],
        Part::Any(parts) => {
            let mut out = Vec::new();
            for p in parts {
                out.extend(spread(p)?);
                capped(out.len())?;
            }
            out
        }
        Part::All(parts) => {
            let mut out = vec![GoalCard::default()];
            for p in parts {
                let each = spread(p)?;
                capped(out.len() * each.len())?;
                out = (out.iter())
                    .flat_map(|a| each.iter().map(move |b| joined(a, b)))
                    .collect();
            }
            out
        }
        Part::AtLeast {
            n, group: Some(g), ..
        } => {
            let g = if g == "dungeons" {
                "bosses"
            } else {
                g.as_str()
            };
            let mut card = GoalCard::default();
            card.groups.insert(g.into(), *n as u32);
            vec![card]
        }
        Part::AtLeast { n, parts, .. } => {
            let mut picks = Vec::new();
            combos(*n, parts, &mut Vec::new(), &mut picks)?;
            let any = picks.into_iter().map(Part::All).collect();
            return spread(&Part::Any(any));
        }
    };
    capped(cards.len())?;
    Ok(cards)
}

/// Fails past [`MOST_CARDS`].
fn capped(n: usize) -> Result<()> {
    ensure!(n <= MOST_CARDS, "it opens as more than {MOST_CARDS} cards");
    Ok(())
}

/// Every way to pick `n` of `parts`, into `out`, failing once past
/// [`MOST_CARDS`].
fn combos(
    n: usize,
    parts: &[Part],
    picked: &mut Vec<Part>,
    out: &mut Vec<Vec<Part>>,
) -> Result<()> {
    if n == 0 {
        out.push(picked.clone());
        return capped(out.len());
    }
    for i in 0..parts.len() {
        if parts.len() - i < n {
            break;
        }
        picked.push(parts[i].clone());
        combos(n - 1, &parts[i + 1..], picked, out)?;
        picked.pop();
    }
    Ok(())
}

/// The card one word makes.
fn word_card(word: &str) -> Result<GoalCard> {
    let mut card = GoalCard::default();
    if word.starts_with("beat:") {
        card.bosses.push(word.into());
        return Ok(card);
    }
    if let Some(c) = counted(word) {
        match c {
            // Slot k filled is k bottles.
            Counted::Slot(i) => _ = card.groups.insert("bottles".into(), i as u32 + 1),
            Counted::Hearts(n) => card.hearts = n.max(0) as u32,
            Counted::Pieces(_) => bail!("the grid has no cell for `{word}`"),
        }
        return Ok(card);
    }
    let rule = word.strip_prefix("item:").unwrap_or(word);
    let (rule, n) = match rule.split_once('*') {
        Some((r, n)) => (r, n.parse::<i32>()?),
        None => (rule, 1),
    };
    let Some(start) = start_word(rule) else {
        bail!("the grid has no cell for `{rule}`");
    };
    let mut held = crate::starting::Start::default();
    match held.add(start, n) {
        Ok(()) => card.items = held.0,
        // A stone or medallion, which a new game can't start with.
        Err(_) => _ = card.items.insert(start.into(), n),
    }
    Ok(card)
}

/// Both cards' asks in one: the larger count or `N`, every boss.
fn joined(a: &GoalCard, b: &GoalCard) -> GoalCard {
    let mut out = a.clone();
    for (w, &n) in &b.items {
        let have = out.items.entry(w.clone()).or_default();
        *have = (*have).max(n);
    }
    for boss in &b.bosses {
        if !out.bosses.contains(boss) {
            out.bosses.push(boss.clone());
        }
    }
    for (g, &n) in &b.groups {
        let have = out.groups.entry(g.clone()).or_default();
        *have = (*have).max(n);
    }
    out.hearts = out.hearts.max(b.hearts);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(text: &str) -> Vec<GoalCard> {
        match cards(text) {
            GoalCards::Cards { cards } => cards.into_iter().map(|c| c.card).collect(),
            other => panic!("{text}: {other:?}"),
        }
    }

    fn round_trip(text: &str) -> String {
        super::text(&opened(text)).unwrap()
    }

    #[test]
    fn the_presets_and_a_mixed_goal_round_trip() {
        for text in [
            "6 of medallions",
            "9 of rewards",
            "8 of bosses",
            "item:gold-skulltula-token*50",
            "2 of stones and item:zora-sapphire",
        ] {
            assert_eq!(round_trip(text), text);
        }
    }

    #[test]
    fn dungeons_count_as_the_bosses() {
        assert_eq!(round_trip("3 of dungeons"), "3 of bosses");
    }

    #[test]
    fn an_or_opens_as_a_card_each_and_an_and_spreads_over_it() {
        let cards = opened("item:longshot and (beat:gohma or 6 of medallions)");
        assert_eq!(cards.len(), 2);
        assert_eq!(
            text(&cards).unwrap(),
            "(item:longshot and beat:gohma) or (6 of medallions and item:longshot)"
        );
    }

    #[test]
    fn a_tier_writes_only_its_top() {
        let cards = opened("item:longshot");
        assert_eq!(cards[0].items.get("hookshot"), Some(&1));
        assert_eq!(text(&cards).unwrap(), "item:longshot");
    }

    #[test]
    fn a_written_list_spreads_until_it_passes_the_cap() {
        assert_eq!(
            opened("2 of (beat:gohma, beat:barinade, item:lens-of-truth)").len(),
            3
        );
        let many = "3 of (beat:gohma, beat:barinade, beat:morpha, beat:volvagia, beat:twinrova)";
        match cards(many) {
            GoalCards::ReadOnly { why, .. } => assert!(why.contains("more than 8 cards"), "{why}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn text_that_doesnt_read_opens_read_only_with_its_error() {
        assert!(matches!(cards("6 of"), GoalCards::ReadOnly { .. }));
        assert_eq!(cards("  "), GoalCards::Cards { cards: vec![] });
    }

    #[test]
    fn an_empty_card_is_refused() {
        assert!(text(&[GoalCard::default()]).is_err());
    }

    #[test]
    fn every_word_a_card_writes_opens_as_that_card() {
        for (word, _) in WORDS {
            let Some(rule) = rule_word(word) else {
                continue;
            };
            let text = format!("item:{rule}");
            let back = round_trip(&text);
            assert!(Goal::parse(&back).is_ok(), "{word}: {back}");
        }
    }
}
