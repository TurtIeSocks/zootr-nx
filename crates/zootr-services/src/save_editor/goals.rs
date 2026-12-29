//! The goal builder's grid: the starting inventory's, plus the stones and
//! medallions a new game can't start with and a section of bosses. A
//! clicked cell is required. See
//! `docs/superpowers/specs/2026-12-18-goal-builder-design.md`.

use anyhow::{Context, Result};
use serde::Serialize;
use zootr_logic::lang;

use super::{ItemsView, new_game};
use zootr_edits::inventory::{Cell, Glyph, Intent, Inventory, Placement};
use zootr_game::gamedata::GameData;
use zootr_game::known::item;
use zootr_ids::grid;
use zootr_ids::grid::Section;
use zootr_ids::pouch::Pouch;
use zootr_ids::settings::{Setting, Settings};
use zootr_ids::starting::{BARRED, BASE_HEARTS, MOST_HEARTS, Start};
use zootr_ids::vocab::Item;
use zootr_logic::goals::{GoalCard, Group, STEPPED, rule_item};

/// Why a cell with no goal word is locked.
pub const NO_WORD: &str = "A goal can't ask for this";

/// A group's stepper: "any N of the `of`", on `section`'s header.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GoalStep {
    pub group: String,
    pub section: Section,
    /// How many the group holds.
    pub of: u32,
}

/// A card with its words.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ShownCard {
    pub card: GoalCard,
    /// The card in plain words ([`zootr_logic::goals::Goal::reads`]).
    pub reads: String,
    /// What it holds that the seed's settings leave out, by the grid's
    /// labels. The seed won't build while any is.
    pub left_out: Vec<String>,
    /// Its picks as the grid draws them, the card's icons.
    pub held: Vec<Cell>,
}

impl ShownCard {
    /// `card` as `view`, its grid ([`view`]), draws it.
    pub fn new(card: GoalCard, view: &ItemsView) -> Self {
        Self {
            reads: card.reads(),
            left_out: left_out(view),
            held: held(view),
            card,
        }
    }
}

/// A goal's text as the builder opens it ([`zootr_logic::goals::Opened`]).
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

/// Each group a card can count, on the header it sits on: `rewards`,
/// the stones and medallions together, above the stones.
pub fn steps() -> Vec<GoalStep> {
    let on = |g: Group| match g {
        Group::Rewards | Group::Stones => Section::Stones,
        Group::Medallions => Section::Medallions,
        Group::Songs => Section::Songs,
        Group::Bottles => Section::Inventory,
        Group::Bosses => Section::Bosses,
    };
    (STEPPED.iter())
        .map(|&g| GoalStep {
            group: g.word().into(),
            section: on(g),
            of: lang::group(g.word()).map_or(0, |w| w.len() as u32),
        })
        .collect()
}

/// `settings` with both goals at their defaults, to deal a card's grid
/// from: a goal being built may not parse yet, and the grid never reads
/// it.
pub fn dealing(settings: &Settings) -> Settings {
    let mut out = settings.clone();
    for id in [Setting::BridgeGoal, Setting::GanonsBossKeyGoal] {
        out.remove(id);
    }
    out
}

/// The bosses a card can ask beaten, each drawn as its soul.
fn bosses() -> Vec<(&'static str, &'static zootr_content::souls::Soul)> {
    let words = lang::group(Group::Bosses.word()).unwrap_or_default();
    words
        .into_iter()
        .zip(&zootr_content::souls::SOULS)
        .collect()
}

/// The stone or medallion grid cell `at` is, which the card holds itself.
fn quest(at: usize) -> Option<Item> {
    let tiers = grid::tiers_at(at);
    Item::from_slot(tiers.first()?).filter(|&i| is_quest(i))
}

/// Whether `item` is a stone or a medallion.
fn is_quest(item: Item) -> bool {
    let section = item.slot().and_then(grid::section);
    section.is_some_and(|s| BARRED.contains(&s))
}

/// Whether `word` is a stone's or a medallion's.
fn quest_word(word: &str) -> bool {
    Item::from_word(word).is_some_and(is_quest)
}

/// The bottle slot grid cell `at` draws, 0 to 4.
fn bottle_slot(at: usize) -> Option<usize> {
    let tiers = grid::tiers_at(at);
    let [tier] = tiers[..] else { return None };
    zootr_ids::bottles::FIELDS.iter().position(|f| *f == tier)
}

/// Whether grid cell `at` is the heart containers', which a card counts
/// as hearts.
fn hearts_cell(at: usize) -> bool {
    grid::tiers_at(at)[..] == [item::OBJ_HEART_CONTAINER]
}

/// `card` asking for `n` of `group`, none at 0.
fn with_group(mut card: GoalCard, group: Group, n: u32) -> GoalCard {
    let group = group.word();
    match n {
        0 => _ = card.groups.remove(group),
        n => _ = card.groups.insert(group.into(), n),
    }
    card
}

/// What of `card` a new game can start with, for the starting
/// inventory's grid.
fn start(card: &GoalCard) -> Start {
    let held = card.items.iter().filter(|(w, _)| !quest_word(w));
    Start(held.map(|(w, &n)| (w.clone(), n)).collect())
}

/// `card` on the grid. `barred` holds the items the settings keep out and
/// why, as the starting inventory takes them.
pub fn view(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
    card: &GoalCard,
    barred: &[(Item, String)],
) -> Result<ItemsView> {
    let mut view = new_game::items(gd, inv, pouch, &start(card), &[], barred)?;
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
    let bottles = card.groups.get(Group::Bottles.word()).copied();
    let bottles = bottles.unwrap_or(0);
    for at in 0..n {
        if let Some(i) = bottle_slot(at) {
            view.cells[at].tier = u8::from(bottles > i as u32);
            view.locked[at] = None;
            continue;
        }
        if hearts_cell(at) {
            let cell = &mut view.cells[at];
            cell.label = "Hearts".into();
            cell.count = Some(card.hearts as i32);
            view.caps[at] = Some(MOST_HEARTS);
            view.locked[at] = None;
            continue;
        }
        if let Some(item) = quest(at) {
            view.cells[at].tier = u8::from(card.items.get(item.word()).is_some_and(|&h| h > 0));
            continue;
        }
        let tiers = grid::tiers_at(at);
        // A tier with no starting word is one no click lands on.
        let items: Vec<_> = tiers.iter().filter_map(|a| Item::from_slot(a)).collect();
        let worded = !items.is_empty() && items.iter().all(|&i| rule_item(i).is_some());
        if !worded && view.locked[at].is_none() {
            view.locked[at] = Some(no_word);
        }
    }
    view.sections.push(Placement::new(Section::Bosses));
    for (word, soul) in bosses() {
        let label = soul.english.trim_end_matches("'s Soul").to_string();
        view.cells.push(Cell {
            section: Section::Bosses,
            label,
            icon: soul.name.to_string(),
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
    if let Some(i) = bottle_slot(at) {
        // A click asks for that many bottles, or one fewer on the last.
        let k = i as u32 + 1;
        let last = card.groups.get(Group::Bottles.word()) == Some(&k);
        return Ok(with_group(
            out,
            Group::Bottles,
            if last { k - 1 } else { k },
        ));
    }
    if hearts_cell(at) {
        let (n, base) = (card.hearts as i32, BASE_HEARTS);
        // A new game's hearts ask nothing: steps skip them.
        out.hearts = match intent {
            Intent::Up if n >= MOST_HEARTS => 0,
            Intent::Up => n.max(base) + 1,
            Intent::Down if n == 0 => MOST_HEARTS,
            Intent::Down if n - 1 <= base => 0,
            Intent::Down => n - 1,
            Intent::Count(c) if c <= base => 0,
            Intent::Count(c) => c.min(MOST_HEARTS),
        } as u32;
        return Ok(out);
    }
    if let Some(item) = quest(at) {
        if out.items.remove(item.word()).is_none() {
            out.items.insert(item.word().into(), 1);
        }
        return Ok(out);
    }
    let after = new_game::click(gd, inv, pouch, &start(card), at, intent)?;
    out.items.retain(|w, _| quest_word(w));
    out.items.extend(after.0);
    Ok(out)
}

/// Whether `cell` is picked.
fn picked(cell: &Cell) -> bool {
    cell.tier > 0 || cell.count.is_some_and(|n| n > 0)
}

/// What `view`'s card holds, its cells as the grid draws them.
fn held(view: &ItemsView) -> Vec<Cell> {
    view.cells.iter().filter(|c| picked(c)).cloned().collect()
}

/// The labels of what `view`'s card holds that the settings leave out.
fn left_out(view: &ItemsView) -> Vec<String> {
    let bars = view.bars.len().saturating_sub(1) as u32;
    (view.cells.iter().zip(&view.locked))
        .filter(|(c, lock)| picked(c) && (c.hidden || lock.is_some_and(|l| l < bars)))
        .map(|(c, _)| c.label.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::game::dev_dump;
    use zootr_ids::settings::Bridge;
    use zootr_logic::goals::cards_text as text;

    /// The grid, read from the dump, and a pouch for default settings.
    fn grid() -> Option<(GameData, Inventory, Pouch)> {
        let romfs = dev_dump()?;
        let inv = Inventory::new(&romfs).unwrap();
        let gd = zootr_edits::inventory::with_ours(&romfs).unwrap();
        let pouch = Pouch::load(&romfs).unwrap();
        Some((gd, inv, pouch))
    }

    fn at(view: &ItemsView, label: &str) -> usize {
        (view.cells.iter().position(|c| c.label == label)).unwrap_or_else(|| panic!("no {label}"))
    }

    #[test]
    fn each_boss_word_sits_with_its_own_soul() {
        let bosses = bosses();
        assert_eq!(bosses.len(), zootr_edits::inventory::BOSSES);
        for (word, soul) in bosses {
            let boss = soul.english.trim_end_matches("'s Soul");
            let slug = boss.to_lowercase().replace(' ', "-");
            assert_eq!(word, format!("beat:{slug}"));
        }
    }

    #[test]
    fn a_goal_that_doesnt_read_still_deals_the_grid() {
        use zootr_edits::start_edits::new_game;
        let settings: Settings = [
            (Setting::RainbowBridge, Bridge::Custom.into()),
            (Setting::BridgeGoal, "\"".into()),
        ]
        .into();
        assert!(new_game(&settings).is_err());
        new_game(&dealing(&settings)).unwrap();
    }

    #[test]
    fn every_group_steps_its_whole_size() {
        let of: Vec<u32> = steps().iter().map(|s| s.of).collect();
        assert_eq!(of, [9, 6, 3, 12, 5, 8]);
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
            text(std::slice::from_ref(&card)).unwrap(),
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
        assert!(!again.unwrap().items.contains_key(Item::ZoraSapphire.word()));
    }

    #[test]
    fn a_goal_can_ask_for_each_wallet() {
        let Some((gd, inv, mut pouch)) = grid() else {
            return;
        };
        let up = |pouch: &Pouch, card: &GoalCard| {
            let view = view(&gd, &inv, pouch, card, &[]).unwrap();
            let wallet = at(&view, "Wallet");
            assert_eq!(view.locked[wallet], None);
            click(&gd, &inv, pouch, card, wallet, Intent::Up).unwrap()
        };
        let asks = |card: &GoalCard| text(std::slice::from_ref(card)).unwrap();
        // The one every new game holds asks nothing.
        let adults = up(&pouch, &GoalCard::default());
        assert_eq!(asks(&adults), "item:adults-wallet");
        pouch.take_wallet();
        let kokiri = up(&pouch, &GoalCard::default());
        assert_eq!(asks(&kokiri), "item:kokiri-wallet");
        assert_eq!(asks(&up(&pouch, &kokiri)), "item:adults-wallet");
    }

    #[test]
    fn a_bottle_asks_that_many_and_hearts_step_past_a_new_games() {
        let Some((gd, inv, pouch)) = grid() else {
            return;
        };
        let card = GoalCard::default();
        let bottle = |k: usize| (0..inv.cells().len()).find(|&a| bottle_slot(a) == Some(k));
        let third = bottle(2).unwrap();
        let card = click(&gd, &inv, &pouch, &card, third, Intent::Up).unwrap();
        assert_eq!(text(std::slice::from_ref(&card)).unwrap(), "3 of bottles");
        let shown = view(&gd, &inv, &pouch, &card, &[]).unwrap();
        let lit: Vec<u8> = (0..5)
            .map(|k| shown.cells[bottle(k).unwrap()].tier)
            .collect();
        assert_eq!(lit, [1, 1, 1, 0, 0]);
        let card = click(&gd, &inv, &pouch, &card, third, Intent::Up).unwrap();
        assert_eq!(text(std::slice::from_ref(&card)).unwrap(), "2 of bottles");

        let hearts = at(&shown, "Hearts");
        assert!(shown.locked[hearts].is_none());
        let card = click(&gd, &inv, &pouch, &card, hearts, Intent::Up).unwrap();
        assert_eq!(card.hearts, 4);
        let card = click(&gd, &inv, &pouch, &card, hearts, Intent::Count(10)).unwrap();
        assert_eq!(
            text(std::slice::from_ref(&card)).unwrap(),
            "2 of bottles and item:hearts*10"
        );
        let card = click(&gd, &inv, &pouch, &card, hearts, Intent::Count(99)).unwrap();
        assert_eq!(card.hearts, MOST_HEARTS as u32);
        let card = click(&gd, &inv, &pouch, &card, hearts, Intent::Count(3)).unwrap();
        assert_eq!(card.hearts, 0);
    }
}
