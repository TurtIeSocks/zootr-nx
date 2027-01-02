//! What the get window says: nothing for junk, and "FOOL!" alone for a trap.
//! The window shows its two lines as two talks, so before them the seed asks
//! whether the window names an item it's to say less for, and steps over
//! what it leaves out. That covers `GetPouchContent`'s default window and
//! every inline grant a setting copied into its own flow ([`crate::grant`]).
//!
//! Junk lying on the ground isn't even held up ([`no_hold`]), nor is a
//! sign's ([`add_take`]). Hearts and
//! Gold Skulltula Tokens go as junk does: their counter says it all
//! ([`collected`]).

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart, Link, Value};
use ounce_romfs::Romfs;

use crate::collected;
use crate::flows::{self, IS_STRING, Model, Rewrites, param};
use crate::grant::{self, GET_LINES, POUCH};
use crate::ice_traps::JUNK;
use crate::items::{self, Category, Item};
use crate::known::{
    ActorName, EntryName, FlagName, FlowName, ItemName, actor, entry, field, flag, flow, item,
    scene,
};
use crate::notice::POPUP;

/// A vanilla flow that asks [`IS_STRING`], to copy.
const ASKS: &FlowName = flow::DISPLAY_SHOP;
/// The item the get window names.
const NAMED: &FlagName = flag::UI_MESSAGE_TARGET_ACTOR_NAME;

/// How many frames Link holds junk up: with one, the item was gone before it
/// showed (played 2026-12-28).
const HOLD: i32 = 40;

/// The get of a pickup lying in the world.
const PICKUP: &FlowName = scene::SY_GET;
/// What that get asks of the pickup, in the order a loose drop's take does
/// it: a first bag, the pouch, the counter, the heal and its end.
const NAME: (&ActorName, &EntryName) = pickup(entry::EVENT_TRIGGER_SET_OWN_NAME_TO_MESSAGE);
const FIRST_BAG: (&ActorName, &EntryName) =
    pickup(entry::EVENT_TRIGGER_GET_FIRST_EXPANSION_MAX_NUM_ACTOR);
const ADD: (&ActorName, &EntryName) = pickup(entry::EVENT_TRIGGER_ADD_OWN_TO_POUCH);
const CURES: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_QUERY_IS_RECOVER_HEART_OR_MP_ACTOR,
);
const HEAL: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_RECOVER_BY_CURE_ITEM,
);
const LEAVE: (&ActorName, &EntryName) = pickup(entry::EVENT_TRIGGER_REQUEST_DEATH);
/// Why a loose drop leaves as Link takes it, which has its own sound. The
/// get's reason has none.
const TAKEN: i32 = 4;

/// The pickup's own `does`, as its get runs it.
const fn pickup(does: &'static EntryName) -> (&'static ActorName, &'static EntryName) {
    (actor::POUCH_CONTENT_GUEST_PERFORMER, does)
}

/// Where a get heals Link and fills his heart gauge: a get's own, and the
/// shop's.
const HEALS: [&EntryName; 2] = [CHECK_HEART, entry::CHECK_HEART_SHOP];
const CHECK_HEART: &EntryName = entry::CHECK_HEART;
const WAIT: (&ActorName, &EntryName) = (actor::EVENT_SYSTEM_ACTOR, entry::EVENT_WAIT);
/// The gauge filling up, which the heal waits for.
const FILLS: (&ActorName, &EntryName) = (
    actor::UI_SYSTEM_ACTOR,
    entry::EVENT_START_RECOVER_OR_ADD_HEART_GAUGE,
);
/// The longest of the heal's waits that isn't there to hold Link: the one
/// between the heal and the gauge.
const SETTLES: i32 = 3;

/// The get windows [`POUCH`] keeps for a heart and for a token, in the place
/// of the default one.
const OWN_WINDOWS: [&EntryName; 2] = [
    entry::OPEN_GET_WINDOW_HEART_PIECE,
    entry::OPEN_GET_WINDOW_TOKEN_GOLD,
];

/// What [`POUCH`] opens the wallet's display with before a grant, and closes
/// it with after.
const WALLET: [&EntryName; 2] = [entry::OPEN_RUPEE_UI_IF_NEED, entry::CLOSE_RUPEE_UI_IF_NEED];

/// Our entry of [`PICKUP`] that gives Link its `ActorName` where he stands,
/// with no pose, window or wait: the pouch, then the counter.
const TAKE: &str = "Rando_Take";

/// How the name of an item that brings several of another reads.
const BUNDLE: &str = "Bundle";
/// How a menu slot's name starts, which no get ever names.
const SLOT: &str = "Pouch_";

/// Ammo by the piece, which the pouch files as an item.
const SINGLES: [&ItemName; 9] = [
    item::BOMB,
    item::OBJ_BOMB,
    item::BOMBCHU,
    item::OBJ_BOMBCHU,
    item::DEKU_NUT,
    item::OBJ_DEKU_NUT,
    item::DEKU_STICK,
    item::OBJ_DEKU_STICK,
    item::SHOP_DEKU_STICK,
];

/// Whether `item`'s get says nothing: it's [`JUNK`], ammo the pouch files as
/// an item, by the piece or the bundle, or one its counter says it all for.
fn is_silent(item: &Item) -> bool {
    let name = item.item;
    let bundle = || item.category() == Category::Item && name.contains(BUNDLE);
    !name.starts_with(SLOT)
        && (JUNK.contains(&item.category())
            || SINGLES.contains(&&name)
            || collected::counts(&name)
            || bundle())
}

/// Every item whose get says nothing in a randomizer.
pub fn silent(romfs: &Romfs) -> Result<Vec<ItemName>> {
    let all = items::scan(romfs)?;
    Ok((all.iter().filter(|i| is_silent(i)).map(|i| i.item)).collect())
}

/// The two calls the check copies.
struct Models {
    is_string: Model,
    /// A frame's wait.
    wait: Model,
    /// [`HOLD`]'s.
    hold: Model,
}

impl Models {
    fn load(romfs: &Romfs) -> Result<Self> {
        let wait = grant::frame(&flows::timeline(romfs, POUCH)?)?;
        let mut hold = wait.clone();
        flows::set(&mut hold.params, field::FRAMES, Value::Int(vec![HOLD]))?;
        Ok(Self {
            is_string: Model::first(&flows::timeline(romfs, ASKS)?, IS_STRING)?,
            wait,
            hold,
        })
    }
}

/// The talk at `e`'s message, if it is one.
fn says(flow: &Flowchart, e: u16) -> Option<&str> {
    match &flow.events[e as usize].kind {
        EventKind::Action { params, .. } => param(params, field::MESSAGE_ID),
        _ => None,
    }
}

/// Each get line talk in `flow` whose next is the caption talk.
fn windows(flow: &Flowchart) -> Vec<(u16, u16)> {
    (0u16..)
        .zip(&flow.events)
        .filter_map(|(e, event)| match event.kind {
            EventKind::Action {
                next: Some(next), ..
            } if says(flow, e) == Some(&GET_LINES[0])
                && says(flow, next) == Some(&GET_LINES[1]) =>
            {
                Some((e, next))
            }
            _ => None,
        })
        .collect()
}

/// What follows the window's `caption`.
fn after(flow: &Flowchart, caption: u16) -> Option<u16> {
    flows::next_of(&flow.events[caption as usize].kind).flatten()
}

/// Between `line` and `caption`, one question per name in `traps`: a
/// trap's window waits a frame and goes on past the caption.
fn skip_caption(
    flow: &mut Flowchart,
    models: &Models,
    traps: &[ItemName],
    (line, caption): (u16, u16),
) -> Result<()> {
    let past = models.wait.push(flow, [], after(flow, caption))?;
    let traps = traps.iter().map(|trap| (trap.get(), past));
    let first = (models.is_string).match_string(flow, NAMED, traps, caption)?;
    flow.link(Link::Next(line), Some(first))
}

/// In the place of `line`, so all that led to it leads here, one question
/// per name in `junk`: its window goes on past both lines. `line` itself
/// moves behind the questions.
fn skip_both(
    flow: &mut Flowchart,
    models: &Models,
    junk: &[ItemName],
    (line, caption): (u16, u16),
) -> Result<()> {
    // Only the get flow has Link hold the item up: a grant made inline shows
    // its text alone.
    let held = match flow.name == POUCH.get() {
        true => &models.hold,
        false => &models.wait,
    };
    let past = held.push(flow, [], after(flow, caption))?;
    let moved = u16::try_from(flow.events.len())?;
    flow.events.push(flow.events[line as usize].clone());
    let junk = junk.iter().map(|item| (item.get(), past));
    let first = (models.is_string).match_string(flow, NAMED, junk, moved)?;
    // A grant right before the window names its item a frame late: asked at
    // once, a cow's rupee answered for the item got before it.
    let named = models.wait.push(flow, [], Some(first))?;
    flow.events[line as usize] = flow.events[named as usize].clone();
    Ok(())
}

/// Step over the caption for `traps` in every get window the seed has.
pub fn one_page(rewrites: &mut Rewrites, traps: &[ItemName]) -> Result<()> {
    each_window(rewrites, traps, skip_caption)
}

/// Step over both lines for `junk` in every get window the seed has. Before
/// [`one_page`], which finds the lines where this moves them.
pub fn no_page(rewrites: &mut Rewrites, junk: &[ItemName]) -> Result<()> {
    rewrites.edit(POUCH, |flow| {
        for window in OWN_WINDOWS {
            let calls = flows::calls(flow, window);
            ensure!(!calls.is_empty(), "{} never calls {window}", flow.name);
            for call in calls {
                if let EventKind::SubFlow { entry_point, .. } = &mut flow.events[call as usize].kind
                {
                    *entry_point = entry::DEFAULT_GET_MESSAGE.to_string();
                }
            }
        }
        Ok(())
    })?;
    each_window(rewrites, junk, skip_both)
}

/// Has the get leave the wallet's display out, which held Link until it had
/// opened, counted and closed: the counter over him counts his rupees too.
pub fn no_wallet_hold(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(POUCH, |flow| {
        for wallet in WALLET {
            let calls = flows::calls(flow, wallet);
            ensure!(!calls.is_empty(), "{} never calls {wallet}", flow.name);
            for call in calls {
                flows::step_over(flow, call)?;
            }
        }
        Ok(())
    })
}

/// Add [`TAKE`], for a [`taking`] to call. Its grant adds a heart to the
/// gauge itself: with [`CHECK_HEART`] after it, a container added two.
pub fn add_take(rewrites: &mut Rewrites) -> Result<()> {
    let charts = grant::Models::load(rewrites.romfs())?;
    let inline = grant::Models::of(charts.each_ref())?;
    rewrites.edit(PICKUP, |flow| {
        let item = Value::Argument(field::ACTOR_NAME.to_string());
        let take = inline.count(flow, item, None)?;
        flow.add_entry(TAKE, take)
    })
}

/// A call to [`TAKE`] for `item`, one of [`silent`]'s. The event making it
/// binds [`PICKUP`].
pub fn taking(item: &ItemName) -> EventKind {
    EventKind::SubFlow {
        next: None,
        params: vec![(field::ACTOR_NAME.to_string(), flows::string(item))],
        flowchart: PICKUP.to_string(),
        entry_point: TAKE.to_owned(),
    }
}

/// Has a heart heal Link and fill his gauge as he goes on: the get waited two
/// seconds and more for it.
pub fn no_heal_hold(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(PICKUP, |flow| {
        for heal in HEALS {
            let runs = flows::reachable(flow, heal)?;
            let of = |what| {
                let all = flows::running(flow, what).into_iter();
                all.filter(|e| runs.contains(e)).collect::<Vec<_>>()
            };
            let (waits, fills) = (of(WAIT), of(FILLS));
            ensure!(!fills.is_empty(), "{heal} never fills the gauge");
            for e in waits {
                let params = flows::params_mut(&mut flow.events[e as usize].kind);
                if flows::int(params, field::FRAMES).is_some_and(|n| n > SETTLES) {
                    flows::set(params, field::FRAMES, Value::Int(vec![1]))?;
                }
            }
            for e in fills {
                let params = flows::params_mut(&mut flow.events[e as usize].kind);
                flows::set(params, field::IS_WAIT_END, Value::Bool(vec![false]))?;
            }
        }
        Ok(())
    })
}

/// Has Link take each of `junk` off the ground as he takes a loose drop,
/// with no pose, camera or wait. It's still an event, since only that marks
/// a check he takes with no room for its item ([`crate::standins`]).
pub fn no_hold(rewrites: &mut Rewrites, junk: &[ItemName]) -> Result<()> {
    let models = Models::load(rewrites.romfs())?;
    rewrites.edit(PICKUP, |flow| {
        let get = flow.start(PICKUP)?;
        let [name, bag, add, count, heal, leave] =
            [NAME, FIRST_BAG, ADD, POPUP, HEAL, LEAVE].map(|what| Model::first(flow, what));
        let cures = Model::first(flow, CURES)?;

        let leave = leave?;
        let reason = [(field::DEATH_REASON, Value::Int(vec![TAKEN]))];
        let loose = leave.push(flow, reason, None)?;
        let heal = heal?.push(flow, [], Some(loose))?;
        let cures = cures.ask(flow, [], heal, loose)?;
        // A piece and a token see the get's own reason, and no other, as
        // being taken: only then are they, or a token's Skulltula, gone for
        // good.
        let got = leave.push(flow, [], None)?;
        let gauge = *(flows::calls(flow, CHECK_HEART).first()).context("no get heals")?;
        let gauge = flow.copy(gauge, Some(got));
        let (bag, add, count) = (bag?, add?, count?);
        let mut take = |then| {
            let count = count.push(flow, [], Some(then))?;
            let add = add.push(flow, [], Some(count))?;
            bag.push(flow, [], Some(add))
        };
        let (take, take_heart, take_token) = (take(cures)?, take(gauge)?, take(got)?);

        let junk = junk.iter().map(|item| {
            let takes = match item {
                heart if collected::is_heart(heart) => take_heart,
                token if collected::counts(token) => take_token,
                _ => take,
            };
            (item.get(), takes)
        });
        let first = (models.is_string).match_string(flow, NAMED, junk, get)?;
        // Named a frame late, as in a window ([`skip_both`]).
        let named = models.wait.push(flow, [], Some(first))?;
        let name = name?.push(flow, [], Some(named))?;
        flow.set_start(PICKUP, Some(name))
    })
}

/// Steps over some of a window, given as its two lines, for the names given.
type Skip = fn(&mut Flowchart, &Models, &[ItemName], (u16, u16)) -> Result<()>;

/// Run `skip` for `names` on `GetPouchContent`'s window and each rewritten
/// flow's inline grants.
fn each_window(rewrites: &mut Rewrites, names: &[ItemName], skip: Skip) -> Result<()> {
    let romfs = rewrites.romfs();
    if names.is_empty() {
        return Ok(());
    }
    let models = Models::load(romfs)?;
    let pouch = flows::rel(POUCH);
    if !rewrites.contains_key(&pouch) {
        rewrites.insert(pouch.clone(), romfs.read(&pouch)?);
    }
    let caption = GET_LINES[1].as_bytes();
    let mut default = false;
    for (rel, data) in rewrites.iter_mut() {
        if !data.windows(caption.len()).any(|w| w == caption) {
            continue;
        }
        let Some(mut flow) = Flowchart::parse(data).with_context(|| format!("parsing {rel}"))?
        else {
            continue;
        };
        let sites = windows(&flow);
        default |= *rel == pouch && !sites.is_empty();
        for site in &sites {
            skip(&mut flow, &models, names, *site).with_context(|| format!("editing {rel}"))?;
        }
        if !sites.is_empty() {
            *data = flow.to_bytes();
        }
    }
    ensure!(default, "{pouch} has no get window to step over");
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::File;
    use ounce_romfs::ActorPack;

    use super::*;
    use crate::flows::string;
    use crate::game::dev_dump;
    use crate::known::entry;

    fn fake_traps() -> [ItemName; 2] {
        ["Item_FakeTrap1", "Item_FakeTrap2"].map(ItemName::of)
    }

    fn fake_junk() -> [ItemName; 3] {
        ["Item_FakeJunk1", "Item_FakeJunk2", "Item_FakeJunk3"].map(ItemName::of)
    }

    /// The messages `flow` shows from `start` when the window names `item`,
    /// answering each name question.
    fn shown(flow: &Flowchart, start: u16, item: &str) -> Vec<String> {
        let mut out = vec![];
        let mut at = Some(start);
        while let Some(e) = at {
            at = match &flow.events[e as usize].kind {
                EventKind::Action { next, .. } => {
                    out.extend(says(flow, e).map(str::to_owned));
                    *next
                }
                kind @ EventKind::Switch { params, .. } => {
                    kind.case(match param(params, field::VALUE) == Some(item) {
                        true => EventKind::YES,
                        false => EventKind::NO,
                    })
                }
                other => panic!("unexpected event {other:?}"),
            };
        }
        out
    }

    /// What [`taken`] says for a call of the heart check.
    const GAUGE: &str = "gauge";

    /// What the pickup's get runs for `item`, and the reason it leaves with,
    /// up to the vanilla get's start (`None`) or its own end.
    fn taken(
        flow: &Flowchart,
        get: u16,
        item: &ItemName,
        cures: bool,
    ) -> Option<(Vec<&'static str>, i32)> {
        let (mut out, mut reason) = (vec![], None);
        let mut at = Some(flow.start(PICKUP).unwrap());
        while let Some(e) = at.filter(|&e| e != get) {
            let is = |what| flows::running(flow, what).contains(&e);
            at = match &flow.events[e as usize].kind {
                EventKind::Action { next, .. } => {
                    let runs = [NAME, FIRST_BAG, ADD, POPUP, HEAL, LEAVE];
                    out.extend(runs.into_iter().filter(|&w| is(w)).map(|w| w.1.get()));
                    if let Some(Value::Int(n)) = flows::held_at(flow, e, field::DEATH_REASON) {
                        reason = Some(n[0]);
                    }
                    *next
                }
                EventKind::SubFlow {
                    entry_point, next, ..
                } if entry_point == CHECK_HEART.get() => {
                    out.push(GAUGE);
                    *next
                }
                kind @ EventKind::Switch { params, .. } => {
                    let yes = match is(CURES) {
                        true => cures,
                        false => param(params, field::VALUE) == Some(item.get()),
                    };
                    kind.case(if yes { EventKind::YES } else { EventKind::NO })
                }
                other => panic!("unexpected event {other:?}"),
            };
        }
        at.is_none().then(|| (out, reason.unwrap()))
    }

    #[test]
    fn junk_on_the_ground_is_added_with_no_hold_and_the_rest_get_the_game_s_own() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        let get = flows::timeline(&romfs, PICKUP).unwrap();
        let get = get.start(PICKUP).unwrap();
        no_hold(&mut rewrites, &fake_junk()).unwrap();
        let flow = rewrites.flow(PICKUP).unwrap();
        let runs = |what: &[(&ActorName, &EntryName)]| -> Vec<_> {
            what.iter().map(|w| flows::said(*w).1).collect()
        };
        for junk in fake_junk() {
            let took = |cures| taken(&flow, get, &junk, cures).unwrap();
            let adds = runs(&[NAME, FIRST_BAG, ADD, POPUP, LEAVE]);
            assert_eq!(took(false), (adds, TAKEN));
            let heals = runs(&[NAME, FIRST_BAG, ADD, POPUP, HEAL, LEAVE]);
            assert_eq!(took(true), (heals, TAKEN));
        }
        assert_eq!(taken(&flow, get, item::HOOKSHOT, false), None);
    }

    #[test]
    fn a_heart_on_the_ground_fills_the_gauge_and_a_token_only_counts() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        let get = flows::timeline(&romfs, PICKUP).unwrap();
        let get = get.start(PICKUP).unwrap();
        let [piece, token] = [item::OBJ_HEART_PIECE, item::OBJ_TOKEN_GOLD];
        no_hold(&mut rewrites, &[*piece, *token]).unwrap();
        let flow = rewrites.flow(PICKUP).unwrap();
        let took = |item| taken(&flow, get, item, false).unwrap().0;
        let [name, bag, add, count, leave] =
            [NAME, FIRST_BAG, ADD, POPUP, LEAVE].map(|what| flows::said(what).1);
        assert_eq!(took(piece), [name, bag, add, count, GAUGE, leave]);
        assert_eq!(took(token), [name, bag, add, count, leave]);
    }

    /// The kind of node that picks a child by a number.
    const ASKS_NUMBER: u16 = 1;

    /// The reasons for leaving that `item`'s own graph acts on.
    fn heeds(romfs: &Romfs, item: &ItemName) -> Vec<u32> {
        let pack = ActorPack::load(romfs, item).unwrap();
        let graph = (pack.files().into_iter())
            .find(|f| f.ends_with(".root.ainb") && !f.ends_with(".event.root.ainb"))
            .unwrap();
        let graph = File::parse(pack.raw(&graph).unwrap()).unwrap();
        let asks = graph.find_kind(ASKS_NUMBER).unwrap();
        // Its last child is for any other reason.
        let mut cases = graph.child_extras(asks).unwrap();
        cases.pop();
        cases.into_iter().map(|case| case[1]).collect()
    }

    #[test]
    fn a_piece_and_a_token_leave_for_the_reason_that_keeps_them_gone() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        let get = flows::timeline(&romfs, PICKUP).unwrap();
        let get = get.start(PICKUP).unwrap();
        let keep = [
            item::OBJ_HEART_PIECE,
            item::OBJ_GERUDO_VALLEY_HEART_PIECE,
            item::OBJ_HEART_PIECE_DIGGING_HOLE,
            item::OBJ_TOKEN_GOLD,
        ];
        no_hold(&mut rewrites, &keep.map(|item| *item)).unwrap();
        let flow = rewrites.flow(PICKUP).unwrap();
        for item in keep {
            let (_, reason) = taken(&flow, get, item, false).unwrap();
            let heeds = heeds(&romfs, item);
            assert!(
                heeds.contains(&(reason as u32)),
                "{item}: {reason} of {heeds:?}"
            );
        }
    }

    #[test]
    fn a_heal_holds_link_for_a_moment() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        let held = |flow: &Flowchart, heal: &EntryName| -> Vec<i32> {
            let runs = flows::reachable(flow, heal).unwrap();
            let waits = flows::running(flow, WAIT).into_iter();
            let frames = |e| match flows::held_at(flow, e, field::FRAMES) {
                Some(Value::Int(n)) => n[0],
                other => panic!("event {e} waits {other:?}"),
            };
            waits.filter(|e| runs.contains(e)).map(frames).collect()
        };
        let was = flows::timeline(&romfs, PICKUP).unwrap();
        no_heal_hold(&mut rewrites).unwrap();
        let flow = rewrites.flow(PICKUP).unwrap();
        for heal in HEALS {
            assert!(held(&was, heal).contains(&120), "{heal}");
            assert!(held(&flow, heal).iter().all(|&n| n <= SETTLES), "{heal}");
        }
        let waits = |flow: &Flowchart| -> Vec<bool> {
            let fills = flows::running(flow, FILLS).into_iter();
            let ends = |e| match flows::held_at(flow, e, field::IS_WAIT_END) {
                Some(Value::Bool(b)) => b[0],
                other => panic!("event {e} ends {other:?}"),
            };
            fills.map(ends).collect()
        };
        assert_eq!(waits(&was), [true; 2]);
        assert_eq!(waits(&flow), [false; 2]);
    }

    #[test]
    fn a_rupee_s_get_never_waits_for_the_wallet() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        no_wallet_hold(&mut rewrites).unwrap();
        let was = flows::timeline(&romfs, POUCH).unwrap();
        let flow = rewrites.flow(POUCH).unwrap();
        let runs = |flow: &Flowchart| {
            flows::reachable(flow, entry::GET_POUCH_CONTENT_BY_ACTOR_NAME).unwrap()
        };
        for wallet in WALLET {
            assert!(!flows::calls(&was, wallet).is_empty(), "{wallet}");
            let calls = flows::calls(&flow, wallet).into_iter();
            assert_eq!(calls.filter(|e| runs(&flow).contains(e)).count(), 0);
        }
        // The grant is still on its way.
        let grant = flows::only(&flow, flows::GRANT).unwrap();
        assert!(runs(&flow).contains(&grant));
    }

    #[test]
    fn a_take_adds_the_item_once_and_counts_it() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        add_take(&mut rewrites).unwrap();
        let flow = rewrites.flow(PICKUP).unwrap();
        let grant = flow.start(TAKE).unwrap();
        assert!(flows::running(&flow, flows::GRANT).contains(&grant));
        // Or it would leave a heart to the check that nothing runs.
        let own = flows::held_at(&flow, grant, field::IS_GET_EVENT);
        assert_eq!(own, Some(&Value::Bool(vec![false])));
        let count = flow.next(grant).unwrap();
        assert!(flows::running(&flow, POPUP).contains(&count));
        assert_eq!(flow.next(count), None);
        let passed = Value::Argument(field::ACTOR_NAME.to_string());
        for (e, key) in [(grant, field::ACTOR), (count, field::ACTOR_NAME)] {
            assert_eq!(flows::held_at(&flow, e, key), Some(&passed));
        }
    }

    fn default_window(flow: &Flowchart) -> u16 {
        flow.start(entry::DEFAULT_GET_MESSAGE).unwrap()
    }

    #[test]
    fn a_trap_window_shows_one_page_and_others_two() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        one_page(&mut rewrites, &fake_traps()).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(POUCH)])
            .unwrap()
            .unwrap();
        let start = default_window(&flow);
        for trap in fake_traps() {
            assert_eq!(shown(&flow, start, &trap), [GET_LINES[0].clone()]);
        }
        let both = GET_LINES.to_vec();
        assert_eq!(shown(&flow, start, "Item_FakeSword"), both);
    }

    #[test]
    fn a_junk_window_shows_nothing_and_a_trap_s_still_one_page() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        no_page(&mut rewrites, &fake_junk()).unwrap();
        one_page(&mut rewrites, &fake_traps()).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(POUCH)])
            .unwrap()
            .unwrap();
        let start = default_window(&flow);
        for junk in fake_junk() {
            assert!(shown(&flow, start, &junk).is_empty());
        }
        for window in OWN_WINDOWS {
            assert!(flows::calls(&flow, window).is_empty(), "{window}");
        }
        for trap in fake_traps() {
            assert_eq!(shown(&flow, start, &trap), [GET_LINES[0].clone()]);
        }
        assert_eq!(shown(&flow, start, "Item_FakeSword"), GET_LINES.to_vec());
    }

    #[test]
    fn what_a_get_is_silent_for() {
        let Some(romfs) = dev_dump() else { return };
        let silent = |item: &ItemName| is_silent(&items::get(&romfs, item).unwrap().unwrap());
        for junk in [
            item::T_BOX_RUPEE_GREEN,
            item::OBJ_HEART,
            item::T_BOX_DEKU_NUT_BUNDLE,
            item::BOMBCHU_BUNDLE_SMALL,
            item::OBJ_HEART_PIECE,
            item::OBJ_HEART_CONTAINER,
            item::TOKEN_GOLD,
        ]
        .into_iter()
        .chain(SINGLES)
        {
            assert!(silent(junk), "{junk}");
        }
        for kept in [item::HOOKSHOT, item::BOTTLE] {
            assert!(!silent(kept), "{kept}");
        }
    }

    #[test]
    fn an_inline_grant_shows_one_page_for_a_trap_and_none_for_junk() {
        let Some(romfs) = dev_dump() else { return };
        let charts = crate::grant::Models::load(&romfs).unwrap();
        let mut flow = Flowchart::parse(&charts[1].to_bytes()).unwrap().unwrap();
        let inline = crate::grant::Models::of(charts.each_ref()).unwrap();
        let trap = fake_traps()[0];
        let grant = inline.push(&mut flow, string(trap.get()), None).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        rewrites.insert("Fake.bfevfl".to_owned(), flow.to_bytes());
        no_page(&mut rewrites, &fake_junk()).unwrap();
        one_page(&mut rewrites, &fake_traps()).unwrap();
        let flow = Flowchart::parse(&rewrites["Fake.bfevfl"]).unwrap().unwrap();
        assert_eq!(shown(&flow, grant, &trap), [GET_LINES[0].clone()]);
        assert!(shown(&flow, grant, &fake_junk()[0]).is_empty());
        assert_eq!(shown(&flow, grant, "Item_FakeSword"), GET_LINES.to_vec());
    }

    /// With no default window found, a trap showed both pages and the
    /// seed still said it was done.
    #[test]
    fn a_get_flow_with_no_window_is_refused() {
        let Some(romfs) = dev_dump() else { return };
        let pouch = flows::rel(POUCH);
        let mut data = romfs.read(&pouch).unwrap();
        let caption = GET_LINES[1].as_bytes();
        let mut at = 0;
        while let Some(i) = data[at..].windows(caption.len()).position(|w| w == caption) {
            data[at + i + caption.len() - 1] ^= 1;
            at += i + caption.len();
        }
        let mut rewrites = Rewrites::new(&romfs);
        rewrites.insert(pouch, data);
        assert!(one_page(&mut rewrites, &fake_traps()).is_err());
    }

    #[test]
    fn no_traps_rewrites_nothing() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        one_page(&mut rewrites, &[]).unwrap();
        assert!(rewrites.is_empty());
    }
}
