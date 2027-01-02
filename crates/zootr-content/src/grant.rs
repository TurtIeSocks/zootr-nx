//! A grant made inline, for an event that never binds `GetPouchContent`:
//! calling it there hangs, and listing it in the event's `SubFlowList`
//! crashes the game. The grant is the starting items' own, then the get
//! window's two lines as plain talk. The window is text only, with no get
//! animation or jingle.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use anyhow::{Context, Result, bail};
use ounce_formats::{Actor, EventKind, Flowchart, Params, Value};
use ounce_romfs::Romfs;

use crate::counter::{self, Counter};
use crate::flows::{self, ACTOR, GRANT, Model, only, param};
use crate::known::{
    ActorName, EntryName, FlowName, ItemName, Name, actor, entry, field, flow, scene,
};

/// Saria's ocarina, a grant without a "You got" window.
pub const TEMPLATE: &FlowName = scene::KOKIRI_0155;

/// Saria's ocarina flow, which holds the grant event every grant copies.
pub(crate) fn template(romfs: &Romfs) -> Result<Flowchart> {
    flows::timeline(romfs, TEMPLATE)
}

/// The template's grant: the actor it runs on and its params.
pub(crate) fn grant_event(template: &Flowchart) -> Result<(&Actor, &Params)> {
    let EventKind::Action { actor, params, .. } =
        &template.events[only(template, GRANT)? as usize].kind
    else {
        unreachable!("only finds actions");
    };
    Ok((template.actor_of(*actor), params))
}

/// `params` granting `actor`, equipped or not. Both are values, so a flow can
/// pass them as arguments.
pub(crate) fn granting(params: &Params, actor: Value, equip: Value) -> Result<Params> {
    let mut params = params.clone();
    flows::set(&mut params, ACTOR, actor)?;
    flows::set(&mut params, field::IS_EQUIP_D_IRECT, equip)?;
    Ok(params)
}

/// The flow whose talks show the get window.
pub const POUCH: &FlowName = flow::GET_POUCH_CONTENT;
/// What the get window says, in order: `DefaultGetMessage`'s two talks.
/// Both name whatever the last grant did, so they fit any item.
pub static GET_LINES: LazyLock<[String; 2]> = LazyLock::new(|| {
    [field::GET_MESSAGE, field::GET_CAPTION]
        .map(|line| format!("{}/{}:{line}", field::EVENT_FLOW_MSG, scene::SY_GET))
});
const TALK: &EntryName = entry::EVENT_TALK;
const MESSAGE: &Name = field::MESSAGE_ID;
/// Names what the get window's lines speak of, with no grant.
const NAMED: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_SET_FOR_GET_WINDOW,
);
/// The wait [`POUCH`] runs, which [`frame`] copies.
pub(crate) const WAIT: (&ActorName, &EntryName) = (actor::GAME_SYSTEM_ACTOR, entry::EVENT_WAIT);

/// `pouch`'s wait, cut to one frame.
pub fn frame(pouch: &Flowchart) -> Result<Model> {
    let mut wait = Model::first(pouch, WAIT)?;
    flows::set(&mut wait.params, field::FRAMES, Value::Int(vec![1]))?;
    Ok(wait)
}

/// The flows an inline grant copies its events from, as [`Models::load`]
/// reads them.
pub(crate) type ModelCharts = [Flowchart; 3];

/// The grant's model flows: the starting items' grant, the get window and
/// the counter's window call.
pub struct Models<'a> {
    template: &'a Flowchart,
    pouch: &'a Flowchart,
    counter: Counter,
}

impl<'a> Models<'a> {
    /// The flows it copies from, in [`Self::of`]'s order.
    pub const FROM: [&'static FlowName; 3] = [TEMPLATE, POUCH, counter::TEMPLATE];

    /// Read [`Self::FROM`], for [`Self::of`] to borrow.
    pub fn load(romfs: &Romfs) -> Result<ModelCharts> {
        let [template, pouch, get] = Self::FROM.map(|name| flows::timeline(romfs, name));
        Ok([template?, pouch?, get?])
    }

    /// The flows [`Self::load`] read, to copy from.
    pub fn of([template, pouch, get]: [&'a Flowchart; 3]) -> Result<Self> {
        Ok(Self {
            template,
            pouch,
            counter: Counter::of(get)?,
        })
    }

    /// Grant `item`, a name or an argument, then show the get window and
    /// the counter, then go on to `next`. Returns the grant.
    pub fn push(&self, flow: &mut Flowchart, item: Value, next: Option<u16>) -> Result<u16> {
        let counter = self.counter.push(flow, item.clone(), next)?;
        let lines = self.lines(flow, Some(counter))?;
        self.grant(flow, item, lines)
    }

    /// Show `item`'s get window alone, for one already granted, then go on to
    /// `next`. Returns its first event.
    pub fn show(&self, flow: &mut Flowchart, item: Value, next: Option<u16>) -> Result<u16> {
        let lines = self.lines(flow, next)?;
        Model::first(self.pouch, NAMED)?.push(flow, [(ACTOR, item)], lines)
    }

    /// The get window's [`GET_LINES`], then `next`. Returns the first.
    fn lines(&self, flow: &mut Flowchart, next: Option<u16>) -> Result<Option<u16>> {
        let mut first = next;
        for id in GET_LINES.iter().rev() {
            let (actor, params) = told(self.pouch, id)?;
            first = Some(flow.act(actor, TALK, params.clone(), first));
        }
        Ok(first)
    }

    /// [`Self::push`] with no words: the counter alone says what it adds to.
    pub fn count(&self, flow: &mut Flowchart, item: Value, next: Option<u16>) -> Result<u16> {
        let counter = self.counter.push(flow, item.clone(), next)?;
        self.grant(flow, item, Some(counter))
    }

    fn grant(&self, flow: &mut Flowchart, item: Value, next: Option<u16>) -> Result<u16> {
        let (grant, params) = grant_event(self.template)?;
        let params = granting(params, item, Value::Bool(vec![false]))?;
        Ok(flow.act(grant, GRANT.1, params, next))
    }
}

/// `pouch`'s talk showing `id`: the actor it runs on and its params.
fn told<'a>(pouch: &'a Flowchart, id: &str) -> Result<(&'a Actor, &'a Params)> {
    pouch
        .events
        .iter()
        .find_map(|e| match &e.kind {
            EventKind::Action { actor, params, .. } if param(params, MESSAGE) == Some(id) => {
                Some((pouch.actor_of(*actor), params))
            }
            _ => None,
        })
        .with_context(|| format!("{POUCH} never shows {id}"))
}

/// The giverless get: Link holds the item up, as a gift with no giver does
/// (Skull Kid's heart piece). An event calling it binds [`held_binds`],
/// or it never starts. Without them an inline grant ([`Models`]) shows the
/// get text alone.
const GET: &EntryName = entry::GET_IN_EVENT_NOT_TURN_NOT_NPC;
/// The gift whose call to [`GET`] [`held`] copies.
const GIVER: &ActorName = actor::NPC_SKULL_KID_CHILD;
/// The flow [`GET`] lives in.
const GETS: &FlowName = scene::SY_GET_IN_EVENT;

/// [`GIVER`]'s call to [`GET`], going nowhere after.
pub fn held(romfs: &Romfs) -> Result<EventKind> {
    let giver = flows::load(romfs, GIVER)?.with_context(|| format!("no {GIVER} flow"))?;
    let mut call = (giver.events.iter().map(|e| &e.kind))
        .find(|k| matches!(k, EventKind::SubFlow { entry_point, .. } if entry_point == GET.get()))
        .with_context(|| format!("{GIVER} never calls {GET}"))?
        .clone();
    call.set_next(None);
    Ok(call)
}

/// `call`, a [`held`], naming `item`, then going on to `next`.
pub fn holding(call: &EventKind, item: &ItemName, next: Option<u16>) -> Result<EventKind> {
    let mut call = call.clone();
    let EventKind::SubFlow {
        next: then, params, ..
    } = &mut call
    else {
        bail!("{GIVER}'s {GET} isn't a call");
    };
    *then = next;
    flows::set(params, field::ACTOR_NAME, flows::string(item))?;
    Ok(call)
}

/// [`GET`] with Link turned, where something stands before him, to the side
/// the camera has room on: a person's gift. Bound by [`turned_binds`].
const TURNED: &EntryName = entry::GET_IN_EVENT;

/// [`held`], [`TURNED`].
pub fn turned(romfs: &Romfs) -> Result<EventKind> {
    let mut call = held(romfs)?;
    if let EventKind::SubFlow { entry_point, .. } = &mut call {
        *entry_point = TURNED.to_string();
    }
    Ok(call)
}

/// Every flow a call to [`GET`] runs ([`binds`]).
pub fn held_binds(romfs: &Romfs) -> Result<Vec<String>> {
    binds(romfs, GET)
}

/// Every flow a call to [`TURNED`] runs ([`binds`]).
pub fn turned_binds(romfs: &Romfs) -> Result<Vec<String>> {
    binds(romfs, TURNED)
}

/// Every flow a call to `get`, one of [`GETS`]' entries, runs, its own
/// included: an event binds each flow it calls into, however deep.
fn binds(romfs: &Romfs, get: &EntryName) -> Result<Vec<String>> {
    let mut seen = BTreeSet::from([GETS.to_string()]);
    let mut todo = vec![(GETS.to_string(), get.to_string())];
    let mut done = BTreeSet::new();
    while let Some((name, entry)) = todo.pop() {
        if !done.insert((name.clone(), entry.clone())) {
            continue;
        }
        let chart = flows::load(romfs, &name)?.with_context(|| format!("no {name} flow"))?;
        for e in flows::reachable(&chart, &entry)? {
            if let EventKind::SubFlow {
                flowchart,
                entry_point,
                ..
            }
            | EventKind::SubFlowSwitch {
                flowchart,
                entry_point,
                ..
            } = &chart.events[e as usize].kind
                && !flows::is_local(&chart, flowchart)
            {
                seen.insert(flowchart.clone());
                todo.push((flowchart.clone(), entry_point.clone()));
            }
        }
    }
    Ok(seen.into_iter().collect())
}
