//! The Inventory panel's grid: the save editor's own, run on a fresh
//! save with the start granted onto it.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use anyhow::Result;
use ounce_formats::Save;

use super::status::wallet_cap;
use super::{ItemsView, Opened};
use zootr_edits::inventory::{Cell, Glyph, Intent, Inventory};
use zootr_game::gamedata::GameData;
use zootr_game::known::{ItemName, field, item};
use zootr_game::saved::{self, MAX_HEARTS, RUPEES, Saved};
use zootr_game::savefile::{self, Edit};
use zootr_game::value;
use zootr_ids::grid::{self, Section};
use zootr_ids::pouch::Pouch;
use zootr_ids::starting::{BARRED, CONTAINERS, HEARTS, RUPEE_WORD, Start, item_of};
use zootr_ids::vocab::Item;

/// A new game's save, as far as the grid and the kept Status fields go:
/// every value they read, at its default in the grid's GameData (ours
/// included), holding what every new game holds (`Pouch::new_game_holds`).
/// Of our own items only those `pouch` deals (`Pouch::deals`).
fn fresh(gd: &GameData, inv: &Inventory, pouch: &Pouch) -> Result<Save> {
    let undealt: HashSet<u32> = (zootr_game::known::ours())
        .filter(|a| !pouch.deals(a))
        .flat_map(|a| inv.hashes_of(&a))
        .collect();
    let cells = (inv.cell_hashes(pouch).into_iter().flatten()).filter(|h| !undealt.contains(h));
    let ours = inv.gamedata();
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for hash in cells
        .chain([MAX_HEARTS, saved::HEARTS, RUPEES].map(Saved::id))
        .filter(|h| seen.insert(*h))
    {
        let (Some(kind), Some(entry)) = (ours.kind(hash), ours.entry(hash)) else {
            continue;
        };
        let Some(default) = entry.as_map()?.get(&**field::DEFAULT_VALUE) else {
            continue;
        };
        let Some(width) = ounce_formats::save_width(kind) else {
            continue;
        };
        let bytes = match (savefile::raw(default), default.as_string()) {
            (Some(raw), _) => raw.to_le_bytes().to_vec(),
            (None, Ok(text)) => value::encode(kind, text, width)?,
            _ => continue,
        };
        entries.push((hash, kind, bytes));
    }
    let mut save = Save::build(&entries)?;
    let always: Vec<(&ItemName, i32)> = (pouch.new_game_holds().into_iter())
        .map(|a| (a, 1))
        .collect();
    savefile::apply(gd, &mut save, &inv.holding(pouch, &always)?)?;
    Ok(save)
}

/// `start` as a seed with `pouch` (`inventory::seeded`) deals it, holding
/// what its weapons and bags bring.
fn shown(start: &Start, pouch: &Pouch) -> Start {
    let mut start = start.clone();
    start.settle(pouch);
    start.floored(pouch)
}

/// The editor's view of a new game holding `start`: a fresh save as
/// `original`, and it holding `start` as `edited`, settled to `pouch`.
pub fn open(gd: &GameData, inv: &Inventory, pouch: &Pouch, start: &Start) -> Result<Opened> {
    opener(gd, inv, pouch)?(start)
}

/// [`open`] for several starts, the fresh save built once.
fn opener(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
) -> Result<impl Fn(&Start) -> Result<Opened>> {
    let fresh = fresh(gd, inv, pouch)?.bytes().to_vec();
    Ok(move |start: &Start| {
        let original = Save::parse(fresh.clone())?;
        let mut edited = Save::parse(fresh.clone())?;
        let start = &shown(start, pouch);
        savefile::apply(gd, &mut edited, &inv.holding(pouch, &start.held_actors())?)?;
        savefile::apply(gd, &mut edited, &start.status())?;
        Ok(Opened {
            path: PathBuf::new(),
            stamp: 0,
            original,
            edited,
        })
    })
}

/// Make `save` hold `start` on top of what it has: its grid at `start`'s
/// counts, the ammo its bags mark got, then the heart containers with
/// health full, and the rupees. Each change as `name: old -> new`. An item
/// of our own (the Magic Meter) is in a save only once a seed has added it:
/// without it, it's named as skipped.
pub fn onto(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
    save: &mut Save,
    start: &Start,
) -> Result<Vec<String>> {
    let start = start.clone().floored(pouch);
    let mut edits = inv.holding(pouch, &start.held_actors())?;
    // Not the defaults' rupees: the Status edits set them.
    for d in start.bagged() {
        edits.push(Edit::parse(&d)?);
    }
    edits.extend(start.status());
    let (kept, lacked): (Vec<Edit>, Vec<Edit>) =
        edits.into_iter().partition(|e| save.get(e.hash).is_some());
    let mut log = savefile::apply(gd, save, &kept)?;
    log.extend((lacked.iter()).map(|e| format!("{}: not in this save, skipped", gd.name(e.hash))));
    Ok(log)
}

/// A cell the panel adds to the grid's Quest section, for a count a new
/// game starts with that no pouch item holds.
struct Extra {
    label: &'static str,
    icon: &'static ItemName,
    glyph: Glyph,
    word: &'static str,
    /// What a click adds or takes, none for the whole cap at once.
    step: Option<i32>,
}

const EXTRAS: [Extra; 2] = [
    Extra {
        label: "Heart Containers",
        icon: item::OBJ_HEART_CONTAINER,
        glyph: Glyph::Heart,
        word: HEARTS,
        step: Some(1),
    },
    Extra {
        label: "Rupees",
        icon: item::OBJ_RUPEE_GREEN,
        glyph: Glyph::Rupee,
        word: RUPEE_WORD,
        step: None,
    },
];

impl Extra {
    /// The most it can hold with `save`'s wallet.
    fn cap(&self, pouch: &Pouch, save: &Save) -> i32 {
        match self.word {
            HEARTS => CONTAINERS,
            _ => wallet_cap(pouch, save).unwrap_or(0),
        }
    }

    /// Its count in `start`.
    fn of(&self, start: &Start) -> i32 {
        start.at(self.word)
    }

    /// `start` holding `n` of it, the word left out at none.
    fn set(&self, start: &mut Start, n: i32) {
        start.put(self.word, n);
    }

    fn cell(&self, n: i32) -> Cell {
        Cell {
            section: Section::Quest,
            label: self.label.into(),
            icon: self.icon.to_string(),
            glyph: self.glyph,
            tier: u8::from(n > 0),
            tiers: 1,
            count: Some(n),
            row: None,
            hidden: false,
        }
    }

    /// Its count after `intent` from `n`: a click adds a step, wrapping
    /// to none past the cap, and a right click takes one.
    fn after(&self, n: i32, cap: i32, intent: Intent) -> i32 {
        let step = self.step.unwrap_or(cap);
        match intent {
            Intent::Up if n >= cap => 0,
            Intent::Up => (n + step).min(cap),
            Intent::Down if n <= 0 => cap,
            Intent::Down => (n - step).max(0),
            Intent::Count(c) => c.clamp(0, cap),
        }
    }
}

/// The tier each grid cell shows for one start.
type Tiers = Vec<u8>;

/// What locks a cell of the panel: a setting that gives its item, or one
/// that keeps the item out.
struct Locks<'a> {
    /// The items each setting gives.
    given: &'a [Vec<Item>],
    /// A fresh save's tiers.
    bare: Tiers,
    /// The tiers with each of `given` alone.
    giving: Vec<Tiers>,
    /// For each barred item, the tiers with it and with only what it brings
    /// along (a bottle brings the slots before it): its own cell is the one
    /// between them.
    barring: Vec<(Tiers, Tiers)>,
}

impl<'a> Locks<'a> {
    /// The locks `given` and `barred` set, `tiers` reading the grid for a
    /// start.
    fn new(
        given: &'a [Vec<Item>],
        barred: &[(Item, String)],
        tiers: impl Fn(&Start) -> Result<Tiers>,
    ) -> Result<Self> {
        let holding = |items: &[Item]| -> Result<Start> {
            let mut start = Start::default();
            items.iter().try_for_each(|&i| start.add(i, 1))?;
            Ok(start)
        };
        let around = |item: Item| {
            let with = holding(&[item])?;
            let mut without = with.clone();
            without.take(item);
            Ok((tiers(&with)?, tiers(&without)?))
        };
        Ok(Self {
            given,
            bare: tiers(&Start::default())?,
            giving: (given.iter())
                .map(|items| tiers(&holding(items)?))
                .collect::<Result<_>>()?,
            barring: (barred.iter())
                .map(|&(item, _)| around(item))
                .collect::<Result<_>>()?,
        })
    }

    /// What locks cell `at`, by index: the first setting that gives it, else
    /// the first barred item it is, counted on past the settings.
    fn at(&self, at: usize, pouch: &Pouch) -> Option<u32> {
        // Every new game holds a held line's first tier, a fresh save too:
        // it locks to the setting naming it only when it's all the seed deals,
        // and otherwise the tiers above it stay free.
        let line = grid::tiers_at(at);
        let names = |i: &Item| i.slot().is_some_and(|a| line.contains(&a));
        let above = line.iter().skip(1).any(|t| pouch.deals(t));
        let gives = |i: &usize| match pouch.floors(line) {
            true => !above && self.given[*i].iter().any(names),
            false => self.giving[*i][at] > self.bare[at],
        };
        let bars = |(with, without): &(Tiers, Tiers)| with[at] > without[at];
        let barred = || self.barring.iter().position(bars);
        (0..self.given.len())
            .find(gives)
            .or_else(|| Some(self.given.len() + barred()?))
            .map(|i| i as u32)
    }
}

/// The Inventory panel: the grid without its Dungeons, whose keys belong to
/// the Dungeon keys setting, or the stones and medallions no new game
/// starts with, then the [`EXTRAS`]. No Status fields: the extras hold
/// what they set. `given` holds the items each setting gives outside
/// `start`: they show held, each cell locked to the first that gives it.
/// `barred` holds the items the settings keep out, each with why
/// ([`zootr_ids::settings::barred`]): their cells lock past the givers,
/// `view.bars` saying why.
pub fn items(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
    start: &Start,
    given: &[Vec<Item>],
    barred: &[(Item, String)],
) -> Result<ItemsView> {
    let mut shown = start.clone();
    for &item in given.iter().flatten() {
        if !shown.holds(item) {
            shown.add(item, 1)?;
        }
    }
    let open = opener(gd, inv, pouch)?;
    let locks = Locks::new(given, barred, |start| {
        let cells = inv.read(&open(start)?.edited).cells();
        Ok(cells.iter().map(|c| c.tier).collect())
    })?;
    let opened = open(&shown)?;
    let mut view = super::items(gd, inv, pouch, &opened);
    view.locked = (0..view.cells.len())
        .map(|at| locks.at(at, pouch))
        .collect();
    view.bars = barred.iter().map(|(_, why)| why.clone()).collect();
    for e in &EXTRAS {
        let n = e.of(&shown);
        view.cells.push(e.cell(n));
        view.caps.push(Some(e.cap(pouch, &opened.edited)));
        view.staged.push(n > 0);
        view.locked.push(None);
    }
    (view.sections.iter_mut())
        .filter(|p| p.section == Section::Dungeons || BARRED.contains(&p.section))
        .for_each(|p| p.shown = false);
    view.status.clear();
    Ok(view)
}

/// `start` after a click on cell `at`, a grid cell or one of the
/// [`EXTRAS`] after them.
pub fn click(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
    start: &Start,
    at: usize,
    intent: Intent,
) -> Result<Start> {
    let open = opener(gd, inv, pouch)?;
    let opened = open(start)?;
    let extra = at.checked_sub(inv.cells().len());
    if let Some(e) = extra.and_then(|i| EXTRAS.get(i)) {
        let mut out = start.clone();
        let cap = e.cap(pouch, &opened.edited);
        e.set(&mut out, e.after(e.of(start), cap, intent));
        return Ok(out);
    }
    let edits = super::click(inv, pouch, &opened, at, intent)?;
    let mut out = reread(gd, inv, pouch, opened, &edits)?;
    // A bag every new game holds has no none: past either end, the click
    // goes on to the other.
    let tiers = grid::tiers_at(at);
    let floor = tiers
        .first()
        .filter(|t| pouch.brought_bags().any(|b| b == **t));
    if floor.is_some() && tiers.iter().all(|t| out.in_slot(t) == 0) {
        let to = if intent == Intent::Down {
            tiers.last()
        } else {
            floor
        };
        out.add(item_of(to.expect("a tier"))?, 1)?;
    }
    keep_chosen(&mut out, start, pouch);
    // A smaller wallet holds fewer rupees.
    let now = open(&out)?;
    for e in &EXTRAS {
        e.set(&mut out, e.of(start).min(e.cap(pouch, &now.edited)));
    }
    Ok(out)
}

/// Keep `out` to what the player chose, not what settling `start` made of
/// it: what settling took and the click left alone comes back, so a change
/// of settings gives it back, and a bag settling added stays out while it's
/// the only tier of its line held.
fn keep_chosen(out: &mut Start, start: &Start, pouch: &Pouch) {
    let settled = shown(start, pouch);
    for (item, a) in Item::all_slots() {
        let get = |s: &Start| s.0.get(item.word()).copied();
        let (chose, made, now) = (get(start), get(&settled), get(out));
        let took = made.unwrap_or(0) < chose.unwrap_or(0) && now == made;
        let line = grid::tiers_of(a);
        let alone = !line.iter().any(|t| *t != a && out.in_slot(t) > 0);
        let added = chose.is_none() && made.is_some() && now == made && alone;
        if took || added {
            match chose {
                Some(n) => out.0.insert(item.word().to_owned(), n),
                None => out.0.remove(item.word()),
            };
        }
    }
}

/// What `opened` holds after `edits`, as words: only what differs from a
/// fresh save. The [`EXTRAS`] aren't read back: the caller keeps them.
fn reread(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
    mut opened: Opened,
    edits: &[Edit],
) -> Result<Start> {
    savefile::apply(gd, &mut opened.edited, edits)?;
    let read = |save: &Save| inv.read(save).values();
    let (was, now) = (read(&opened.original), read(&opened.edited));
    let mut out = BTreeMap::new();
    for (item, a) in Item::all_slots() {
        let n = now.get(a).copied().unwrap_or(0);
        if n > was.get(a).copied().unwrap_or(0) {
            out.insert(item.word().to_owned(), n);
        }
    }
    Ok(Start(out).floored(pouch))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_ids::settings::{Bombchus, NewGame, Setting, Words};
    use zootr_ids::starting::ARSENAL;

    /// The arsenal.
    fn arsenal() -> Start {
        let mut kit = Start::default();
        kit.add_word(ARSENAL, 1).unwrap();
        kit
    }

    /// Only `n` of `word`, which is no item: hearts or rupees.
    fn counted(word: &str, n: i32) -> Start {
        Start([(word.to_owned(), n)].into())
    }

    /// The grid and pouch table from the dump, with GameData.
    fn layout() -> Option<(GameData, Inventory, Pouch)> {
        let romfs = zootr_game::game::dev_dump()?;
        let gd = GameData::load(&romfs).unwrap();
        let inv = Inventory::new(&romfs).unwrap();
        Some((gd, inv, Pouch::load(&romfs).unwrap()))
    }

    #[test]
    fn the_arsenal_onto_a_save_reads_back_as_the_arsenal() {
        zootr_game::needs_names!();
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let kit = arsenal();
        let mut save = fresh(&gd, &inv, &pouch).unwrap();
        let original = Save::parse(save.bytes().to_vec()).unwrap();
        onto(&gd, &inv, &pouch, &mut save, &kit).unwrap();
        let opened = Opened {
            path: PathBuf::new(),
            stamp: 0,
            original,
            edited: save,
        };
        let read = reread(&gd, &inv, &pouch, opened, &[]).unwrap();
        // A save without Bombchu Bags reads back without them.
        let mut want = shown(&kit, &pouch);
        EXTRAS.iter().for_each(|e| e.set(&mut want, 0));
        assert_eq!(read, want);
    }

    #[test]
    fn onto_sets_the_rupees_once() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let mut save = fresh(&gd, &inv, &pouch).unwrap();
        let log = onto(&gd, &inv, &pouch, &mut save, &counted(RUPEE_WORD, 99)).unwrap();
        let rupees = format!("{}: ", gd.name(RUPEES.id()));
        let set: Vec<_> = log.iter().filter(|l| l.starts_with(&rupees)).collect();
        assert_eq!(set.len(), 1, "{log:?}");
    }

    #[test]
    fn the_panel_holds_the_arsenal_and_its_magic_meter() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let kit = arsenal();
        let view = items(&gd, &inv, &pouch, &kit, &[], &[]).unwrap();
        let magic = view.cells.iter().position(|c| c.label == "Magic").unwrap();
        assert_eq!(view.cells[magic].tier, 2);
        let once = click(&gd, &inv, &pouch, &Start::default(), magic, Intent::Up).unwrap();
        assert_eq!(once, Start::counted(&[(Item::MagicMeter, 1)]));
    }

    /// The panel holding the arsenal, and the cell labelled `label` in it.
    fn arsenal_cell(label: &str) -> Option<(ItemsView, zootr_edits::inventory::Cell)> {
        let (gd, inv, pouch) = layout()?;
        let view = items(&gd, &inv, &pouch, &arsenal(), &[], &[]).unwrap();
        let cell = view
            .cells
            .iter()
            .find(|c| c.label == label)
            .unwrap()
            .clone();
        Some((view, cell))
    }

    #[test]
    fn the_arsenal_fills_its_wallet() {
        let Some((view, rupees)) = arsenal_cell("Rupees") else {
            return;
        };
        let at = view.cells.iter().position(|c| c == &rupees).unwrap();
        assert_eq!(rupees.count, Some(1000));
        assert_eq!(view.caps[at], Some(1000));
    }

    #[test]
    fn the_arsenal_holds_improved_spin() {
        let Some((_, spin)) = arsenal_cell("Improved Spin") else {
            return;
        };
        assert_eq!(spin.tier, 1);
    }

    #[test]
    fn the_arsenal_holds_a_hundred_gold_skulltulas() {
        let Some((_, tokens)) = arsenal_cell("Gold Skulltulas") else {
            return;
        };
        assert_eq!(tokens.count, Some(100));
    }

    #[test]
    fn the_arsenal_holds_every_trade_item() {
        let Some((view, _)) = arsenal_cell("Weird Egg") else {
            return;
        };
        let trade: Vec<_> = (view.cells.iter())
            .filter(|c| c.section == Section::Trade)
            .collect();
        assert_eq!(trade.len(), 12);
        // An egg's cell shows its hatch, the top tier.
        assert!(trade.iter().all(|c| c.tier == c.tiers), "{trade:?}");
    }

    #[test]
    fn a_click_through_an_egg_s_cell_holds_the_egg_or_the_cucco() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let at = (inv.cells().iter())
            .position(|c| c.label == "Weird Egg")
            .unwrap();
        let go = |s: &Start| click(&gd, &inv, &pouch, s, at, Intent::Up).unwrap();
        let egg = go(&Start::default());
        assert_eq!(egg, Start::counted(&[(Item::WeirdEgg, 1)]));
        let cucco = go(&egg);
        assert_eq!(cucco, Start::counted(&[(Item::Cucco, 1)]));
        assert_eq!(go(&cucco), Start::default());
    }

    #[test]
    fn clicks_on_a_fresh_save_come_back_as_words() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let cells = inv.cells();
        let at = |label: &str| cells.iter().position(|c| c.label == label).unwrap();
        let once = click(
            &gd,
            &inv,
            &pouch,
            &Start::default(),
            at("Hookshot"),
            Intent::Up,
        )
        .unwrap();
        assert_eq!(once, Start::counted(&[(Item::Hookshot, 1)]));
        let twice = click(&gd, &inv, &pouch, &once, at("Hookshot"), Intent::Up).unwrap();
        assert_eq!(
            twice,
            Start::counted(&[(Item::Hookshot, 1), (Item::Longshot, 1)])
        );
        let back = click(&gd, &inv, &pouch, &twice, at("Hookshot"), Intent::Up).unwrap();
        assert_eq!(back, Start::default());
        let view = items(&gd, &inv, &pouch, &twice, &[], &[]).unwrap();
        assert!(view.staged[at("Hookshot")]);
        assert!(view.locked.iter().all(Option::is_none));
        assert!(view.status.is_empty());
        let hidden: Vec<_> = (view.sections.iter())
            .filter(|p| !p.shown)
            .map(|p| p.section)
            .collect();
        use Section::{Dungeons, Medallions, Stones};
        assert_eq!(hidden, [Stones, Medallions, Dungeons]);
    }

    #[test]
    fn the_wallet_starts_at_the_child_s_and_clicks_up_to_the_adult_s() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let view = items(&gd, &inv, &pouch, &Start::default(), &[], &[]).unwrap();
        let at = view.cells.iter().position(|c| c.label == "Wallet").unwrap();
        assert_eq!(view.cells[at].tier, 1);
        let adult = click(&gd, &inv, &pouch, &Start::default(), at, Intent::Up).unwrap();
        assert_eq!(adult, Start::counted(&[(Item::AdultsWallet, 1)]));
    }

    #[test]
    fn a_shuffled_kokiri_wallet_starts_empty_and_our_copy_holds_two_hundred() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of([Setting::ShuffleKokiriWallet]),
            ..Default::default()
        };
        let pouch = seeded(&pouch, new_game);
        let view = items(&gd, &inv, &pouch, &Start::default(), &[], &[]).unwrap();
        let at = view.cells.iter().position(|c| c.label == "Wallet").unwrap();
        assert_eq!(view.cells[at].tier, 0);
        assert_eq!(
            pouch.bag_cap(zootr_game::known::ours::name::KOKIRI_WALLET),
            Some(200)
        );
        // It clicks through every tier and none, either way, as a bag does.
        let rupees = view.cells.iter().position(|c| c.label == "Rupees").unwrap();
        let shown = |s: &Start| {
            let view = items(&gd, &inv, &pouch, s, &[], &[]).unwrap();
            (view.cells[at].tier, view.caps[rupees])
        };
        let mut start = Start::default();
        for (intent, tiers) in [
            (Intent::Up, [(1, 200), (2, 500), (3, 1000), (0, 0)]),
            (Intent::Down, [(3, 1000), (2, 500), (1, 200), (0, 0)]),
        ] {
            for (tier, cap) in tiers {
                start = click(&gd, &inv, &pouch, &start, at, intent).unwrap();
                assert_eq!(shown(&start), (tier, Some(cap)), "{intent:?}");
                assert_eq!(start.holds(Item::KokiriWallet), tier > 0);
            }
            assert_eq!(start, Start::default());
        }
    }

    /// Chosen while it was shuffled, it comes back when it's shuffled again.
    #[test]
    fn a_chosen_kokiri_wallet_stays_chosen_while_every_game_holds_it() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let chosen = Start::counted(&[(Item::KokiriWallet, 1)]);
        let view = items(&gd, &inv, &pouch, &chosen, &[], &[]).unwrap();
        let at = |label: &str| view.cells.iter().position(|c| c.label == label).unwrap();
        assert_eq!(view.cells[at("Wallet")].tier, 1);
        let after = click(&gd, &inv, &pouch, &chosen, at("Hookshot"), Intent::Up).unwrap();
        assert_eq!(
            after,
            Start::counted(&[(Item::KokiriWallet, 1), (Item::Hookshot, 1)])
        );
    }

    /// The pouch table as a seed with `new_game` writes it.
    fn seeded(pouch: &Pouch, new_game: NewGame) -> Pouch {
        zootr_edits::inventory::seeded(pouch.clone(), &new_game)
    }

    #[test]
    fn the_bombchu_bag_cell_shows_only_in_a_seed_with_bombchu_bags() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let cell = |view: &ItemsView, label: &str| {
            view.cells.iter().position(|c| c.label == label).unwrap()
        };
        let free = seeded(
            &pouch,
            NewGame {
                bombchus: Bombchus::Free,
                ..Default::default()
            },
        );
        let view = items(&gd, &inv, &free, &Start::default(), &[], &[]).unwrap();
        let (bag, chus) = (cell(&view, "Bombchu Bag"), cell(&view, "Bombchus"));
        assert!(view.cells[bag].hidden);
        assert_eq!(view.caps[chus], Some(40), "free bombchus need no bag");
        let bags = seeded(
            &pouch,
            NewGame {
                bombchus: Bombchus::Bag,
                ..Default::default()
            },
        );
        let view = items(&gd, &inv, &bags, &Start::default(), &[], &[]).unwrap();
        assert!(!view.cells[bag].hidden);
        assert_eq!(view.caps[chus], Some(0), "none before the first bag");
        let up = |s: &Start| click(&gd, &inv, &bags, s, bag, Intent::Up).unwrap();
        let medium = up(&up(&Start::default()));
        assert!(medium.holds(Item::BigBombchuBag), "{medium:?}");
        let view = items(&gd, &inv, &bags, &medium, &[], &[]).unwrap();
        assert_eq!(view.caps[chus], Some(30));
    }

    #[test]
    fn an_unshuffled_bag_has_no_none() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let randomizer = NewGame {
            randomized: true,
            ..Default::default()
        };
        let game = seeded(&pouch, randomizer);
        let view = items(&gd, &inv, &game, &Start::default(), &[], &[]).unwrap();
        let at = view
            .cells
            .iter()
            .position(|c| c.label == "Nut Capacity")
            .unwrap();
        assert_eq!(
            view.cells[at].tier, 1,
            "a randomizer's new game holds the Small bag"
        );
        let go = |s: &Start, intent| click(&gd, &inv, &game, s, at, intent).unwrap();
        let large = go(&Start::default(), Intent::Down);
        assert!(
            large.holds(Item::BiggestNutBag),
            "Small wraps down to Large"
        );
        let small = go(&large, Intent::Up);
        assert_eq!(
            small,
            Start::counted(&[(Item::NutBag, 1)]),
            "Large wraps up to Small"
        );
        let shuffled = seeded(
            &pouch,
            NewGame {
                on: Words::of([Setting::ShuffleNutBag]),
                ..Default::default()
            },
        );
        let view = items(&gd, &inv, &shuffled, &Start::default(), &[], &[]).unwrap();
        assert_eq!(view.cells[at].tier, 0, "a shuffled bag can be none");
        let vanilla = seeded(&pouch, NewGame::default());
        let view = items(&gd, &inv, &vanilla, &Start::default(), &[], &[]).unwrap();
        assert_eq!(view.cells[at].tier, 0, "the first nut brings it");
        let go = |s: &Start, intent| click(&gd, &inv, &vanilla, s, at, intent).unwrap();
        let small = go(&Start::default(), Intent::Up);
        assert_eq!(small, Start::counted(&[(Item::NutBag, 1)]));
        assert_eq!(go(&small, Intent::Down), Start::default());
    }

    #[test]
    fn what_the_settings_leave_no_room_for_stays_chosen_through_a_click() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let bags = seeded(
            &pouch,
            NewGame {
                bombchus: Bombchus::Bag,
                ..Default::default()
            },
        );
        let chosen = Start::counted(&[(Item::Bombchus, 20)]);
        let view = items(&gd, &inv, &bags, &chosen, &[], &[]).unwrap();
        let at = |label: &str| view.cells.iter().position(|c| c.label == label).unwrap();
        assert_eq!(view.cells[at("Bombchus")].count, Some(0));
        let after = click(&gd, &inv, &bags, &chosen, at("Hookshot"), Intent::Up).unwrap();
        assert_eq!(
            after,
            Start::counted(&[(Item::Bombchus, 20), (Item::Hookshot, 1)])
        );
    }

    #[test]
    fn a_setting_s_items_show_held_and_locked_to_it() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let given = [
            vec![Item::ZeldasLetter, Item::ZeldasLullaby],
            vec![Item::GerudoCard],
        ];
        let view = items(&gd, &inv, &pouch, &Start::default(), &given, &[]).unwrap();
        let locked_to = |giver: u32| {
            (view.locked.iter().enumerate())
                .filter(|(_, l)| **l == Some(giver))
                .map(|(at, _)| at)
                .collect::<Vec<_>>()
        };
        assert_eq!(locked_to(0).len(), 2);
        assert_eq!(locked_to(1).len(), 1);
        assert!((locked_to(0).into_iter().chain(locked_to(1))).all(|at| view.cells[at].tier > 0));
        let hookshot = view
            .cells
            .iter()
            .position(|c| c.label == "Hookshot")
            .unwrap();
        assert_eq!(view.locked[hookshot], None);
    }

    /// A randomizer with every ability unshuffled: its pouch, and what its
    /// settings give the grid.
    fn unshuffled(pouch: &Pouch) -> (Pouch, Vec<Vec<Item>>) {
        let randomizer = zootr_ids::settings::favorites::randomizer();
        let new_game = zootr_edits::start_edits::new_game(&randomizer).unwrap();
        let given = zootr_ids::settings::ABILITIES.map(|(_, item)| vec![item]);
        (
            zootr_edits::inventory::seeded(pouch.clone(), &new_game),
            given.to_vec(),
        )
    }

    #[test]
    fn a_vanilla_plus_grid_steps_past_the_abilities_items() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let new_game = zootr_edits::start_edits::new_game(&Default::default()).unwrap();
        let pouch = seeded(&pouch, new_game);
        let view = items(&gd, &inv, &pouch, &Start::default(), &[], &[]).unwrap();
        let cell = |label: &str| (view.cells.iter()).position(|c| c.label == label).unwrap();
        assert!(view.cells[cell("Feather")].hidden);
        let (strength, scale) = (cell("Strength"), cell("Scale"));
        assert_eq!([strength, scale].map(|c| view.cells[c].tier), [0, 0]);
        let go = |s: &Start, at, intent| click(&gd, &inv, &pouch, s, at, intent).unwrap();
        let goron = go(&Start::default(), strength, Intent::Up);
        assert_eq!(goron, Start::counted(&[(Item::GoronBracelet, 1)]));
        assert_eq!(go(&goron, strength, Intent::Down), Start::default());
        let golden = go(&Start::default(), scale, Intent::Down);
        assert_eq!(
            golden,
            Start::counted(&[(Item::GoldenScale, 1), (Item::SilverScale, 1)])
        );
    }

    #[test]
    fn an_unshuffled_ability_shows_held_with_the_tiers_above_it_free() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let (pouch, given) = unshuffled(&pouch);
        let view = items(&gd, &inv, &pouch, &Start::default(), &given, &[]).unwrap();
        let cell = |label: &str| (view.cells.iter()).position(|c| c.label == label).unwrap();
        for label in ["Strength", "Scale", "Wallet"] {
            assert_eq!(view.cells[cell(label)].tier, 1, "{label}");
            assert_eq!(view.locked[cell(label)], None, "{label}");
        }
        let feather = cell("Feather");
        assert_eq!(view.cells[feather].tier, 1);
        assert_eq!(view.locked[feather], Some(2));
        let up = click(
            &gd,
            &inv,
            &pouch,
            &Start::default(),
            cell("Strength"),
            Intent::Up,
        );
        assert_eq!(up.unwrap(), Start::counted(&[(Item::GoronBracelet, 1)]));
        let down = click(
            &gd,
            &inv,
            &pouch,
            &Start::default(),
            cell("Scale"),
            Intent::Down,
        );
        assert_eq!(
            down.unwrap(),
            Start::counted(&[(Item::GoldenScale, 1), (Item::SilverScale, 1)])
        );
    }

    #[test]
    fn a_shuffled_ability_is_a_free_tier() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let view = items(&gd, &inv, &pouch, &Start::default(), &[], &[]).unwrap();
        let at = (view.cells.iter())
            .position(|c| c.label == "Strength")
            .unwrap();
        assert_eq!((view.cells[at].tier, view.locked[at]), (0, None));
    }

    #[test]
    fn the_kokiri_tunic_given_shows_held_and_locked() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let given = [vec![Item::KokiriTunic]];
        let view = items(&gd, &inv, &pouch, &Start::default(), &given, &[]).unwrap();
        let at = (view.cells.iter())
            .position(|c| c.label == "Kokiri Tunic")
            .unwrap();
        assert_eq!(view.cells[at].tier, 1);
        assert_eq!(view.locked[at], Some(0));
    }

    #[test]
    fn a_barred_bottle_locks_its_own_cell_past_the_givers() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let given = [vec![Item::KokiriTunic]];
        let barred = [(Item::Bottle5, "Needs FakeSetting".to_owned())];
        let four = Start::of(&[Item::Bottle1, Item::Bottle2, Item::Bottle3, Item::Bottle4]);
        let view = items(&gd, &inv, &pouch, &four, &given, &barred).unwrap();
        let bars: Vec<_> = (view.locked.iter().enumerate())
            .filter(|(_, l)| **l == Some(1))
            .map(|(at, _)| at)
            .collect();
        assert_eq!(bars.len(), 1, "one bottle cell");
        assert_eq!(view.cells[bars[0]].tier, 0, "shown empty");
        assert_eq!(view.bars, ["Needs FakeSetting"]);
        let free = items(&gd, &inv, &pouch, &four, &given, &[]).unwrap();
        let mut locked = free.locked.clone();
        locked[bars[0]] = Some(1);
        assert_eq!(view.locked, locked, "only bottle 5 locks");
    }

    #[test]
    fn rupees_are_a_quest_cell_the_wallet_caps() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let click = |s: &Start, at, intent| click(&gd, &inv, &pouch, s, at, intent).unwrap();
        let view = items(&gd, &inv, &pouch, &Start::default(), &[], &[]).unwrap();
        let cell = |label: &str| view.cells.iter().position(|c| c.label == label).unwrap();
        let (at, wallet) = (cell("Rupees"), cell("Wallet"));
        assert_eq!(view.cells[at].section, Section::Quest);
        assert_eq!((view.cells[at].count, view.caps[at]), (Some(0), Some(200)));
        // A click fills the wallet, a second empties it.
        let full = click(&Start::default(), at, Intent::Up);
        assert_eq!(full, counted(RUPEE_WORD, 200));
        assert_eq!(click(&full, at, Intent::Up), Start::default());
        let some = click(&full, at, Intent::Count(50));
        assert_eq!(some, counted(RUPEE_WORD, 50));
        // A bigger wallet raises the cap, and a smaller one brings the
        // rupees down to it.
        let adult = click(&some, wallet, Intent::Up);
        let rich = click(&adult, at, Intent::Count(350));
        assert_eq!(rich.0[RUPEE_WORD], 350);
        let back = click(&rich, wallet, Intent::Down);
        assert!(!back.holds(Item::AdultsWallet));
        assert_eq!(back, counted(RUPEE_WORD, 200));
    }

    #[test]
    fn heart_containers_are_a_quest_cell_counted_to_eight() {
        let Some((gd, inv, pouch)) = layout() else {
            return;
        };
        let click = |s: &Start, at, intent| click(&gd, &inv, &pouch, s, at, intent).unwrap();
        let view = items(&gd, &inv, &pouch, &Start::default(), &[], &[]).unwrap();
        let at = (view.cells.iter())
            .position(|c| c.label == "Heart Containers" && !c.hidden)
            .unwrap();
        assert_eq!(view.cells[at].section, Section::Quest);
        assert_eq!((view.cells[at].count, view.caps[at]), (Some(0), Some(8)));
        let one = click(&Start::default(), at, Intent::Up);
        assert_eq!(one, counted(HEARTS, 1));
        assert_eq!(click(&one, at, Intent::Count(20)), counted(HEARTS, 8));
        assert_eq!(click(&one, at, Intent::Down), Start::default());
        assert_eq!(
            click(&Start::default(), at, Intent::Down),
            counted(HEARTS, 8)
        );
        // A grid click keeps the containers.
        let hookshot = view
            .cells
            .iter()
            .position(|c| c.label == "Hookshot")
            .unwrap();
        let both = click(&one, hookshot, Intent::Up);
        let mut want = one;
        want.add(Item::Hookshot, 1).unwrap();
        assert_eq!(both, want);
    }

    #[test]
    fn heart_pieces_count_to_thirty_six() {
        let Some((view, pieces)) = arsenal_cell("Heart Pieces") else {
            return;
        };
        let at = view.cells.iter().position(|c| c == &pieces).unwrap();
        assert_eq!((pieces.count, view.caps[at]), (Some(36), Some(36)));
    }
}
