//! The potion shop's bottle tutorial gives a bottle, lets a bug out, and
//! ends once Link catches the bug in that bottle. Until then the shopkeeper
//! only talks about the bug. A seed that deals the check another item may
//! leave Link no bottle to catch it with, so there the tutorial ends with the
//! gift. With the vanilla bottle it plays as the game has it. The
//! catch also puts the bottled bug on the shelf, a shop slot of its own, so
//! the gift does that too.
//!
//! Ending it is two cuts, not a retalk (#911). The keeper's bug lines are the
//! bug's own story — "use this empty bottle to recapture that fugitive bug" —
//! and no item fits in them; the line that hands the gift over, "Here you
//! are.", names no item at all. So the talk goes from its opening question
//! straight to that line, and the quest runs its `Playing` step before its
//! last one instead of after it: a quest left on `Playing` is a quest the
//! shopkeeper is still chasing a bug in, which is what he then talks about.
//!
//! What he hands over also has to look like it. One bottle stands in the shop
//! until the quest ends, and it is the gift's own display, not shop
//! decoration: the bottled goods on the shelves are placements of their own.
//! A dealt gift stands there as a stand-in that only shows it, and the flow
//! that takes the bottle offstage names that one instead.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use ounce_formats::{ActorPack, EventKind, Flowchart, Link, ModBuilder, Romfs, Value};

use super::{Call, GIFTS, get, item_at};
use crate::checks::{self, Drop};
use crate::flows::SET_BOOL;
use crate::flows::{self, GAME_DATA, param};
use crate::known::{Name, actor, field, flag, flow, item};
use crate::progressive::Lines;
use crate::settings::NewGame;
use crate::shows;
use crate::standins::{self, StandIn, Tables};
use crate::steps::PROGRESS;

pub(super) const FLOW: &Name = actor::NPC_HYLIA_020_SHOP_CHILD;
/// The call that gives the bottle.
pub(super) const CALL: &[Call] = &[get(flow::GET_IN_EVENT_NOT_TURN_FIXED_CAMERA_WARP_LINK)];
/// Set once the bug is caught, the tutorial's end.
pub(super) const CLEARED: &Name = flag::MARKET_ITEM_BOTTLE_TUTORIAL_EVENT_CLEARED;
/// Set as the bug is caught: the shelf slot selling a bottled bug shows.
const ON_SHELF: &Name = flag::MARKET_ITEM_BOTTLE_TUTORIAL_EVENT_SHOP_BOTTLE_INSECT_APPEARED;
/// Set once the chase is on. Begun and not ended, the shop door stays shut
/// from inside and the keeper warns Link about the bug behind it.
const STARTED: &Name = flag::MARKET_ITEM_BOTTLE_TUTORIAL_EVENT_STARTED;
/// What the tutorial leaves set: begun, ended, and the bug's bottle out on
/// the shelf. Setting these skips the gift, so only a harness does it, never
/// a seed.
pub const DONE: [&Name; 3] = [STARTED, CLEARED, ON_SHELF];

/// The keeper's question whether he's been talked to yet, which his bug story
/// hangs off.
const FIRST_TALK: &Name = flag::MARKET_DRUGSTORE_FIRST_TALK;
/// The keeper handing the gift over: "Here you are."
const HANDED: &Name = field::TALK_117;
/// The keeper telling Link to scoop the bug up, the last line of his bug
/// story, and the way back from the gift to the chase.
const SCOOP: &Name = field::TALK_103;
/// The quest step the chase runs on.
const PLAYING: &str = "Playing";

/// End the tutorial with its gift: the keeper hands it over
/// without a word about a bug, the bottled bug goes on the shelf, and the
/// quest's last step runs after its `Playing` one.
pub(super) fn ends_with_the_gift(flow: &mut Flowchart) -> Result<()> {
    let handed = said(flow, HANDED)?;
    // Neither way into the keeper's bug story. The way that marks him as
    // talked to still marks him, and then hands the gift over.
    let marked = sets(flow, FIRST_TALK)?;
    let asked = asks(flow, FIRST_TALK)?;
    let EventKind::Switch { cases, .. } = &flow.events[asked as usize].kind else {
        unreachable!("an ask is a switch");
    };
    let cases = cases.clone();
    for (n, (_, to)) in cases.iter().enumerate() {
        if *to != marked {
            flow.link(Link::Branch(asked, n), Some(handed))?;
        }
    }
    flow.link(Link::Next(marked), Some(handed))?;

    // The gift's fork goes on to the quest's own steps, in order: begun,
    // `Playing`, the shelf, ended, `Complete`. Begun stays set, or the shop
    // door tells Link about a bug that never got out.
    let started = sets(flow, STARTED)?;
    for link in flow.links_to(said(flow, SCOOP)?) {
        flow.link(link, Some(started))?;
    }
    // The shelf, on a copy of its own setter: the vanilla one goes on to
    // empty the bottle the bug was caught in, which is now the gift's.
    let mut shelf = flow.events[sets(flow, ON_SHELF)? as usize].kind.clone();
    let EventKind::Action { next, .. } = &mut shelf else {
        unreachable!("a setter is an action");
    };
    *next = Some(sets(flow, CLEARED)?);
    let shelf = flow.push(shelf);
    flow.link(Link::Next(playing(flow)?), Some(shelf))
}

/// The bottle standing in the shop, which the keeper hands over and the quest
/// ends with.
const PROP: &Name = actor::WEAPON_BOTTLE;
/// Its placement, in the Market's dynamic file.
pub const HASH: u64 = 6177505292770218128;
/// The stand-in that stands there for whatever the seed deals the gift.
const NEW: &str = "Obj_Rando_PotionGift";
/// The scene's string params naming an actor.
const ACTOR_NAME: &str = "ActorName";

/// What the gift's check holds: its vanilla item when the seed leaves it.
fn dealt(drops: &HashMap<u64, Drop>) -> &str {
    let gift = GIFTS.iter().find(|g| g.flow == FLOW).unwrap();
    item_at(drops, gift.hash(), gift.item)
}

/// Have the shop show what the seed deals the gift, as a stand-in built on
/// the standing bottle. Returns the fields its placement takes.
pub(crate) fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    drops: &HashMap<u64, Drop>,
    new_game: &NewGame,
) -> Result<Vec<String>> {
    let item = dealt(drops);
    if item == item::BOTTLE.get() {
        return Ok(Vec::new());
    }
    let shown = shows::shown(item, Lines::of(new_game));
    let placed = StandIn {
        name: NEW,
        // Built on the placed pickup's template, not on the bottle's own pack:
        // that one is a weapon's, and a weapon actor carrying this item's
        // equipment tables crashed the Market as it loaded (Mac, 2026-12-10).
        template: ActorPack::load(romfs, crate::pickups::TEMPLATES[0])?,
        item: standins::item_pack(romfs, shown, new_game)?,
        price: None,
        // Shown like a shop shelf item, standing where the bottle stood.
        stand: standins::Stand::ShelfAt(ActorPack::load(romfs, PROP)?),
        // The quest hands the gift over itself: the prop only shows it,
        // offering no take and granting nothing.
        display: true,
    }
    .build(builder, tables)
    .with_context(|| format!("the potion shop's stand-in for {shown}"))?;
    let mut fields = vec![format!("{HASH}.{}={NEW}", checks::GYAML)];
    fields.extend(placed.fields(HASH));
    Ok(fields)
}

/// Name the stand-in in the keeper's flow, when the seed deals the gift
/// something else: it takes the standing bottle offstage as the gift goes.
pub(crate) fn rename(
    romfs: &Romfs,
    rewrites: &mut flows::Rewrites,
    drops: &HashMap<u64, Drop>,
) -> Result<()> {
    if dealt(drops) == item::BOTTLE.get() {
        return Ok(());
    }
    flows::edit(romfs, rewrites, FLOW, bind)
}

/// Bind the stand-in wherever `flow` binds the standing bottle.
fn bind(flow: &mut Flowchart) -> Result<()> {
    let actor = (flow.actors.iter_mut()).find(|a| a.name == **PROP);
    actor
        .with_context(|| format!("{} has no {}", flow.name, PROP))?
        .name = NEW.into();
    for event in &mut flow.events {
        let EventKind::Action { params, .. } = &mut event.kind else {
            continue;
        };
        for (key, value) in params.iter_mut() {
            if key == ACTOR_NAME && value.as_str() == Some(PROP) {
                *value = Value::String(vec![NEW.into()]);
            }
        }
    }
    Ok(())
}

/// The one event in `flow` asking whether the Bool `name` is set.
fn asks(flow: &Flowchart, name: &Name) -> Result<u16> {
    let found: Vec<u16> = (0u16..)
        .zip(&flow.events)
        .filter(|(_, e)| match &e.kind {
            EventKind::Switch { params, .. } => param(params, GAME_DATA) == Some(name),
            _ => false,
        })
        .map(|(i, _)| i)
        .collect();
    let [one] = found[..] else {
        bail!("{FLOW} asks {name} {} times, not once", found.len());
    };
    Ok(one)
}

/// The one event in `flow` moving the quest to its `PLAYING` step.
fn playing(flow: &Flowchart) -> Result<u16> {
    let found: Vec<u16> = (flows::running(flow, PROGRESS).into_iter())
        .filter(|&i| match &flow.events[i as usize].kind {
            EventKind::Action { params, .. } => {
                flows::param(params, field::STEP_NAME) == Some(PLAYING)
            }
            _ => false,
        })
        .collect();
    let [one] = found[..] else {
        bail!("{FLOW} runs {PLAYING} {} times, not once", found.len());
    };
    Ok(one)
}

/// The one event in `flow` that sets `name`.
fn sets(flow: &Flowchart, name: &Name) -> Result<u16> {
    let found: Vec<u16> = (flows::running(flow, SET_BOOL).into_iter())
        .filter(|&i| match &flow.events[i as usize].kind {
            EventKind::Action { params, .. } => param(params, GAME_DATA) == Some(name),
            _ => false,
        })
        .collect();
    let [one] = found[..] else {
        bail!("{FLOW} sets {name} {} times, not once", found.len());
    };
    Ok(one)
}

/// The one talk in `flow` saying the line `label`.
fn said(flow: &Flowchart, label: &Name) -> Result<u16> {
    let says = |params: &ounce_formats::Params| {
        param(params, field::MESSAGE_ID).is_some_and(|m| m.rsplit(':').next() == Some(label.get()))
    };
    let talks: Vec<u16> = (0u16..)
        .zip(&flow.events)
        .filter(|(_, e)| match &e.kind {
            EventKind::Action { params, .. } => says(params),
            _ => false,
        })
        .map(|(i, _)| i)
        .collect();
    let [one] = talks[..] else {
        bail!("{FLOW} says {label} {} times", talks.len());
    };
    Ok(one)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::{BymlDoc, Romfs};

    use super::super::{GIFTS, give_all};
    use super::*;
    use crate::known::map;

    /// What `flow`'s event runs next: its own next, its cases, its branches,
    /// and the join they meet at.
    fn on(kind: &EventKind) -> Vec<u16> {
        let (next, cases, branches, join): (_, &[(u32, u16)], &[u16], _) = match kind {
            EventKind::Action { next, .. }
            | EventKind::Join { next }
            | EventKind::SubFlow { next, .. } => (*next, &[], &[], None),
            EventKind::Switch { cases, .. } | EventKind::SubFlowSwitch { cases, .. } => {
                (None, cases, &[], None)
            }
            EventKind::Fork { join, branches } => (None, &[], branches, Some(*join)),
            EventKind::Return { .. } => (None, &[], &[], None),
        };
        next.into_iter()
            .chain(cases.iter().map(|(_, to)| *to))
            .chain(branches.iter().copied())
            .chain(join)
            .collect()
    }

    /// Every event the tutorial's talk runs, in the order it can run them.
    fn runs(flow: &Flowchart, entry: &Name) -> Vec<u16> {
        let main = (flow.entry_points.iter())
            .find(|e| e.name == **entry)
            .and_then(|e| e.main)
            .unwrap();
        let mut ran = vec![main];
        let mut at = 0;
        while at < ran.len() {
            let next: Vec<u16> = on(&flow.events[ran[at] as usize].kind)
                .into_iter()
                .filter(|to| !ran.contains(to))
                .collect();
            ran.extend(next);
            at += 1;
        }
        ran
    }

    /// The line `flow`'s event `at` says, if it says one.
    fn line(flow: &Flowchart, at: u16) -> Option<&str> {
        match &flow.events[at as usize].kind {
            EventKind::Action { params, .. } => param(params, field::MESSAGE_ID),
            _ => None,
        }
    }

    /// The quest step `flow`'s event `at` runs, if it runs one.
    fn step(flow: &Flowchart, at: u16) -> Option<&str> {
        flows::running(flow, PROGRESS)
            .contains(&at)
            .then(|| flows::params_of(&flow.events[at as usize].kind))
            .flatten()
            .and_then(|p| flows::param(p, field::STEP_NAME))
    }

    /// The event on `ran` that sets the Bool `name`.
    fn setter(flow: &Flowchart, ran: &[u16], name: &Name) -> u16 {
        ran.iter()
            .copied()
            .find(|&e| {
                matches!(&flow.events[e as usize].kind, EventKind::Action { params, .. }
                    if param(params, GAME_DATA) == Some(name.get()))
            })
            .unwrap_or_else(|| panic!("{FLOW} never sets {name} on the talk's path"))
    }

    /// The tutorial's talk, as `give_all` writes it with its gift dealt
    /// `dealt`: its flow, and every event it runs, in order.
    fn talk(romfs: &Romfs, dealt: &Name) -> (Flowchart, Vec<u16>) {
        let gift = GIFTS.iter().find(|g| g.flow == FLOW).unwrap();
        let flows = crate::events::Flows::shared(romfs).unwrap();
        let drops = HashMap::from([(
            gift.hash(),
            crate::checks::Drop::from(dealt.get().to_owned()),
        )]);
        let mut rewrites = flows::Rewrites::default();
        give_all(
            romfs,
            &flows,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(FLOW)])
            .unwrap()
            .unwrap();
        let ran = runs(&flow, flow::ITEM_BOTTLE_TUTORIAL_EVENT_TALK);
        (flow, ran)
    }

    /// Something a seed can deal the gift in place of its bottle.
    const DEALT: &Name = item::DEKU_NUT;

    #[test]
    fn the_bottles_own_tutorial_is_the_games() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flows = crate::events::Flows::shared(&romfs).unwrap();
        let mut rewrites = flows::Rewrites::default();
        give_all(
            &romfs,
            &flows,
            &mut rewrites,
            &HashMap::new(),
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        assert!(!rewrites.contains_key(&flows::rel(FLOW)));
    }

    #[test]
    fn the_keeper_hands_it_over_and_says_nothing_about_a_bug() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (flow, ran) = talk(&romfs, DEALT);
        let said: Vec<&str> = ran.iter().filter_map(|&e| line(&flow, e)).collect();
        assert_eq!(
            said,
            [format!("EventFlowMsg/{FLOW}:{}", HANDED.get()).as_str()]
        );
    }

    #[test]
    fn the_quest_runs_its_steps_in_order_and_ends_on_its_last() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (flow, ran) = talk(&romfs, DEALT);
        let steps: Vec<&str> = ran.iter().filter_map(|&e| step(&flow, e)).collect();
        assert_eq!(steps, ["Playing", "Complete"]);
        // The shelf shows before the quest ends, and its setter goes on
        // to ending the quest: never to emptying a bottle, which is now
        // the gift's own.
        let shelf = setter(&flow, &ran, ON_SHELF);
        let EventKind::Action { next, .. } = &flow.events[shelf as usize].kind else {
            unreachable!("a setter is an action");
        };
        assert_eq!(*next, Some(setter(&flow, &ran, CLEARED)));
        assert!(ran.contains(&setter(&flow, &ran, STARTED)));
    }

    #[test]
    fn the_gift_gives_what_the_seed_dealt_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (flow, ran) = talk(&romfs, DEALT);
        let gives: Vec<u16> = ran
            .iter()
            .copied()
            .filter(|&e| {
                matches!(&flow.events[e as usize].kind, EventKind::SubFlow { params, .. }
                    if param(params, flag::ACTOR_NAME) == Some(DEALT.get()))
            })
            .collect();
        assert_eq!(gives.len(), 1);
    }

    /// The Banc file the bottle stands in.
    fn file() -> String {
        format!(
            "Banc/{}/{}_Dynamic.bcett.byml.zs",
            flag::MARKET,
            map::MARKET_CHILD
        )
    }

    #[test]
    fn the_bottle_stands_where_the_gift_is_handed_over() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let doc = BymlDoc::parse(&romfs.read(&file()).unwrap()).unwrap();
        let placed = (checks::actors(&doc.root).unwrap())
            .iter()
            .find(|a| checks::hash_of(a) == Some(HASH))
            .unwrap();
        assert_eq!(checks::str_field(placed, checks::GYAML), Some(PROP.get()));
    }

    #[test]
    fn the_flow_takes_the_stand_in_offstage() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = flows::load(&romfs, FLOW).unwrap().unwrap();
        bind(&mut flow).unwrap();
        let flow = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        assert!(flow.actors.iter().any(|a| a.name == NEW));
        assert!(!flow.actors.iter().any(|a| a.name == **PROP));
    }

    #[test]
    fn a_gift_left_vanilla_needs_no_stand_in() {
        assert_eq!(dealt(&HashMap::new()), item::BOTTLE.get());
    }

    #[test]
    fn the_stand_in_takes_the_bottle_s_place() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gift = GIFTS.iter().find(|g| g.flow == FLOW).unwrap();
        let drops = HashMap::from([(gift.hash(), Drop::from(item::BOOMERANG.get().to_owned()))]);
        let dir = scratch::dir("zootr-potion");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &drops,
            &NewGame::default(),
        )
        .unwrap();
        assert!(
            fields.contains(&format!("{HASH}.{}={NEW}", checks::GYAML)),
            "{fields:#?}"
        );
        tables.write(&mut builder).unwrap();
        builder.finish().unwrap();
        // The stand-in is an actor of its own, with a row in each table.
        let pack = crate::game::read_built(&romfs, &dir, &format!("Pack/Actor/{NEW}.pack.zs"));
        assert!(!pack.is_empty());
        standins::row(&tables.actor, NEW).unwrap();
        standins::row(&tables.game, NEW).unwrap();
        // It only shows the item: a sender with no clients in it, so no
        // take offers, and no pouch content of its own to grant.
        let pack = ActorPack::from_bytes(NEW, pack).unwrap();
        let sender = standins::path_of(&pack, field::ATTENTION_SENDER_REF).unwrap();
        let param = pack.resolve(&sender).unwrap().unwrap();
        match param.get(field::CLIENT_LIST.get()) {
            Some(ounce_formats::Byml::Array(list)) => assert!(list.is_empty()),
            other => panic!("the sender's client list: {other:?}"),
        }
        let own = format!(
            "Component/{}/{}.game__component__PouchContentParam.bgyml",
            field::POUCH_CONTENT_PARAM,
            NEW
        );
        assert!(pack.files().iter().all(|f| f != &own), "{own}");
        // The template's own pouch content stands in place of one.
        let pouch = standins::path_of(&pack, standins::POUCH).unwrap();
        assert!(pack.resolve(&pouch).unwrap().is_some(), "{pouch}");
    }
}
