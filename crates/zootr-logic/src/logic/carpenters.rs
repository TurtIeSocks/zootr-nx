//! What the checks of the carpenters' cells need, from [`CELLS`]:
//!
//! | Check | Needs |
//! |---|---|
//! | a jailed cell's thief | the cell's reach, `melee`, her soul and its carpenter's: she comes only once Link has met him |
//! | a jailed cell's pot | that cell open: its thief beaten (the door opens only then) and its key by key mode |
//! | a freed cell's pot | the cell's reach |
//! | the card, `event:carpenters-freed` | every jailed cell open, and the Gerudo's soul for the last door |
//! | `event:beat-gerudo-thief` | the 1 Torch Jail's thief beaten |
//!
//! A cell's reach is the fortress floor for the 1 Torch Jail and the
//! Hookshot for the three up the walls. Its key, by key mode:
//!
//! | Fortress Keys | A cell opens with |
//! |---|---|
//! | Vanilla | its own thief's key, beaten for anyway |
//! | Start | the counter, filled from the start |
//! | Key rings | the ring |
//! | Keysanity | as many keys as cells start jailed, in the worst order |
//!
//! Mixed is whichever of the two the seed rolled.
//!
//! The mode may be left open (the Archipelago export), so a need is the
//! Normal one, or the Fast or Freed one behind its word. Each mode jails a
//! subset of the one before it, so its need is never more than Normal's:
//! the weakest met need wins, as the mode says.

use anyhow::Result;
use oot_api::Ability;

use crate::holders::carpenters::{CARD, CELLS, Cell, cell_of_key};
use crate::keys;
use crate::keys::KeyPlace;
use crate::known::ItemName;
use crate::rules::{Book, Ctx, Need};
use crate::settings::{FortressKeys, GerudoFortress, KeyMode, Setting};
use crate::vocab::Event;

/// What the check at placement `hash`, holding `item` in the game, needs
/// from the quest beyond its place: a thief's, a cell pot's, or the
/// card's. `None` for every other check.
pub fn check_need(book: &Book, ctx: &Ctx, hash: u64, item: &ItemName) -> Result<Option<Need>> {
    if let Some(cell) = CELLS.iter().find(|c| c.pot == hash) {
        return by_mode(ctx, |mode| inside(book, ctx, cell, mode)).map(Some);
    }
    // A thief's check exists only while her cell is jailed: a freed one's
    // leaves the pool.
    let thief = CELLS.iter().find(|c| c.thief == hash);
    if let Some(cell) = thief.or_else(|| cell_of_key(item)) {
        return beaten(book, ctx, cell).map(Some);
    }
    source_need(book, ctx, item)
}

/// What the source of `item`, a game id, needs from the quest: every
/// jailed cell open, for the card and the carpenters freed, and the first
/// cell's thief beaten for hers. `None` for every other source.
pub fn source_need(book: &Book, ctx: &Ctx, item: &str) -> Result<Option<Need>> {
    if item == Event::BeatGerudoThief.id() {
        return beaten(book, ctx, &CELLS[0]).map(Some);
    }
    if item != CARD.get() && item != Event::CarpentersFreed.id() {
        return Ok(None);
    }
    by_mode(ctx, |mode| all_open(book, ctx, mode)).map(Some)
}

/// `need` for Normal, or for Fast or Freed behind its word.
fn by_mode(ctx: &Ctx, need: impl Fn(GerudoFortress) -> Result<Need>) -> Result<Need> {
    Ok(Need::Any(vec![
        need(GerudoFortress::Normal)?,
        Need::All(vec![
            ctx.at(GerudoFortress::Fast),
            need(GerudoFortress::Fast)?,
        ]),
        Need::All(vec![
            ctx.at(GerudoFortress::Freed),
            need(GerudoFortress::Freed)?,
        ]),
    ]))
}

/// Inside `cell` under `mode`: open from the start when freed, else
/// opened.
fn inside(book: &Book, ctx: &Ctx, cell: &Cell, mode: GerudoFortress) -> Result<Need> {
    match mode.jails(cell.n) {
        true => Ok(Need::All(vec![beaten(book, ctx, cell)?, key(ctx, mode)])),
        false => reach(book, ctx, cell),
    }
}

/// Every cell jailed under `mode` opened: the last one's door asks the
/// Gerudo's soul too, since one of them hands the card over.
fn all_open(book: &Book, ctx: &Ctx, mode: GerudoFortress) -> Result<Need> {
    let mut needs = vec![key(ctx, mode)];
    for cell in CELLS.iter().filter(|c| mode.jails(c.n)) {
        needs.push(beaten(book, ctx, cell)?);
    }
    if mode.jailed() > 0 {
        needs.push(book.resolve(Ability::SoulGerudo, ctx)?);
    }
    Ok(Need::All(needs))
}

/// `cell`'s thief beaten: the cell reached, its carpenter met, and a weapon.
/// She comes only once her own soul is found.
fn beaten(book: &Book, ctx: &Ctx, cell: &Cell) -> Result<Need> {
    Ok(Need::All(vec![
        reach(book, ctx, cell)?,
        book.resolve(Ability::Melee, ctx)?,
        book.resolve(cell.soul, ctx)?,
        book.resolve(Ability::SoulGerudoThief, ctx)?,
    ]))
}

fn reach(book: &Book, ctx: &Ctx, cell: &Cell) -> Result<Need> {
    match cell.hookshot {
        true => book.resolve(Ability::Hookshot, ctx),
        false => Ok(Need::Always),
    }
}

/// The key a jailed cell's door takes under `mode`, as the Fortress keys
/// are dealt. With Fortress Keys left open, each value's ask behind its
/// word ([`Ctx::each_open`]).
fn key(ctx: &Ctx, mode: GerudoFortress) -> Need {
    let copies = |count| Need::Items {
        actors: vec![keys::fortress().to_string()],
        count,
    };
    let ask = |keys| match keys {
        FortressKeys::Vanilla | FortressKeys::Start => Need::Always,
        _ if mode.jailed() == 0 => Need::Always,
        FortressKeys::Rings => copies(1),
        FortressKeys::Singles => copies(mode.jailed() as u32),
        FortressKeys::Mixed => match ctx.keys.mode(KeyPlace::Fortress) {
            KeyMode::Rings => copies(1),
            KeyMode::Singles => copies(mode.jailed() as u32),
        },
    };
    (ctx.each_open(Setting::FortressKeys, ask)).unwrap_or_else(|| ask(ctx.keys.fortress()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::item;
    use crate::rules::Have;
    use crate::settings::{FortressKeys as Keys, GerudoFortress as Mode, NewGame, Settings, Words};
    use crate::vocab::Item;
    use crate::world::Era;

    const SWORD: Item = Item::MasterSword;
    const HOOK: Item = Item::Hookshot;

    /// A seed's logic under Gerudo Fortress `mode` and Fortress Keys `keys`,
    /// as the settings make it.
    fn ctx(mode: Mode, keys: Keys) -> Ctx {
        with_souls(mode, keys, false)
    }

    fn with_souls(mode: Mode, keys: Keys, souls: bool) -> Ctx {
        let settings = Settings::new()
            .with(Setting::GerudoFortress, mode)
            .with(Setting::FortressKeys, keys)
            .with(Setting::NpcSoulsOthers, souls);
        Ctx::unrolled(&NewGame::from_settings(&settings).unwrap())
    }

    /// Link with `items` and `copies` Fortress key copies.
    fn have(items: &[Item], copies: usize) -> Have {
        let mut have = crate::rules::holding(items);
        (0..copies).for_each(|_| have.add(&keys::fortress()));
        have
    }

    /// Whether the check at `hash` holding `item` is in logic for `have`.
    fn met(ctx: &Ctx, hash: u64, item: &ItemName, have: &Have) -> bool {
        let book = Book::built_in().unwrap();
        let need = check_need(book, ctx, hash, item).unwrap().unwrap();
        need.met(have, Era::Adult)
    }

    fn card(ctx: &Ctx, have: &Have) -> bool {
        met(ctx, 0, CARD, have)
    }

    /// The 1 Torch Jail's pot, off the floor, and a pot up the walls.
    fn pots(ctx: &Ctx, have: &Have) -> [bool; 2] {
        [&CELLS[0], &CELLS[1]].map(|c| met(ctx, c.pot.hash(), CARD, have))
    }

    #[test]
    fn normal_opens_each_cell_by_beating_its_thief() {
        needs_names!();
        let ctx = ctx(Mode::Normal, Keys::Vanilla);
        assert!(!card(&ctx, &have(&[SWORD], 0)));
        assert!(card(&ctx, &have(&[SWORD, HOOK], 0)));
        assert_eq!(pots(&ctx, &have(&[], 0)), [false, false]);
        assert_eq!(pots(&ctx, &have(&[SWORD], 0)), [true, false]);
        assert_eq!(pots(&ctx, &have(&[SWORD, HOOK], 0)), [true, true]);
        let thief = |cell: &Cell, items| met(&ctx, cell.thief.hash(), CARD, &have(items, 0));
        assert!(!thief(&CELLS[0], &[]) && thief(&CELLS[0], &[SWORD]));
        assert!(!thief(&CELLS[1], &[SWORD]) && thief(&CELLS[1], &[SWORD, HOOK]));
    }

    #[test]
    fn fast_leaves_the_one_torch_jail_to_open() {
        needs_names!();
        let ctx = ctx(Mode::Fast, Keys::Vanilla);
        assert!(!card(&ctx, &have(&[], 0)));
        assert!(card(&ctx, &have(&[SWORD], 0)));
        // A freed cell up the walls takes only its reach.
        assert_eq!(pots(&ctx, &have(&[HOOK], 0)), [false, true]);
    }

    #[test]
    fn freed_opens_every_cell_from_the_start() {
        needs_names!();
        let ctx = ctx(Mode::Freed, Keys::Singles);
        assert!(card(&ctx, &have(&[], 0)));
        assert_eq!(pots(&ctx, &have(&[], 0)), [true, false]);
        assert_eq!(pots(&ctx, &have(&[HOOK], 0)), [true, true]);
    }

    #[test]
    fn a_jailed_cell_waits_for_its_carpenter_s_soul_and_the_card_for_the_gerudo_s() {
        needs_names!();
        let ctx = with_souls(Mode::Normal, Keys::Vanilla, true);
        let carpenters = [
            Item::IchiroSoul,
            Item::JiroSoul,
            Item::SabooroSoul,
            Item::ShiroSoul,
        ];
        let with = |souls: &[Item]| have(&[&[SWORD, HOOK], souls].concat(), 0);
        assert_eq!(pots(&ctx, &with(&[])), [false, false]);
        assert_eq!(pots(&ctx, &with(&carpenters[..1])), [true, false]);
        assert_eq!(pots(&ctx, &with(&carpenters[1..2])), [false, true]);
        assert!(!card(&ctx, &with(&carpenters)));
        let all = [&carpenters[..], &[Item::GerudoSoul]].concat();
        assert!(card(&ctx, &with(&all)));
        assert!(!card(&ctx, &with(&all[1..])));
    }

    #[test]
    fn carpenters_out_from_the_start_ask_no_soul() {
        needs_names!();
        let freed = with_souls(Mode::Freed, Keys::Vanilla, true);
        assert!(card(&freed, &have(&[], 0)));
        assert_eq!(pots(&freed, &have(&[HOOK], 0)), [true, true]);
        let fast = with_souls(Mode::Fast, Keys::Vanilla, true);
        let one = [SWORD, Item::IchiroSoul, Item::GerudoSoul];
        assert!(card(&fast, &have(&one, 0)) && !card(&fast, &have(&one[..2], 0)));
    }

    #[test]
    fn keysanity_asks_a_key_for_every_jailed_cell() {
        needs_names!();
        let all = [SWORD, HOOK];
        let normal = ctx(Mode::Normal, Keys::Singles);
        assert!(!card(&normal, &have(&all, 3)) && card(&normal, &have(&all, 4)));
        assert!(!pots(&normal, &have(&all, 3))[0]);
        let fast = ctx(Mode::Fast, Keys::Singles);
        assert!(!card(&fast, &have(&[SWORD], 0)) && card(&fast, &have(&[SWORD], 1)));
    }

    #[test]
    fn a_ring_opens_every_cell_and_start_needs_no_key() {
        needs_names!();
        let all = [SWORD, HOOK];
        let rings = ctx(Mode::Normal, Keys::Rings);
        assert!(!card(&rings, &have(&all, 0)) && card(&rings, &have(&all, 1)));
        assert!(card(&ctx(Mode::Normal, Keys::Start), &have(&all, 0)));
    }

    #[test]
    fn fortress_keys_left_open_ask_each_value_s_key_behind_its_word() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let open = |keys| Ctx {
            open: Words::of([Keys::Vanilla, Keys::Start, Keys::Rings, Keys::Singles]),
            ..ctx(Mode::Normal, keys)
        };
        let pot = |keys| check_need(book, &open(keys), CELLS[0].pot.hash(), CARD).unwrap();
        // A cell pot exists only with Pots on, so the export never sees it
        // under each Fortress Keys value: its need has to hold them all.
        let each = [Keys::Vanilla, Keys::Rings, Keys::Singles].map(pot);
        assert!(each.iter().all(|n| *n == each[0]));
        let need = each[0].as_ref().unwrap().to_string();
        assert!(need.contains(&*Keys::Rings.at().word()) && need.contains(keys::fortress().get()));
    }

    #[test]
    fn other_checks_ask_nothing_of_the_quest() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let need = check_need(book, &ctx(Mode::Normal, Keys::Singles), 1, item::HOOKSHOT).unwrap();
        assert!(need.is_none());
    }
}
