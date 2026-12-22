//! Masks Link keeps, as Ship of Harkinian's randomizer has them: in every
//! randomizer the Happy Mask Shop lends a mask without taking back the one
//! Link holds, and a buyer pays for a mask without taking it. The pouch and
//! the Equipment page's mask slot already hold all eight. With
//! `shuffle-masks` the eight join the pool, and the shop has no masks and no
//! keeper.
//!
//! A Vanilla+ game's shop lends and takes back as the game does, unless
//! Link starts with a mask: that one is his for good.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, EventKind, Flowchart, Romfs};

use crate::checks::{GYAML, actors_mut, str_field, take_out};
use crate::flows::Rewrites;
use crate::flows::{self, param};
use crate::known::{Name, actor, field, flow, item};
use crate::rules::vocab::Item;
use crate::settings::{NewGame, Setting};

/// The eight masks, as the pool holds them.
pub const ALL: [&Name; 8] = [
    item::MASK_KEATON,
    item::MASK_SKULL,
    item::MASK_SPOOKY,
    item::MASK_BUNNY,
    item::MASK_GORON,
    item::MASK_ZORA,
    item::MASK_GERUDO,
    item::MASK_TRUTH,
];

/// [`ALL`], as the items a new game starts with.
pub const ITEMS: [Item; 8] = [
    Item::KeatonMask,
    Item::SkullMask,
    Item::SpookyMask,
    Item::BunnyHood,
    Item::GoronMask,
    Item::ZoraMask,
    Item::GerudoMask,
    Item::MaskOfTruth,
];

/// The masks `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> Vec<&'static str> {
    let on = new_game.on.contains(Setting::ShuffleMasks.word());
    ALL.iter().filter(|_| on).map(|m| m.get()).collect()
}

/// What a borrow and a sale run, for `new_game`.
pub fn write(romfs: &Romfs, new_game: &NewGame, rewrites: &mut Rewrites) -> Result<()> {
    if kept(new_game) {
        keep(romfs, rewrites)?;
    }
    Ok(())
}

/// Whether Link keeps every mask he gets, so he can hold several.
pub fn kept(new_game: &NewGame) -> bool {
    new_game.randomized || starts_with_one(new_game)
}

/// Whether Link starts with a mask, which logic counts as held for good.
fn starts_with_one(new_game: &NewGame) -> bool {
    let owned = new_game.start.owned();
    ALL.iter().any(|m| owned.contains(&m.get()))
}

/// A borrow and a sale that leave Link's masks with him.
fn keep(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::DISPLAY_SHOP, |shop| {
        skip_action(shop, flow::EVENT_TRIGGER_REMOVE_OWNED_MASK)?;
        skip_exchange(shop)
    })?;
    flows::edit(romfs, rewrites, flow::NPC_COMMON, |common| {
        let takes = (flows::reachable_from(common, sell_start(common)?).into_iter())
            .filter(|&e| is_action(common, e, flow::EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT));
        let takes: Vec<_> = takes.collect();
        ensure!(takes.len() == 1, "SellMask takes {} times", takes.len());
        flows::step_over(common, takes[0])
    })
}

/// Where a buyer's SellMask starts.
fn sell_start(common: &Flowchart) -> Result<Option<u16>> {
    let sell = (common.entry_points.iter()).find(|e| e.name == **flow::SELL_MASK);
    Ok(sell.context("no SellMask")?.main)
}

/// Every mask on the shop's shelf starts so. A "Sold Out" board stands
/// behind each one, in the game's own map.
const ON_THE_SHELF: &str = "Shop_Mask_";

/// Takes the masks off the shelf in `root`, a map's placements, and their
/// keeper from behind it, with masks shuffled: the shop reads sold out, as
/// Ship's reads with its keeper gone. Returns whether any went.
pub fn shut(root: &mut Byml, new_game: &NewGame) -> Result<bool> {
    if !new_game.on.contains(Setting::ShuffleMasks.word()) {
        return Ok(false);
    }
    let mut went = false;
    for placed in actors_mut(root)? {
        let shop = str_field(placed, GYAML).is_some_and(|name| {
            name == actor::NPC_HYLIA_023_SHOP_CHILD.get() || name.starts_with(ON_THE_SHELF)
        });
        if shop {
            take_out(placed)?;
            went = true;
        }
    }
    Ok(went)
}

/// The events of `flow` that `pick` picks.
fn events_where(flow: &Flowchart, pick: impl Fn(&EventKind) -> bool) -> Vec<u16> {
    (0..flow.events.len() as u16)
        .filter(|&e| pick(&flow.events[e as usize].kind))
        .collect()
}

/// Whether event `e` runs `action`.
fn is_action(flow: &Flowchart, e: u16, action: &str) -> bool {
    match &flow.events[e as usize].kind {
        EventKind::Action {
            actor, action: a, ..
        } => flow.actor_of(*actor).actions[*a as usize] == action,
        _ => false,
    }
}

/// Run the one event that runs `action` as though it weren't there.
fn skip_action(flow: &mut Flowchart, action: &str) -> Result<()> {
    let at: Vec<u16> = (0..flow.events.len() as u16)
        .filter(|&e| is_action(flow, e, action))
        .collect();
    ensure!(at.len() == 1, "{action} runs {} times", at.len());
    flows::step_over(flow, at[0])
}

/// The events that ask "You already have an item checked out. Did you
/// want to exchange it?". The shop runs that line twice.
fn exchange_asks(shop: &Flowchart) -> Vec<u16> {
    let line = format!(
        "{}/{}:{}",
        field::EVENT_FLOW_MSG,
        actor::NPC_HYLIA_023_SHOP_CHILD,
        field::TALK_30
    );
    events_where(shop, |kind| match kind {
        EventKind::Action { params, .. } => param(params, field::MESSAGE_ID) == Some(&line),
        _ => false,
    })
}

/// The shop asks "You already have an item checked out. Did you want to
/// exchange it?" when Link holds a mask. Whatever runs that line goes
/// where its Yes goes, so a borrow just goes on.
fn skip_exchange(shop: &mut Flowchart) -> Result<()> {
    let asks = exchange_asks(shop);
    ensure!(
        asks.len() == 2,
        "the exchange line runs {} times",
        asks.len()
    );
    for ask in asks {
        let EventKind::Action {
            next: Some(choice), ..
        } = shop.events[ask as usize].kind
        else {
            anyhow::bail!("nothing follows the exchange line");
        };
        let EventKind::Switch { cases, .. } = &shop.events[choice as usize].kind else {
            anyhow::bail!("no choice follows the exchange line");
        };
        let yes = (cases.iter().find(|&&(answer, _)| answer == 0)).map(|&(_, e)| e);
        let yes = yes.context("the exchange has no Yes")?;
        for link in shop.links_to(ask) {
            shop.link(link, Some(yes))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{NEVER, actors, banc_files, load_banc};
    use crate::known::map;
    use crate::world::presence_of;

    /// The shop and the buyers' common flow, as `new_game` writes them.
    fn read(new_game: &NewGame) -> Option<(Flowchart, Flowchart)> {
        let romfs = crate::game::dev_dump()?;
        let mut rewrites = Rewrites::default();
        write(&romfs, new_game, &mut rewrites).unwrap();
        let read = |name| flows::current(&romfs, &rewrites, name).unwrap();
        Some((read(flow::DISPLAY_SHOP), read(flow::NPC_COMMON)))
    }

    fn kept() -> Option<(Flowchart, Flowchart)> {
        read(&NewGame {
            randomized: true,
            ..NewGame::default()
        })
    }

    #[test]
    fn the_shop_is_empty_only_with_masks_shuffled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let map = format!("{}_Static.", map::MARKET_CHILD);
        let mut files = banc_files(&romfs).unwrap().into_iter();
        let file = files.find(|rel| rel.contains(&map)).unwrap();
        let market = load_banc(&romfs, &file).unwrap();
        // How many in the market are taken out.
        let waiting = |on: &[Setting]| {
            let mut root = market.root.clone();
            let mut new_game = NewGame::default();
            new_game.on.extend(on.iter().map(|s| s.to_string()));
            let went = shut(&mut root, &new_game).unwrap();
            let shut = (actors(&root).unwrap().iter())
                .filter(|a| presence_of(a).is_some_and(|p| p.flag == NEVER && !p.negated))
                .count();
            assert_eq!(went, shut > 0);
            shut
        };
        assert_eq!(waiting(&[]), 0);
        assert_eq!(waiting(&[Setting::ShuffleMasks]), ALL.len() + 1);
    }

    #[test]
    fn the_shop_takes_masks_back_only_in_a_vanilla_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::default();
        write(&romfs, &NewGame::default(), &mut rewrites).unwrap();
        assert!(rewrites.is_empty());

        let randomizer = NewGame {
            randomized: true,
            ..NewGame::default()
        };
        let (shop, _) = read(&randomizer).unwrap();
        assert!(!runs(&shop, flow::EVENT_TRIGGER_REMOVE_OWNED_MASK));

        // A starting mask stays his while the shop lends the rest.
        let new_game = NewGame {
            start: crate::starting::Start::of(&[Item::SkullMask]),
            ..NewGame::default()
        };
        let (shop, _) = read(&new_game).unwrap();
        assert!(!runs(&shop, flow::EVENT_TRIGGER_REMOVE_OWNED_MASK));
    }

    #[test]
    fn a_starting_word_names_each_mask() {
        let start = crate::starting::Start::of(&ITEMS);
        let held: std::collections::BTreeSet<_> = start.owned().into_iter().collect();
        assert_eq!(held, ALL.iter().map(|m| m.get()).collect());
    }

    #[test]
    fn mask_quest_done_takes_the_masks_out_of_the_pool() {
        let settings = |ids: &[Setting]| {
            crate::settings::Settings::from_iter(ids.iter().map(|&i| (i, true.into())))
        };
        let done = Setting::MaskQuestDone;
        // The masks a seed's pool is left with.
        let left = |ids: &[Setting]| {
            let game = NewGame::from_settings(&settings(ids), &[]).unwrap();
            let (added, owned) = (pooled(&game), game.start.owned());
            let added = crate::starter_bags::less_owned(added, owned, |i| i).0;
            (added.len(), super::kept(&game))
        };
        assert_eq!(left(&[]), (0, false));
        assert_eq!(left(&[done]), (0, true), "he keeps them in a vanilla shop");
        assert_eq!(left(&[Setting::ShuffleMasks]), (8, true));
        assert_eq!(left(&[Setting::ShuffleMasks, done]), (0, true));
    }

    #[test]
    fn only_the_setting_pools_the_masks() {
        let mut new_game = NewGame::default();
        assert!(pooled(&new_game).is_empty());
        new_game.on.insert(Setting::ShuffleMasks.word().into());
        assert_eq!(pooled(&new_game).len(), 8);
    }

    fn runs(flow: &Flowchart, action: &str) -> bool {
        (0..flow.events.len() as u16)
            .any(|e| is_action(flow, e, action) && !flow.links_to(e).is_empty())
    }

    #[test]
    fn a_borrow_takes_nothing_back_and_never_asks_to_exchange() {
        let Some((shop, _)) = kept() else {
            return;
        };
        assert!(!runs(&shop, flow::EVENT_TRIGGER_REMOVE_OWNED_MASK));
        let asked = exchange_asks(&shop);
        assert_eq!(asked.len(), 2);
        assert!(asked.into_iter().all(|e| shop.links_to(e).is_empty()));
    }

    #[test]
    fn a_sale_leaves_the_mask_with_link() {
        let Some((_, common)) = kept() else {
            return;
        };
        let reached = flows::reachable_from(&common, sell_start(&common).unwrap());
        let add = flow::EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT;
        assert!(!reached.iter().any(|&e| is_action(&common, e, add)));
        assert!(!reached.is_empty());
    }

    #[test]
    fn rental_starts_with_the_lend() {
        let Some((shop, _)) = kept() else {
            return;
        };
        let lends = |e: u16| is_action(&shop, e, flow::EVENT_TRIGGER_BORROW_MASK_AT_SHOP);
        assert!(shop.entry_points.iter().any(|e| e.main.is_some_and(lends)));
    }
}
