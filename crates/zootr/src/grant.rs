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

use crate::flows::{self, GRANT, Model, param};
use crate::known::{Name, actor, field, flow, scene};
use crate::starting;

/// The flow whose talks show the get window.
pub(crate) const POUCH: &Name = flow::GET_POUCH_CONTENT;
/// What the get window says, in order: `DefaultGetMessage`'s two talks.
/// Both name whatever the last grant did, so they fit any item.
pub(crate) static GET_LINES: LazyLock<[String; 2]> = LazyLock::new(|| {
    [
        format!(
            "{}/{}:{}",
            field::EVENT_FLOW_MSG,
            scene::SY_GET,
            field::GET_MESSAGE
        ),
        format!(
            "{}/{}:{}",
            field::EVENT_FLOW_MSG,
            scene::SY_GET,
            field::GET_CAPTION
        ),
    ]
});
const TALK: &Name = flow::EVENT_TALK;
const MESSAGE: &Name = field::MESSAGE_ID;
/// The wait [`POUCH`] runs, which [`frame`] copies.
pub(crate) const WAIT: (&Name, &Name) = (field::GAME_SYSTEM_ACTOR, flow::EVENT_WAIT);

/// `pouch`'s wait, cut to one frame.
pub(crate) fn frame(pouch: &Flowchart) -> Result<Model> {
    let at = *flows::running(pouch, WAIT)
        .first()
        .with_context(|| format!("{POUCH} never waits"))?;
    let mut wait = flows::model(pouch, WAIT, at)?;
    flows::set(&mut wait.params, "Frames", Value::Int(vec![1]))?;
    Ok(wait)
}

/// The two flows an inline grant copies its events from, as [`Models::load`]
/// reads them.
pub(crate) type ModelCharts = (Flowchart, Flowchart);

/// The grant's model flows: the starting items' grant and the get window.
pub(crate) struct Models<'a> {
    template: &'a Flowchart,
    pouch: &'a Flowchart,
}

impl<'a> Models<'a> {
    pub(crate) fn load(romfs: &Romfs) -> Result<ModelCharts> {
        Ok((
            flows::timeline(romfs, starting::TEMPLATE)?,
            flows::timeline(romfs, POUCH)?,
        ))
    }

    pub(crate) fn of(template: &'a Flowchart, pouch: &'a Flowchart) -> Self {
        Self { template, pouch }
    }

    /// Grant `item`, a name or an argument, then show the get window, then
    /// go on to `next`. Returns the grant.
    pub(crate) fn push(&self, flow: &mut Flowchart, item: Value, next: Option<u16>) -> Result<u16> {
        let (grant, params) = starting::grant_event(self.template)?;
        let params = starting::granting(params, item, Value::Bool(vec![false]))?;
        let mut first = next;
        for id in GET_LINES.iter().rev() {
            let (actor, params) = told(self.pouch, id)?;
            first = Some(action(flow, actor, TALK, params.clone(), first));
        }
        Ok(action(flow, grant, GRANT.1, params, first))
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

/// Push `actor.action(params)` onto `flow`, going on to `next`.
fn action(
    flow: &mut Flowchart,
    actor: &Actor,
    action: &str,
    params: Params,
    next: Option<u16>,
) -> u16 {
    let (actor, action) = flow.action(actor, action);
    flow.push(EventKind::Action {
        next,
        actor,
        action,
        params,
    })
}

/// The giverless get: Link holds the item up, as a gift with no giver does
/// (Skull Kid's heart piece). An event calling it binds [`held_binds`],
/// or it never starts. Without them an inline grant ([`Models`]) shows the
/// get text alone.
const GET: &Name = flow::GET_IN_EVENT_NOT_TURN_NOT_NPC;
/// The gift whose call to [`GET`] [`held`] copies.
const GIVER: &Name = actor::NPC_SKULL_KID_CHILD;
/// The flow [`GET`] lives in.
const GETS: &Name = scene::SY_GET_IN_EVENT;

/// [`GIVER`]'s call to [`GET`], going nowhere after.
pub(crate) fn held(romfs: &Romfs) -> Result<EventKind> {
    let giver = flows::load(romfs, GIVER)?.with_context(|| format!("no {GIVER} flow"))?;
    let mut call = (giver.events.iter().map(|e| &e.kind))
        .find(|k| matches!(k, EventKind::SubFlow { entry_point, .. } if entry_point == GET.get()))
        .with_context(|| format!("{GIVER} never calls {GET}"))?
        .clone();
    if let EventKind::SubFlow { next, .. } = &mut call {
        *next = None;
    }
    Ok(call)
}

/// `call`, a [`held`], naming `item`, then going on to `next`.
pub(crate) fn holding(call: &EventKind, item: &str, next: Option<u16>) -> Result<EventKind> {
    let mut call = call.clone();
    let EventKind::SubFlow {
        next: then, params, ..
    } = &mut call
    else {
        bail!("{GIVER}'s {GET} isn't a call");
    };
    *then = next;
    let name = params
        .iter_mut()
        .find(|(k, _)| k == field::ACTOR_NAME.get());
    name.with_context(|| format!("{GIVER}'s {GET} names no actor"))?
        .1 = flows::string(item);
    Ok(call)
}

/// Every flow a call to [`GET`] runs, its own included: an event binds
/// each flow it calls into, however deep.
pub(crate) fn held_binds(romfs: &Romfs) -> Result<Vec<String>> {
    let mut seen = BTreeSet::from([GETS.to_string()]);
    let mut todo = vec![(GETS.to_string(), GET.to_string())];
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
