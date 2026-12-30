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
use ounce_formats::{Byml, EventKind, Flowchart, Value};

use crate::checks::{GYAML, actors_mut, str_field, take_out};
use crate::flows::Rewrites;
use crate::flows::{self, Model, param};
use crate::holders::shops::MASK_SHELF;
use crate::known::{ActorName, ItemName, actor, entry, field, flow, item, scene};
use crate::menu_slots::keeps_masks;
use crate::ocarina::Models;
use crate::settings::{NewGame, Setting};

/// The eight masks, as the pool holds them.
pub const ALL: [&ItemName; 8] = [
    item::MASK_KEATON,
    item::MASK_SKULL,
    item::MASK_SPOOKY,
    item::MASK_BUNNY,
    item::MASK_GORON,
    item::MASK_ZORA,
    item::MASK_GERUDO,
    item::MASK_TRUTH,
];

/// The mask shop's keeper.
const KEEPER: &ActorName = actor::NPC_HYLIA_023_SHOP_CHILD;

/// The masks `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> Vec<ItemName> {
    let on = new_game.on.has(Setting::ShuffleMasks);
    ALL.iter().filter(|_| on).map(|m| **m).collect()
}

/// What a borrow and a sale run, and the shut shop's door, for `new_game`.
pub fn write(new_game: &NewGame, rewrites: &mut Rewrites) -> Result<()> {
    if keeps_masks(new_game) {
        keep(rewrites)?;
    }
    if new_game.on.has(Setting::ShuffleMasks) {
        let talk = Models::of(&flows::timeline(rewrites.romfs(), scene::SY_OCARINA)?)?.plain;
        rewrites.edit(KEEPER.flow(), |shop| keeperless(shop, &talk))?;
    }
    Ok(())
}

/// The shop's flow with its keeper gone from the map, as [`shut`] leaves it.
/// The door's flow names him, whatever it goes on to say, so the game would
/// make another beside Link, through the door, and stops for good when it
/// can't. The door says its line itself, as `talk` does.
fn keeperless(shop: &mut Flowchart, talk: &Model) -> Result<()> {
    let met = flows::reachable(shop, entry::CHECK_RESTRICTED_DOOR)?;
    let his = flows::running(shop, (KEEPER, entry::EVENT_TALK));
    let his = his.into_iter().filter(|at| met.contains(at)).collect();
    let line = flows::one(shop, his, "lines of the keeper's at his door")?;
    let id = flows::params_of(&shop.events[line as usize].kind)
        .and_then(|p| param(p, field::MESSAGE_ID))
        .context("the keeper's line has no text")?;
    let sets = [
        (field::MESSAGE_ID, flows::string(id)),
        (field::IS_CLOSE_DIALOG, Value::Bool(vec![true])),
    ];
    let says = talk.push(shop, sets, shop.next(line))?;
    shop.link_all(shop.links_to(line), Some(says))?;
    (shop.actors.iter_mut())
        .filter(|a| a.name == KEEPER.get())
        .try_for_each(flows::only_if_there)
}

/// A borrow and a sale that leave Link's masks with him.
fn keep(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(flow::DISPLAY_SHOP, |shop| {
        skip_action(shop, entry::EVENT_TRIGGER_REMOVE_OWNED_MASK)?;
        skip_exchange(shop)
    })?;
    rewrites.edit(flow::NPC_COMMON, |common| {
        let takes = (flows::reachable(common, entry::SELL_MASK)?.into_iter())
            .filter(|&e| is_action(common, e, entry::EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT));
        let take = flows::one(common, takes.collect(), "takes by SellMask")?;
        flows::step_over(common, take)
    })
}

/// Takes the masks off the shelf in `root`, a map's placements, and their
/// keeper from behind it, with masks shuffled: the shop reads sold out, as
/// Ship's reads with its keeper gone. Returns whether any went.
pub fn shut(root: &mut Byml, new_game: &NewGame) -> Result<bool> {
    if !new_game.on.has(Setting::ShuffleMasks) {
        return Ok(false);
    }
    let mut went = false;
    for placed in actors_mut(root)? {
        let shop = str_field(placed, GYAML).is_some_and(|name| {
            // Him, or his statue while his soul is missing.
            name.starts_with(KEEPER.get()) || name.starts_with(MASK_SHELF)
        });
        if shop {
            take_out(placed)?;
            went = true;
        }
    }
    Ok(went)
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
    let at = (0..flow.events.len() as u16).filter(|&e| is_action(flow, e, action));
    let at = flows::one(flow, at.collect(), format_args!("events running {action}"))?;
    flows::step_over(flow, at)
}

/// The events that ask "You already have an item checked out. Did you
/// want to exchange it?". The shop runs that line twice.
fn exchange_asks(shop: &Flowchart) -> Vec<u16> {
    let line = format!("{}/{}:{}", field::EVENT_FLOW_MSG, KEEPER, field::TALK_30);
    shop.matching(|kind| match kind {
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
        let choice = shop.next(ask);
        let choice = choice.context("nothing follows the exchange line")?;
        let yes = shop.case(choice, EventKind::YES)?;
        shop.link_all(shop.links_to(ask), Some(yes))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{NEVER, actors, load_banc};
    use crate::known::{area, map};
    use crate::vocab::{Item, MASKS};
    use crate::world::presence_of;

    /// The shop and the buyers' common flow, as `new_game` writes them.
    fn read(new_game: &NewGame) -> Option<(Flowchart, Flowchart)> {
        let romfs = crate::game::dev_dump()?;
        let mut rewrites = Rewrites::new(&romfs);
        write(new_game, &mut rewrites).unwrap();
        let read = |name| rewrites.flow(name).unwrap();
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
        let file = crate::placed::static_file(area::MARKET, map::MARKET_CHILD);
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
        let mut rewrites = Rewrites::new(&romfs);
        write(&NewGame::default(), &mut rewrites).unwrap();
        assert!(rewrites.is_empty());

        let randomizer = NewGame {
            randomized: true,
            ..NewGame::default()
        };
        let (shop, _) = read(&randomizer).unwrap();
        assert!(!runs(&shop, entry::EVENT_TRIGGER_REMOVE_OWNED_MASK));

        // A starting mask stays his while the shop lends the rest.
        let new_game = NewGame {
            start: crate::starting::Start::of(&[Item::SkullMask]),
            ..NewGame::default()
        };
        let (shop, _) = read(&new_game).unwrap();
        assert!(!runs(&shop, entry::EVENT_TRIGGER_REMOVE_OWNED_MASK));
    }

    #[test]
    fn the_shut_door_calls_up_no_keeper_with_masks_shuffled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Who says which lines at the door, and how the flow finds him.
        let door = |new_game: &NewGame| {
            let mut rewrites = Rewrites::new(&romfs);
            write(new_game, &mut rewrites).unwrap();
            let shop = rewrites.flow(KEEPER.flow()).unwrap();
            let met = flows::reachable(&shop, entry::CHECK_RESTRICTED_DOOR).unwrap();
            let says = |who: &ActorName| {
                (flows::events(&shop, (who, entry::EVENT_TALK)).into_iter())
                    .filter(|(at, _)| met.contains(at))
                    .map(|(_, p)| param(p, field::MESSAGE_ID).unwrap().to_owned())
                    .collect::<Vec<_>>()
            };
            let made = (shop.actors.iter())
                .filter(|a| a.name == KEEPER.get())
                .any(|a| {
                    let how = flows::held(&a.params, field::EVENT_MEMBER_CREATE_METHOD.get());
                    how != Some(&Value::Int(vec![flows::IF_THERE]))
                });
            (says(KEEPER), says(actor::SYSTEM_TEXT_NPC), made)
        };
        let (his, none, made) = door(&NewGame::default());
        assert_eq!((his.len(), none.len(), made), (1, 0, true));

        let mut new_game = NewGame::default();
        new_game.on.insert(Setting::ShuffleMasks);
        assert_eq!(door(&new_game), (none, his, false));
    }

    #[test]
    fn a_starting_word_names_each_mask() {
        let start = crate::starting::Start::of(&MASKS);
        let held: std::collections::BTreeSet<_> = start.owned().into_iter().collect();
        assert_eq!(held, ALL.iter().map(|m| **m).collect());
    }

    #[test]
    fn mask_quest_done_takes_the_masks_out_of_the_pool() {
        let settings = |ids: &[Setting]| {
            crate::settings::Settings::from_iter(ids.iter().map(|&i| (i, true.into())))
        };
        let done = Setting::MaskQuestDone;
        // The masks a seed's pool is left with.
        let left = |ids: &[Setting]| {
            let game = crate::start_edits::new_game(&settings(ids)).unwrap();
            let (added, owned) = (pooled(&game), game.start.owned());
            let added = crate::pool::less_owned(added, owned, |i| *i).0;
            (added.len(), keeps_masks(&game))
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
        new_game.on.insert(Setting::ShuffleMasks);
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
        assert!(!runs(&shop, entry::EVENT_TRIGGER_REMOVE_OWNED_MASK));
        let asked = exchange_asks(&shop);
        assert_eq!(asked.len(), 2);
        assert!(asked.into_iter().all(|e| shop.links_to(e).is_empty()));
    }

    #[test]
    fn a_sale_leaves_the_mask_with_link() {
        let Some((_, common)) = kept() else {
            return;
        };
        let reached = flows::reachable(&common, entry::SELL_MASK).unwrap();
        let add = entry::EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT;
        assert!(!reached.iter().any(|&e| is_action(&common, e, add)));
        assert!(!reached.is_empty());
    }

    #[test]
    fn rental_starts_with_the_lend() {
        let Some((shop, _)) = kept() else {
            return;
        };
        let lends = |e: u16| is_action(&shop, e, entry::EVENT_TRIGGER_BORROW_MASK_AT_SHOP);
        assert!(shop.entry_points.iter().any(|e| e.main.is_some_and(lends)));
    }
}
