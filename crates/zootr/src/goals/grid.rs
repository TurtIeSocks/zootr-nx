//! The goal builder's grid: the starting inventory's, plus the stones and
//! medallions a new game can't start with and a section of bosses. A
//! clicked cell is required. See
//! `docs/superpowers/specs/2026-12-18-goal-builder-design.md`.

use anyhow::{Context, Result};
use zootr_logic::lang;

use super::cards::{GoalCard, rule_word};
use crate::gamedata::GameData;
use crate::inventory::{self, Cell, Glyph, Intent, Inventory, Placement, Pouch, Section};
use crate::known::Name;
use crate::save_editor::ItemsView;
use crate::starting::{BARRED, Start, WORDS};

/// Why a cell with no goal word is locked.
pub const NO_WORD: &str = "A goal can't ask for this";

/// The bosses a card can ask beaten, each drawn as its soul.
fn bosses() -> Vec<(&'static str, &'static crate::souls::Soul)> {
    let words = lang::group("bosses").unwrap_or_default();
    words.into_iter().zip(&crate::souls::SOULS).collect()
}

/// The starting inventory word for grid actor `actor`.
fn word_of(actor: &Name) -> Option<&'static str> {
    WORDS.iter().find(|(_, a)| *a == actor).map(|(w, _)| *w)
}

/// Whether grid cell `at` is a stone's or a medallion's, which the card
/// holds itself.
fn quest(at: usize) -> Option<&'static str> {
    let tiers = inventory::tiers_at(at);
    let first = tiers.first()?;
    let barred = inventory::section(first).is_some_and(|s| BARRED.contains(&s));
    barred.then(|| word_of(first)).flatten()
}

/// What of `card` a new game can start with, for the starting
/// inventory's grid.
fn start(card: &GoalCard) -> Start {
    let held = card.items.iter().filter(|(w, _)| {
        let actor = WORDS.iter().find(|(x, _)| x == w).map(|(_, a)| *a);
        !actor.is_some_and(|a| inventory::section(a).is_some_and(|s| BARRED.contains(&s)))
    });
    Start(held.map(|(w, &n)| (w.clone(), n)).collect())
}

/// `card` on the grid. `barred` holds the words the settings keep out and
/// why, as the starting inventory takes them.
pub fn view(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
    card: &GoalCard,
    barred: &[(&str, String)],
) -> Result<ItemsView> {
    let mut view = crate::starting::view(gd, inv, pouch, &start(card), &[], barred)?;
    let n = inv.cells().len();
    view.cells.truncate(n);
    view.caps.truncate(n);
    view.staged.truncate(n);
    view.locked.truncate(n);
    (view.sections.iter_mut())
        .filter(|p| BARRED.contains(&p.section))
        .for_each(|p| p.shown = true);
    let no_word = view.bars.len() as u32;
    view.bars.push(NO_WORD.into());
    for at in 0..n {
        if let Some(word) = quest(at) {
            view.cells[at].tier = u8::from(card.items.get(word).is_some_and(|&h| h > 0));
            continue;
        }
        let tiers = inventory::tiers_at(at);
        let worded = tiers
            .iter()
            .all(|a| word_of(a).and_then(rule_word).is_some());
        if !tiers.is_empty() && !worded && view.locked[at].is_none() {
            view.locked[at] = Some(no_word);
        }
    }
    view.sections.push(Placement {
        section: Section::Bosses,
        column: 1,
        width: 4,
        shown: true,
    });
    for (word, soul) in bosses() {
        let label = soul.english.trim_end_matches("'s Soul").to_string();
        view.cells.push(Cell {
            section: Section::Bosses,
            label,
            icon: soul.name.into(),
            glyph: Glyph::Soul,
            tier: u8::from(card.bosses.iter().any(|b| b == word)),
            tiers: 1,
            count: None,
            row: None,
            hidden: false,
        });
        view.caps.push(None);
        view.staged.push(false);
        view.locked.push(None);
    }
    Ok(view)
}

/// `card` after a click on cell `at`: a grid cell, or a boss after them.
pub fn click(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
    card: &GoalCard,
    at: usize,
    intent: Intent,
) -> Result<GoalCard> {
    let mut out = card.clone();
    if let Some(i) = at.checked_sub(inv.cells().len()) {
        let (word, _) = *bosses().get(i).context("no such boss")?;
        match out.bosses.iter().position(|b| b == word) {
            Some(i) => _ = out.bosses.remove(i),
            None => out.bosses.push(word.into()),
        }
        return Ok(out);
    }
    if let Some(word) = quest(at) {
        if out.items.remove(word).is_none() {
            out.items.insert(word.into(), 1);
        }
        return Ok(out);
    }
    let after = crate::starting::click(gd, inv, pouch, &start(card), at, intent)?;
    out.items.retain(|w, _| quest_word(w));
    out.items.extend(after.0);
    Ok(out)
}

/// Whether `word` is a stone's or a medallion's.
fn quest_word(word: &str) -> bool {
    let actor = WORDS.iter().find(|(w, _)| *w == word).map(|(_, a)| *a);
    actor.is_some_and(|a| inventory::section(a).is_some_and(|s| BARRED.contains(&s)))
}

/// The labels of what `view`'s card holds that the settings leave out.
pub fn left_out(view: &ItemsView) -> Vec<String> {
    let bars = view.bars.len().saturating_sub(1) as u32;
    let held = |c: &Cell| c.tier > 0 || c.count.is_some_and(|n| n > 0);
    (view.cells.iter().zip(&view.locked))
        .filter(|(c, lock)| held(c) && (c.hidden || lock.is_some_and(|l| l < bars)))
        .map(|(c, _)| c.label.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::goals::cards::text;

    /// The grid, read from the dump, and a pouch for default settings.
    fn grid() -> Option<(GameData, Inventory, Pouch)> {
        let romfs = dev_dump()?;
        let inv = Inventory::new(&romfs).unwrap();
        let gd = crate::inventory::with_ours(&romfs).unwrap();
        let pouch = Pouch::load(&romfs).unwrap();
        Some((gd, inv, pouch))
    }

    fn at(view: &ItemsView, label: &str) -> usize {
        (view.cells.iter().position(|c| c.label == label)).unwrap_or_else(|| panic!("no {label}"))
    }

    #[test]
    fn a_stone_a_tier_and_a_boss_click_into_one_card() {
        let Some((gd, inv, pouch)) = grid() else {
            return;
        };
        let view = view(&gd, &inv, &pouch, &GoalCard::default(), &[]).unwrap();
        let mut card = GoalCard::default();
        for label in ["Zora Sapphire", "Hookshot", "Gohma"] {
            card = click(&gd, &inv, &pouch, &card, at(&view, label), Intent::Up).unwrap();
        }
        card.groups.insert("stones".into(), 2);
        assert_eq!(
            text(&[card.clone()]).unwrap(),
            "2 of stones and item:hookshot and item:zora-sapphire and beat:gohma"
        );
        let shown = super::view(&gd, &inv, &pouch, &card, &[]).unwrap();
        assert_eq!(shown.cells[at(&shown, "Zora Sapphire")].tier, 1);
        assert_eq!(shown.cells[at(&shown, "Gohma")].tier, 1);
        let again = click(
            &gd,
            &inv,
            &pouch,
            &card,
            at(&view, "Zora Sapphire"),
            Intent::Up,
        );
        assert!(!again.unwrap().items.contains_key("zora-sapphire"));
    }
}
