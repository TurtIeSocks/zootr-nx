//! A goal as the Settings builder shows it: cards, each an `and` of what
//! its grid holds, the cards joined by `or`. Only this module turns cards
//! into goal text and back, so the app never writes a goal word. See
//! `docs/superpowers/specs/2026-12-18-goal-builder-design.md`.

use std::collections::BTreeMap;

use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

use super::counted::{Counted, HEARTS, counted};
use super::{Goal, Part};
use crate::grid::below;
use crate::known::ItemName;
use crate::vocab::Item;

/// The most cards a goal opens as. One that needs more, an `N of` a
/// written list spread out, shows read-only.
pub const MOST_CARDS: usize = 8;

/// A group a card counts. Goals' `dungeons` is the bosses again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Rewards,
    Medallions,
    Stones,
    Songs,
    Bottles,
    Bosses,
}

impl Group {
    /// The word a goal names the group by.
    pub fn word(self) -> &'static str {
        match self {
            Self::Rewards => "rewards",
            Self::Medallions => "medallions",
            Self::Stones => "stones",
            Self::Songs => "songs",
            Self::Bottles => "bottles",
            Self::Bosses => "bosses",
        }
    }
}

/// Every group, each a stepper in the grid, in the order a card's words
/// name them.
pub const STEPPED: [Group; 6] = [
    Group::Rewards,
    Group::Medallions,
    Group::Stones,
    Group::Songs,
    Group::Bottles,
    Group::Bosses,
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

/// A goal's text as the builder opens it.
#[derive(Clone, Debug, PartialEq)]
pub enum Opened {
    Cards(Vec<GoalCard>),
    /// A goal the cards can't show: its words, or why it doesn't read.
    ReadOnly {
        reads: String,
        why: String,
    },
}

/// `text` as cards. Blank text is no cards.
pub fn cards(text: &str) -> Opened {
    let read_only = |reads: String, why: String| Opened::ReadOnly { reads, why };
    if text.trim().is_empty() {
        return Opened::Cards(vec![]);
    }
    let goal = match Goal::parse(text) {
        Ok(goal) => goal,
        Err(e) => return read_only(text.trim().into(), format!("{e:#}")),
    };
    match spread(&goal.part) {
        Ok(cards) => Opened::Cards(cards),
        Err(e) => read_only(goal.reads(), format!("{e:#}")),
    }
}

impl GoalCard {
    /// The card in plain words ([`Goal::reads`]), or why it has none.
    pub fn reads(&self) -> String {
        (card_text(self).and_then(|t| Goal::parse(&t)))
            .map_or_else(|e| format!("{e:#}"), |g| g.reads())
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
    for (g, &n) in &card.groups {
        let known = STEPPED.iter().any(|s| s.word() == g);
        ensure!(n == 0 || known, "a goal can't ask for {g}");
    }
    for (w, &n) in &card.items {
        let known = Item::all_slots().any(|(i, _)| i.word() == w);
        ensure!(n <= 0 || known, "a goal can't ask for {w}");
    }
    let groups = STEPPED.iter().filter_map(|group| {
        let g = group.word();
        card.groups
            .get(g)
            .filter(|&&n| n > 0)
            .map(|n| format!("{n} of {g}"))
    });
    let held: Vec<(Item, &ItemName)> = Item::all_slots()
        .filter(|(i, _)| card.items.get(i.word()).is_some_and(|&n| n > 0))
        .collect();
    let under: Vec<&ItemName> = held.iter().flat_map(|(_, a)| below(a)).collect();
    let mut items = Vec::new();
    for &(item, _) in held.iter().filter(|(_, a)| !under.contains(a)) {
        let Some(rule) = rule_item(item) else {
            bail!("a goal can't ask for {item}");
        };
        items.push(match card.items[item.word()] {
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

/// The item a goal names `item` of the starting inventory by, as
/// `item:<word>`: itself where the rules know it, else the one its slot
/// holds.
pub fn rule_item(item: Item) -> Option<Item> {
    let slot = item.slot()?;
    let known = item.held().map(|_| item);
    let fills = |n: &ItemName| n == slot || crate::starting::cell_actor(n) == Some(slot);
    let filled = || Item::all_held().find(|(_, n)| fills(n)).map(|(i, _)| i);
    // An item the rules don't know goes by its own word, which a goal
    // reads by its slot.
    let named = || crate::rules::names_held(slot.get()).then_some(item);
    known.or_else(filled).or_else(named)
}

/// The starting inventory's item for `rule`, one a rule names.
fn start_item(rule: Item) -> Option<Item> {
    if rule.slot().is_some() {
        return Some(rule);
    }
    let name = rule.held()?;
    Item::from_slot(crate::starting::cell_actor(name).unwrap_or(name))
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
                Group::Bosses.word()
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
            Counted::Slot(i) => {
                _ = card
                    .groups
                    .insert(Group::Bottles.word().into(), i as u32 + 1)
            }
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
    let Some(start) = Item::from_word(rule).and_then(start_item) else {
        bail!("the grid has no cell for `{rule}`");
    };
    let mut held = crate::starting::Start::default();
    match held.add(start, n) {
        Ok(()) => card.items = held.0,
        // A stone or medallion, which a new game can't start with.
        Err(_) => _ = card.items.insert(start.word().into(), n),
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
            Opened::Cards(cards) => cards,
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
    fn a_card_steps_every_group_of_the_language_but_dungeons() {
        let mut groups: Vec<&str> = (crate::lang::GROUPS.iter())
            .map(|&(name, _)| name)
            .filter(|&name| name != "dungeons")
            .collect();
        let mut stepped = STEPPED.map(Group::word);
        groups.sort_unstable();
        stepped.sort_unstable();
        assert_eq!(groups, stepped);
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
            Opened::ReadOnly { why, .. } => assert!(why.contains("more than 8 cards"), "{why}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn text_that_doesnt_read_opens_read_only_with_its_error() {
        assert!(matches!(cards("6 of"), Opened::ReadOnly { .. }));
        assert_eq!(cards("  "), Opened::Cards(vec![]));
    }

    #[test]
    fn an_empty_card_is_refused() {
        assert!(text(&[GoalCard::default()]).is_err());
    }

    #[test]
    fn a_count_the_words_cant_say_is_refused() {
        let card = |groups: &[(&str, u32)], items: &[(&str, i32)]| GoalCard {
            groups: groups.iter().map(|&(g, n)| (g.into(), n)).collect(),
            items: items.iter().map(|&(w, n)| (w.into(), n)).collect(),
            hearts: 3,
            ..Default::default()
        };
        assert!(text(&[card(&[("dungeons", 2)], &[])]).is_err());
        assert!(text(&[card(&[], &[("fake-item", 1)])]).is_err());
        assert!(text(&[card(&[("dungeons", 0)], &[("fake-item", 0)])]).is_ok());
    }

    #[test]
    fn every_word_a_card_writes_opens_as_that_card() {
        for (item, _) in Item::all_slots() {
            let Some(rule) = rule_item(item) else {
                continue;
            };
            let text = format!("item:{rule}");
            let back = round_trip(&text);
            assert_eq!(opened(&back), opened(&text), "{item}: {back}");
        }
    }
}
