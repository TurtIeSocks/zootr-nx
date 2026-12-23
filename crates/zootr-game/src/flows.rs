//! Event flows: loading them and printing them in a greppable form.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Actor, EntryPoint, EventKind, Flowchart, Link, Params, Value};
use ounce_romfs::{Romfs, files_with_suffix};

use crate::known::{Name, field, flow};

const DIR: &str = "Event/EventFlow";
const SUFFIX: &str = ".bfevfl.zs";

/// Every flowchart name, as the game spells it.
pub fn names(romfs: &Romfs) -> Result<Vec<String>> {
    files_with_suffix(&romfs.root().join(DIR), SUFFIX)?
        .iter()
        .map(|p| {
            Ok(romfs
                .rel(p)?
                .trim_start_matches(DIR)
                .trim_start_matches('/')
                .trim_end_matches(SUFFIX)
                .to_owned())
        })
        .collect()
}

/// Rewritten flowcharts by romfs path, so edits from different settings land
/// in one file.
pub type Rewrites = std::collections::BTreeMap<String, Vec<u8>>;

/// A flowchart's romfs path.
pub fn rel(name: &str) -> String {
    format!("{DIR}/{name}{SUFFIX}")
}

/// The flowchart a romfs path `rel` names, the inverse of [`rel`].
pub fn name_of(rel: &str) -> Option<&str> {
    rel.strip_prefix(DIR)?
        .strip_prefix('/')?
        .strip_suffix(SUFFIX)
}

/// Where a rewrite of `rel` goes: `rel` itself, plus the `.110` copy the
/// update ships beside 13 flows, like a cutscene's `NAME.110`. Which of
/// the two the game loads isn't known, so both get the rewrite.
pub fn copies(romfs: &Romfs, rel: &str) -> Vec<String> {
    let twin = rel
        .strip_suffix(SUFFIX)
        .map(|stem| format!("{stem}.110{SUFFIX}"))
        .filter(|twin| romfs.root().join(twin).is_file());
    std::iter::once(rel.to_owned()).chain(twin).collect()
}

/// `None` when the file only holds a cutscene timeline.
pub fn load(romfs: &Romfs, name: &str) -> Result<Option<Flowchart>> {
    let rel = rel(name);
    Flowchart::parse(&romfs.read(&rel)?).with_context(|| format!("parsing {rel}"))
}

/// `name`, which must be a flowchart rather than a cutscene timeline.
pub fn timeline(romfs: &Romfs, name: &str) -> Result<Flowchart> {
    load(romfs, name)?.with_context(|| timeline_error(name))
}

/// `data`, the bytes of flow `name`, parsed as [`timeline`] loads it.
pub fn parse(name: &str, data: &[u8]) -> Result<Flowchart> {
    Flowchart::parse(data)?.with_context(|| timeline_error(name))
}

fn timeline_error(name: &str) -> String {
    format!("{name} is a timeline")
}

/// `name` as `rewrites` has it, or the game's own when no other setting
/// rewrote it.
pub fn current(romfs: &Romfs, rewrites: &Rewrites, name: &str) -> Result<Flowchart> {
    let rel = rel(name);
    let data = match rewrites.get(&rel) {
        Some(data) => data.clone(),
        None => romfs.read(&rel)?,
    };
    parse(name, &data)
}

/// Load `name` as [`current`] does, run `f` on it and store the result.
pub fn edit(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    name: &str,
    f: impl FnOnce(&mut Flowchart) -> Result<()>,
) -> Result<()> {
    let mut flow = current(romfs, rewrites, name)?;
    let before = undeclared(&flow);
    f(&mut flow).with_context(|| format!("editing {name}"))?;
    let added: Vec<_> = undeclared(&flow).difference(&before).cloned().collect();
    if !added.is_empty() {
        bail!(
            "{name} names actors it doesn't declare: {}",
            added.join(", ")
        );
    }
    rewrites.insert(rel(name), flow.to_bytes());
    Ok(())
}

/// Actions a flow can end on without anything showing.
const QUIET_ENDS: [&Name; 2] = [flow::EVENT_WAIT, flow::EVENT_WAIT_CLOSE_LOADING_FADE];

/// A case can't end a flow, so one whose event is stepped over and ended
/// the flow goes here instead: an event that waits a moment and ends.
pub fn ending(flow: &Flowchart) -> Option<u16> {
    (0u16..).zip(&flow.events).find_map(|(i, e)| match &e.kind {
        EventKind::Action {
            next: None,
            actor,
            action,
            ..
        } if QUIET_ENDS
            .iter()
            .any(|n| **n == flow.actor_of(*actor).actions[*action as usize]) =>
        {
            Some(i)
        }
        _ => None,
    })
}

/// Step over event `e`, an action or a call: whatever led to it goes on to
/// what follows it. A case it ended goes to [`ending`].
pub fn step_over(flow: &mut Flowchart, e: u16) -> Result<()> {
    let next = match flow.events[e as usize].kind {
        EventKind::Action { next, .. } | EventKind::SubFlow { next, .. } => next,
        _ => bail!("event {e} of {} is neither an action nor a call", flow.name),
    };
    for link in flow.links_to(e) {
        let to = match (link, next) {
            (Link::Branch(..), None) => Some(ending(flow).with_context(|| {
                format!(
                    "a case of {} runs event {e} last, and nothing ends quietly",
                    flow.name
                )
            })?),
            _ => next,
        };
        flow.link(link, to)?;
    }
    Ok(())
}

/// Adds or removes a pouch item, e.g. Saria's ocarina.
pub const GRANT: (&Name, &Name) = (
    field::POUCH_SYSTEM_ACTOR,
    flow::EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT,
);
/// The item a `GRANT` adds.
pub const ACTOR: &Name = field::ACTOR;
/// How many a `GRANT` adds, or takes when negative.
pub const NUM: &str = "Num";
/// The param naming the GameData entry an event reads or sets.
pub const GAME_DATA: &Name = field::GAME_DATA_NAME;
/// The query whether a GameData Bool is set.
pub const IS_BOOL: (&Name, &Name) = (field::GAME_DATA_ACTOR, flow::EVENT_QUERY_IS_GAME_DATA_BOOL);
/// The query reading a GameData BoolExp.
pub const IS_EXP: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_QUERY_IS_GAME_DATA_BOOL_EXP,
);
/// The query whether a GameData String64 is its `Value`.
pub const IS_STRING: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_QUERY_IS_GAME_DATA_STRING64,
);
/// The query comparing a GameData Int with its `Value`: [`LESS`], [`EQUAL`]
/// or [`GREATER`].
pub const IS_INT: (&Name, &Name) = (field::GAME_DATA_ACTOR, flow::EVENT_QUERY_IS_GAME_DATA_INT);
/// [`IS_INT`]'s answer when the entry is under its `Value`.
pub const LESS: u32 = 0;
/// [`IS_INT`]'s answer when the two are the same.
pub const EQUAL: u32 = 1;
/// [`IS_INT`]'s answer when the entry is over its `Value`.
pub const GREATER: u32 = 2;
/// A change of map, as a talk or a warp ends on it.
pub const BANC_CHANGE: (&Name, &Name) = (field::GAME_SYSTEM_ACTOR, flow::EVENT_RESERVE_BANC_CHANGE);
pub const SET_BOOL: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_TRIGGER_SET_GAME_DATA_BOOL,
);
/// The query whether Link holds an `Actor`.
pub const IN_POUCH: (&Name, &Name) = (
    field::POUCH_SYSTEM_ACTOR,
    flow::EVENT_QUERY_IS_EXIST_IN_POUCH,
);
/// The query whether an `Actor` fits Link's pouch.
pub const FITS_POUCH: (&Name, &Name) = (
    field::POUCH_SYSTEM_ACTOR,
    flow::EVENT_QUERY_CAN_ADD_TO_PORCH,
);

/// Set `params`' existing `key`.
pub fn set(params: &mut Params, key: &str, value: Value) -> Result<()> {
    *held_mut(params, key).with_context(|| format!("no {key} param"))? = value;
    Ok(())
}

/// Run `setter`, a copy of a GameData setter, setting `name` to `value`
/// right after the call at `at`.
pub fn set_after(
    flow: &mut Flowchart,
    setter: &Model,
    at: u16,
    name: &str,
    value: Value,
) -> Result<()> {
    let EventKind::SubFlow { next, .. } = flow.events[at as usize].kind else {
        bail!("{} event {at} isn't a call", flow.name);
    };
    let after = setter.push(
        flow,
        [(GAME_DATA, string(name)), (field::VALUE, value)],
        next,
    )?;
    flow.link(Link::Next(at), Some(after))
}

/// Set Bool `name` to true right after the action or call at `at`,
/// modelled on the flow's first Bool set.
pub fn set_true_after(flow: &mut Flowchart, at: u16, name: &str) -> Result<()> {
    let (EventKind::Action { next, .. } | EventKind::SubFlow { next, .. }) =
        flow.events[at as usize].kind
    else {
        bail!("{} event {at} is neither an action nor a call", flow.name);
    };
    let mark = set_true(flow, name, next)?;
    flow.link(Link::Next(at), Some(mark))
}

/// Push a set of Bool `name` to true, then `next`, modelled on the flow's
/// first Bool set.
pub fn set_true(flow: &mut Flowchart, name: &str, next: Option<u16>) -> Result<u16> {
    Model::first(flow, SET_BOOL)?.mark(flow, string(name), next)
}

/// Push the question whether Bool `name` is set, modelled on the flow's
/// first Bool question: `yes` if it is, else `no`. Returns the question.
pub fn ask_bool(flow: &mut Flowchart, name: &str, yes: u16, no: u16) -> Result<u16> {
    Model::first(flow, IS_BOOL)?.ask(flow, [(GAME_DATA, string(name))], yes, no)
}

/// A one-string param value.
pub fn string(s: &str) -> Value {
    Value::String(vec![s.into()])
}

/// An action's, query's or call's params.
pub fn params_of(kind: &EventKind) -> Option<&Params> {
    match kind {
        EventKind::Action { params, .. }
        | EventKind::Switch { params, .. }
        | EventKind::SubFlow { params, .. }
        | EventKind::SubFlowSwitch { params, .. } => Some(params),
        _ => None,
    }
}

/// [`params_of`], to change.
pub fn params_mut(kind: &mut EventKind) -> &mut Params {
    match kind {
        EventKind::Action { params, .. }
        | EventKind::Switch { params, .. }
        | EventKind::SubFlow { params, .. }
        | EventKind::SubFlowSwitch { params, .. } => params,
        _ => unreachable!("only actions and calls are looked up"),
    }
}

/// Name `actor` in the actor param `key` of event `at`, declared like the
/// actor it replaces. The game finds a call's actor in the flow's table by
/// name: a name the table lacks indexes past it and crashes as the flow
/// loads.
pub fn rename_actor(
    flow: &mut Flowchart,
    at: u16,
    key: &str,
    actor: &str,
    instance: impl FnOnce(&str) -> String,
) -> Result<()> {
    let params = params_mut(&mut flow.events[at as usize].kind);
    let held = held_mut(params, key).with_context(|| format!("event {at} has no {key}"))?;
    let Value::ActorId { name, secondary } = held else {
        bail!("{key} isn't an actor");
    };
    let old = std::mem::replace(name, actor.to_owned());
    let renamed = instance(secondary);
    let old_secondary = std::mem::replace(secondary, renamed.clone());
    let declared = flow
        .actors
        .iter()
        .find(|a| a.name == old && a.secondary_name == old_secondary);
    let template = declared.with_context(|| format!("{} doesn't declare {old}", flow.name))?;
    let template = Actor {
        name: actor.to_owned(),
        secondary_name: renamed,
        ..template.clone()
    };
    flow.actor_like(&template);
    Ok(())
}

/// Each actor an event's params name that `flow` doesn't declare.
pub fn undeclared(flow: &Flowchart) -> BTreeSet<String> {
    let declared = |name: &str, secondary: &str| {
        flow.actors
            .iter()
            .any(|a| a.name == name && a.secondary_name == secondary)
    };
    let params = flow.events.iter().filter_map(|e| params_of(&e.kind));
    (params.flatten())
        .filter_map(|(_, v)| match v {
            Value::ActorId { name, secondary } if !declared(name, secondary) => {
                Some(format!("<{name} {secondary}>"))
            }
            _ => None,
        })
        .collect()
}

/// What `params` holds under `key`.
pub fn held<'a>(params: &'a Params, key: &str) -> Option<&'a Value> {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// [`held`], to change.
pub fn held_mut<'a>(params: &'a mut Params, key: &str) -> Option<&'a mut Value> {
    params.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// What event `at` of `flow` holds under `key`.
pub fn held_at<'a>(flow: &'a Flowchart, at: u16, key: &str) -> Option<&'a Value> {
    held(params_of(&flow.events[at as usize].kind)?, key)
}

/// The string `params` holds under `key`.
pub fn param<'a>(params: &'a Params, key: &str) -> Option<&'a str> {
    held(params, key)?.as_str()
}

/// `params`' `key` when it's a plain string, not an argument.
pub fn literal<'a>(params: &'a Params, key: &str) -> Option<&'a str> {
    match held(params, key)? {
        Value::String(s) => s.first().map(String::as_str),
        _ => None,
    }
}

/// The single int `params` holds under `key`.
pub fn int(params: &Params, key: &str) -> Option<i32> {
    match held(params, key)? {
        Value::Int(v) if v.len() == 1 => Some(v[0]),
        _ => None,
    }
}

/// A UI param's "none", as the game writes it.
const UNUSED: &str = "使用しない";

/// The UI actor every flow's fades go through.
const UI: &Name = field::UI_SYSTEM_ACTOR;
const FADE_IN: &Name = flow::EVENT_EVENT_FADE_IN;

/// Push a fade-in that runs `next` after it, a copy of the castle flow's own
/// (the one that goes to the castle): a second long, and the flow waits for it. Safe on
/// a clear screen: vanilla arrival flows fade in with no fade-out of their
/// own, as the Zora River arrival does with the same wait.
pub fn fade_in(flow: &mut Flowchart, next: Option<u16>) -> u16 {
    let ui = Actor {
        name: UI.to_string(),
        secondary_name: String::new(),
        argument: String::new(),
        argument_entry: None,
        actions: Vec::new(),
        queries: Vec::new(),
        params: vec![
            (
                flow::EVENT_MEMBER_CREATE_METHOD.to_string(),
                Value::Int(vec![0]),
            ),
            (
                field::IS_BIND_NEAREST_ACTOR.to_string(),
                Value::Bool(vec![false]),
            ),
            (flow::IS_GROUNDING.to_string(), Value::Bool(vec![false])),
            (field::IS_WORLD.to_string(), Value::Bool(vec![false])),
            (field::USE_EVENT_MODEL_ANIME.to_string(), string(UNUSED)),
            (field::USE_EVENT_AS.to_string(), string(UNUSED)),
        ],
    };
    flow.act(
        &ui,
        FADE_IN,
        vec![
            ("Length".into(), Value::Int(vec![1])),
            (field::IS_WAIT_END.to_string(), Value::Bool(vec![true])),
            (
                field::IS_NO_PLAY_ANIME.to_string(),
                Value::Bool(vec![false]),
            ),
            (field::COLOR.to_string(), Value::Int(vec![0])),
        ],
        next,
    )
}

/// The events in `flow` running `what`, an action or a query, with their
/// params.
pub fn events(flow: &Flowchart, what: (impl AsRef<str>, impl AsRef<str>)) -> Vec<(u16, &Params)> {
    let (actor_name, call) = (what.0.as_ref(), what.1.as_ref());
    (0u16..)
        .zip(&flow.events)
        .filter_map(|(i, e)| {
            let (actor, name, params) = match &e.kind {
                EventKind::Action {
                    actor,
                    action,
                    params,
                    ..
                } => (
                    *actor,
                    &flow.actor_of(*actor).actions[*action as usize],
                    params,
                ),
                EventKind::Switch {
                    actor,
                    query,
                    params,
                    ..
                } => (
                    *actor,
                    &flow.actor_of(*actor).queries[*query as usize],
                    params,
                ),
                _ => return None,
            };
            (flow.actor_of(actor).name == actor_name && name == call).then_some((i, params))
        })
        .collect()
}

/// The events in `flow` running `what`.
pub fn running(flow: &Flowchart, what: (impl AsRef<str>, impl AsRef<str>)) -> Vec<u16> {
    events(flow, what).into_iter().map(|(i, _)| i).collect()
}

/// Every question `flow` asks of the GameData `was`, asked of `now` instead.
pub fn read_instead(flow: &mut Flowchart, was: &str, now: &str) -> Result<()> {
    let mut read = 0;
    for event in &mut flow.events {
        let EventKind::Switch { params, .. } = &mut event.kind else {
            continue;
        };
        if param(params, field::GAME_DATA_NAME) == Some(was) {
            set(params, field::GAME_DATA_NAME, string(now))?;
            read += 1;
        }
    }
    ensure!(read > 0, "{} asks nothing of {was}", flow.name);
    Ok(())
}

/// The events in `flow` running `what` with the text `value` under `key`.
pub fn running_on(
    flow: &Flowchart,
    what: (impl AsRef<str>, impl AsRef<str>),
    key: impl AsRef<str>,
    value: &str,
) -> Vec<u16> {
    (events(flow, what).into_iter())
        .filter(|(_, p)| param(p, key.as_ref()) == Some(value))
        .map(|(i, _)| i)
        .collect()
}

/// The events in `flow` calling its own entry point `entry`.
pub fn calls(flow: &Flowchart, entry: &str) -> Vec<u16> {
    flow.matching(|e| match e {
        EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        } => entry_point == entry && is_local(flow, flowchart),
        _ => false,
    })
}

/// The talks in `flow` whose line `says` picks, by its id.
pub fn talking(flow: &Flowchart, says: impl Fn(&str) -> bool) -> Vec<u16> {
    flow.matching(|e| match e {
        EventKind::Action { params, .. } => param(params, field::MESSAGE_ID).is_some_and(&says),
        _ => false,
    })
}

/// The one event `found` in `flow`, `what` naming several of them.
pub fn one(flow: &Flowchart, found: Vec<u16>, what: impl std::fmt::Display) -> Result<u16> {
    match found[..] {
        [at] => Ok(at),
        _ => bail!("{} has {} {what}, not one", flow.name, found.len()),
    }
}

/// An event of a template flow, kept to build copies of.
#[derive(Clone, Debug)]
pub struct Model {
    pub actor: Actor,
    pub name: &'static str,
    pub params: Params,
}

impl Model {
    /// A copy of the first event of `flow` that runs `what`.
    pub fn first(flow: &Flowchart, what: (&Name, &Name)) -> Result<Self> {
        let at = running(flow, what).first().copied();
        let at = at.with_context(|| format!("{} never runs {}.{}", flow.name, what.0, what.1))?;
        model(flow, what, at)
    }

    /// Push a copy of it onto `flow`, with `sets` over its own params,
    /// going on to `next`. Returns the copy.
    pub fn push(
        &self,
        flow: &mut Flowchart,
        sets: impl IntoIterator<Item = (&'static Name, Value)>,
        next: Option<u16>,
    ) -> Result<u16> {
        let params = self.params_with(sets)?;
        Ok(flow.act(&self.actor, self.name, params, next))
    }

    /// Push a copy of this yes-or-no question onto `flow`, with `sets` over
    /// its own params. Returns the copy.
    pub fn ask(
        &self,
        flow: &mut Flowchart,
        sets: impl IntoIterator<Item = (&'static Name, Value)>,
        yes: u16,
        no: u16,
    ) -> Result<u16> {
        let params = self.params_with(sets)?;
        Ok(flow.ask(&self.actor, self.name, params, yes, no))
    }

    /// Put a copy of this question in the place of event `at` of `flow`,
    /// with `sets` over its own params, going on by `cases`. Whatever led to
    /// `at` asks it.
    pub fn replace(
        &self,
        flow: &mut Flowchart,
        at: u16,
        sets: impl IntoIterator<Item = (&'static Name, Value)>,
        cases: Vec<(u32, u16)>,
    ) -> Result<()> {
        let params = self.params_with(sets)?;
        let (actor, query) = flow.query(&self.actor, self.name);
        flow.events[at as usize].kind = EventKind::Switch {
            actor,
            query,
            params,
            cases,
        };
        Ok(())
    }

    /// Push copies of this [`IS_STRING`] onto `flow` that ask whether
    /// `entry` holds each name of `answers` in turn. The name it holds goes
    /// to its event, any other to `other`. Returns the first question.
    pub fn match_string<'a>(
        &self,
        flow: &mut Flowchart,
        entry: &str,
        answers: impl IntoIterator<Item = (&'a str, u16), IntoIter: DoubleEndedIterator>,
        other: u16,
    ) -> Result<u16> {
        (answers.into_iter().rev()).try_fold(other, |no, (name, yes)| {
            let sets = [(GAME_DATA, string(entry)), (field::VALUE, string(name))];
            self.ask(flow, sets, yes, no)
        })
    }

    /// Its params, with `sets` over them.
    fn params_with(
        &self,
        sets: impl IntoIterator<Item = (&'static Name, Value)>,
    ) -> Result<Params> {
        let mut params = self.params.clone();
        for (key, value) in sets {
            set(&mut params, key, value)?;
        }
        Ok(params)
    }

    /// The same actor's `query` instead, which takes the same params.
    pub fn asking(&self, (_, query): (&Name, &Name)) -> Self {
        Self {
            name: query.get(),
            ..self.clone()
        }
    }

    /// [`Self::push`] for a set of a Bool, which marks `name` true.
    pub fn mark(&self, flow: &mut Flowchart, name: Value, next: Option<u16>) -> Result<u16> {
        let yes = Value::Bool(vec![true]);
        self.push(flow, [(GAME_DATA, name), (field::VALUE, yes)], next)
    }
}

/// A call's actor and name as text, to compare with a flow's own.
#[cfg(any(test, feature = "fixture"))]
pub fn said((actor, name): (&Name, &Name)) -> (&'static str, &'static str) {
    (actor.get(), name.get())
}

/// A copy of the call at event `e` of `flow`, which runs `(actor, name)`.
pub fn model(flow: &Flowchart, (actor, name): (&Name, &Name), e: u16) -> Result<Model> {
    let (a, params) = match &flow.events[e as usize].kind {
        EventKind::Action { actor, params, .. } | EventKind::Switch { actor, params, .. } => {
            (flow.actor_of(*actor).clone(), params.clone())
        }
        _ => bail!("{} event {e} isn't a call", flow.name),
    };
    debug_assert_eq!(a.name, actor);
    Ok(Model {
        actor: a,
        name: name.get(),
        params,
    })
}

/// A flow's own GameData Bool question and setter, copied to ask and set
/// other Bools in it.
pub struct Bools {
    is_bool: Model,
    set_bool: Model,
}

impl Bools {
    pub fn load(flow: &Flowchart) -> Result<Self> {
        Ok(Self {
            is_bool: Model::first(flow, IS_BOOL)?,
            set_bool: Model::first(flow, SET_BOOL)?,
        })
    }

    /// Push the question whether Bool `name` is set: `yes` if it is, else
    /// `no`. Returns the question.
    pub fn ask(&self, flow: &mut Flowchart, name: Value, yes: u16, no: u16) -> Result<u16> {
        self.is_bool.ask(flow, [(GAME_DATA, name)], yes, no)
    }

    /// Push a run of `first` once: if Bool `name` is set, `done`. Else set
    /// it, then `first`. Returns the question.
    pub fn once(&self, flow: &mut Flowchart, name: Value, done: u16, first: u16) -> Result<u16> {
        let mark = self.set(flow, name.clone(), Some(first))?;
        self.ask(flow, name, done, mark)
    }

    /// Push a set of Bool `name` to true, then `next`. Returns the set.
    pub fn set(&self, flow: &mut Flowchart, name: Value, next: Option<u16>) -> Result<u16> {
        self.set_bool.mark(flow, name, next)
    }
}

/// `flow`'s one event running `what`.
pub fn only(flow: &Flowchart, what: (impl AsRef<str>, impl AsRef<str>)) -> Result<u16> {
    let (actor, call) = (what.0.as_ref(), what.1.as_ref());
    let found = running(flow, (actor, call));
    one(flow, found, format_args!("events running {actor}.{call}"))
}

/// Every event `flow`'s entry point runs, through calls into its own
/// entry points.
pub fn reachable(flow: &Flowchart, entry: &str) -> Result<BTreeSet<u16>> {
    let start = flow.entry(entry);
    let start = start.with_context(|| format!("no entry point {entry}"))?;
    Ok(reachable_from(flow, start.main))
}

/// Every event that any of `flow`'s entry points runs.
pub fn reached(flow: &Flowchart) -> BTreeSet<u16> {
    (flow.entry_points.iter())
        .flat_map(|e| reachable_from(flow, e.main))
        .collect()
}

/// Every event that running `start` reaches, through calls into the flow's
/// own entry points.
pub fn reachable_from(flow: &Flowchart, start: Option<u16>) -> BTreeSet<u16> {
    reachable_avoiding(flow, start, None)
}

/// [`reachable_from`], never running past event `avoid`: what the flow
/// reaches on paths that don't go through it.
pub fn reachable_avoiding(
    flow: &Flowchart,
    start: Option<u16>,
    avoid: Option<u16>,
) -> BTreeSet<u16> {
    let (mut seen, mut todo) = (BTreeSet::new(), Vec::from_iter(start));
    while let Some(e) = todo.pop() {
        if !seen.insert(e) || Some(e) == avoid {
            continue;
        }
        let kind = &flow.events[e as usize].kind;
        todo.extend(kind.after());
        if let EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        }
        | EventKind::SubFlowSwitch {
            flowchart,
            entry_point,
            ..
        } = kind
            && is_local(flow, flowchart)
        {
            todo.extend(flow.entry(entry_point).and_then(|e| e.main));
        }
    }
    seen
}

pub fn is_local(flow: &Flowchart, callee: &str) -> bool {
    callee.is_empty() || callee == flow.name
}

/// The events running `start` runs itself, not following calls into other
/// entry points.
pub fn runs_itself(flow: &Flowchart, start: Option<u16>) -> BTreeSet<u16> {
    let (mut seen, mut todo) = (BTreeSet::new(), Vec::from_iter(start));
    while let Some(e) = todo.pop() {
        if seen.insert(e) {
            todo.extend(flow.events[e as usize].kind.after());
        }
    }
    seen
}

/// `kind` with every event it runs next looked up in `to`, and its actor
/// swapped through `actors`.
fn moved(kind: &EventKind, to: &BTreeMap<u16, u16>, actors: &dyn Fn(u16) -> u16) -> EventKind {
    let go = |e: &u16| to[e];
    let mut kind = kind.clone();
    match &mut kind {
        EventKind::Action { next, actor, .. } => {
            *next = next.as_ref().map(go);
            *actor = actors(*actor);
        }
        EventKind::Join { next } | EventKind::SubFlow { next, .. } => *next = next.as_ref().map(go),
        EventKind::Switch { actor, cases, .. } => {
            cases.iter_mut().for_each(|c| c.1 = go(&c.1));
            *actor = actors(*actor);
        }
        EventKind::SubFlowSwitch { cases, .. } => cases.iter_mut().for_each(|c| c.1 = go(&c.1)),
        EventKind::Fork { join, branches } => {
            *join = go(join);
            branches.iter_mut().for_each(|b| *b = go(b));
        }
        EventKind::Return { .. } => {}
    }
    kind
}

/// Copy the events running `start` runs in this flow, calls into other
/// entry points left as calls, each one's actor swapped through `actors`.
/// Returns each event's copy.
pub fn copy_run(
    flow: &mut Flowchart,
    start: Option<u16>,
    actors: &dyn Fn(u16) -> u16,
) -> BTreeMap<u16, u16> {
    let seen = runs_itself(flow, start);
    let first = flow.events.len() as u16;
    let to: BTreeMap<u16, u16> = seen.iter().copied().zip(first..).collect();
    for (&e, &new) in &to {
        let pushed = flow.push(moved(&flow.events[e as usize].kind, &to, actors));
        debug_assert_eq!(pushed, new);
    }
    to
}

/// Add `name`, a copy of the entry point `entry` and the events it runs in
/// this flow, calls into other entry points left as calls. The entry
/// point's argument actor, if it has one, is copied for it. Returns each
/// event's copy.
pub fn copy_entry(flow: &mut Flowchart, entry: &str, name: &str) -> Result<BTreeMap<u16, u16>> {
    let at = flow.entry_points.iter().position(|e| e.name == entry);
    let at = at.with_context(|| format!("no entry point {entry}"))?;
    if flow.entry(name).is_some() {
        bail!("{} already has {name}", flow.name);
    }
    let old = flow.entry_points[at].clone();
    let argument = flow
        .actors
        .iter()
        .position(|a| a.argument_entry == Some(at as u16));
    let new_actor = flow.actors.len() as u16;
    let actors = |a: u16| match argument {
        Some(i) if i == a as usize => new_actor,
        _ => a,
    };
    let to = copy_run(flow, old.main, &actors);
    if let Some(i) = argument {
        let mut actor = flow.actors[i].clone();
        actor.secondary_name = format!("{name}({})", actor.argument);
        actor.argument_entry = Some(flow.entry_points.len() as u16);
        flow.actors.push(actor);
    }
    flow.entry_points.push(EntryPoint {
        name: name.into(),
        main: old.main.map(|m| to[&m]),
        vars: old.vars,
    });
    Ok(to)
}

pub fn value(v: &Value) -> String {
    let list = |items: Vec<String>| match items.len() {
        1 => items.into_iter().next().unwrap(),
        _ => format!("[{}]", items.join(", ")),
    };
    match v {
        Value::Argument(s) => format!("${s}"),
        Value::Container(p) => format!("{{{}}}", params(p)),
        Value::Int(v) => list(v.iter().map(i32::to_string).collect()),
        Value::Bool(v) => list(v.iter().map(bool::to_string).collect()),
        Value::Float(v) => list(v.iter().map(f32::to_string).collect()),
        Value::String(v) => list(v.iter().map(|s| format!("{s:?}")).collect()),
        Value::ActorId { name, secondary } => format!("<{name} {secondary}>"),
    }
}

pub fn params(p: &Params) -> String {
    p.iter()
        .map(|(k, v)| format!("{k}={}", value(v)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn next(n: &Option<u16>) -> String {
    n.map_or("end".into(), |n| format!("#{n}"))
}

/// One line per entry point and per event.
pub fn render(flow: &Flowchart) -> String {
    let mut out = String::new();
    for ep in &flow.entry_points {
        let calls: Vec<String> = flow
            .calls_from(ep.main)
            .iter()
            .map(|e| format!("#{e}"))
            .collect();
        let calls = match calls.is_empty() {
            true => String::new(),
            false => format!(" (calls {})", calls.join(" ")),
        };
        let vars: Vec<&str> = ep.vars.iter().map(|(n, _)| n.as_str()).collect();
        let vars = match vars.is_empty() {
            true => String::new(),
            false => format!("({})", vars.join(" ")),
        };
        let main = next(&ep.main);
        writeln!(out, "entry {}{vars} -> {main}{calls}", ep.name).unwrap();
    }
    for (i, e) in flow.events.iter().enumerate() {
        let line = match &e.kind {
            EventKind::Action {
                next: n,
                actor,
                action,
                params: p,
            } => {
                let a = flow.actor_of(*actor);
                format!(
                    "{}.{}({}) -> {}",
                    a.name,
                    a.actions[*action as usize],
                    params(p),
                    next(n)
                )
            }
            EventKind::Switch {
                actor,
                query,
                params: p,
                cases,
            } => {
                let a = flow.actor_of(*actor);
                let cases: Vec<_> = cases.iter().map(|(v, e)| format!("{v}:#{e}")).collect();
                format!(
                    "{}.{}({})? {}",
                    a.name,
                    a.queries[*query as usize],
                    params(p),
                    cases.join(" ")
                )
            }
            EventKind::Fork { join, branches } => {
                let b: Vec<_> = branches.iter().map(|b| format!("#{b}")).collect();
                format!("fork {} join #{join}", b.join(" "))
            }
            EventKind::Join { next: n } => format!("join -> {}", next(n)),
            EventKind::SubFlow {
                next: n,
                params: p,
                flowchart,
                entry_point,
            } => {
                format!(
                    "call {flowchart}::{entry_point}({}) -> {}",
                    params(p),
                    next(n)
                )
            }
            EventKind::SubFlowSwitch {
                params: p,
                flowchart,
                entry_point,
                cases,
            } => {
                let cases: Vec<_> = cases.iter().map(|(v, e)| format!("{v:#x}:#{e}")).collect();
                format!(
                    "call {flowchart}::{entry_point}({})? {}",
                    params(p),
                    cases.join(" ")
                )
            }
            EventKind::Return { code } => format!("return {code:#x}"),
        };
        writeln!(out, "#{i} {line}").unwrap();
    }
    out
}

/// Every string a flowchart holds: its name, entry points, sub-flow
/// targets and string params, nested containers included.
pub fn strings(flow: &Flowchart) -> Vec<&str> {
    fn collect<'a>(p: &'a Params, out: &mut Vec<&'a str>) {
        for (_, v) in p {
            match v {
                Value::String(s) => out.extend(s.iter().map(String::as_str)),
                Value::Container(c) => collect(c, out),
                _ => {}
            }
        }
    }
    let mut out = vec![flow.name.as_str()];
    out.extend(flow.entry_points.iter().map(|e| e.name.as_str()));
    for e in &flow.events {
        match &e.kind {
            EventKind::Action { params, .. } | EventKind::Switch { params, .. } => {
                collect(params, &mut out)
            }
            EventKind::SubFlow {
                params,
                flowchart,
                entry_point,
                ..
            }
            | EventKind::SubFlowSwitch {
                params,
                flowchart,
                entry_point,
                ..
            } => {
                collect(params, &mut out);
                out.extend([flowchart.as_str(), entry_point.as_str()]);
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// Every vanilla flow writes back byte for byte, so the calls each entry
    /// point lists, which `to_bytes` works out from the events, are the
    /// game's own.
    #[test]
    fn every_flow_writes_back_as_it_was() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut differ = Vec::new();
        for name in super::names(&romfs).unwrap() {
            let data = romfs.read(&super::rel(&name)).unwrap();
            let Some(flow) = ounce_formats::Flowchart::parse(&data).unwrap() else {
                continue;
            };
            if flow.to_bytes() != data {
                differ.push(name);
            }
        }
        assert!(
            differ.is_empty(),
            "{} differ: {:?}",
            differ.len(),
            &differ[..differ.len().min(10)]
        );
    }

    use ounce_formats::{Link, relink};

    use super::*;
    use crate::known::{actor, flow, scene};

    #[test]
    fn a_param_is_read_by_its_key_and_kind() {
        let params: Params = vec![
            ("One".into(), Value::Int(vec![7])),
            ("Two".into(), Value::Int(vec![7, 8])),
            ("Said".into(), string("FakeEntry")),
            ("Asked".into(), Value::Argument("FakeArgument".into())),
        ];
        assert_eq!(held(&params, "Two"), Some(&Value::Int(vec![7, 8])));
        assert_eq!(held(&params, "Three"), None);
        assert_eq!((int(&params, "One"), int(&params, "Two")), (Some(7), None));
        assert_eq!(literal(&params, "Said"), Some("FakeEntry"));
        assert_eq!(literal(&params, "Asked"), None);
    }

    #[test]
    fn a_call_is_found_by_its_entry_and_a_talk_by_its_line() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = timeline(&romfs, flow::DISPLAY_SHOP).unwrap();
        let call = |flowchart: String| EventKind::SubFlow {
            next: None,
            params: vec![],
            flowchart,
            entry_point: "FakeEntry".into(),
        };
        let own = flow.push(call(String::new()));
        let named = flow.push(call(flow.name.clone()));
        flow.push(call("FakeFlow".into()));
        assert_eq!(calls(&flow, "FakeEntry"), [own, named]);
        assert!(calls(&flow, "FakeOther").is_empty());

        let mut talk = Model::first(&flow, SET_BOOL).unwrap();
        talk.params = vec![(field::MESSAGE_ID.to_string(), string("FakeText:Line"))];
        let said = talk.push(&mut flow, [], None).unwrap();
        assert_eq!(talking(&flow, |id| id == "FakeText:Line"), [said]);
    }

    #[test]
    fn the_one_event_running_a_call_on_a_name_is_found() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = timeline(&romfs, flow::DISPLAY_SHOP).unwrap();
        let asks = |flow: &Flowchart| running_on(flow, IS_BOOL, GAME_DATA, "FakeBool");
        let asked = |flow: &Flowchart| one(flow, asks(flow), "questions on it");
        let none = asked(&flow).unwrap_err().to_string();
        assert_eq!(
            none,
            format!("{} has 0 questions on it, not one", flow.name)
        );
        let first = ask_bool(&mut flow, "FakeBool", 2, 3).unwrap();
        ask_bool(&mut flow, "FakeOther", 2, 3).unwrap();
        assert_eq!(asked(&flow).unwrap(), first);
        let second = ask_bool(&mut flow, "FakeBool", 2, 3).unwrap();
        assert_eq!(asks(&flow), [first, second]);
        assert!(asked(&flow).is_err());
    }

    #[test]
    fn a_rewrite_reaches_the_110_twin_too() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twinned = rel(scene::AWAKE_FIRE_GET);
        assert_eq!(
            copies(&romfs, &twinned),
            [twinned, rel(&format!("{}.110", scene::AWAKE_FIRE_GET))]
        );
        let single = rel(actor::NPC_KAEPORA_LAKE_HYLIA);
        assert_eq!(copies(&romfs, &single), [single]);
    }

    /// The shop's flow compares a String64 with a name, to copy.
    #[test]
    fn a_copied_question_goes_by_the_name_an_entry_holds() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = timeline(&romfs, flow::DISPLAY_SHOP).unwrap();
        let first = running(&flow, IS_STRING)[0];
        let is_string = Model::first(&flow, IS_STRING).unwrap();
        assert_eq!(
            Some(&is_string.params),
            params_of(&flow.events[first as usize].kind)
        );
        let names = [("FakeStick", 2), ("FakeNut", 3)];
        let mut at = is_string
            .match_string(&mut flow, "FakeEntry", names, 4)
            .unwrap();
        for (name, to) in names {
            let params = params_of(&flow.events[at as usize].kind).unwrap();
            assert_eq!(param(params, GAME_DATA), Some("FakeEntry"));
            assert_eq!(param(params, field::VALUE), Some(name));
            assert_eq!(flow.case(at, EventKind::YES).unwrap(), to);
            at = flow.case(at, EventKind::NO).unwrap();
        }
        assert_eq!(at, 4, "no name matched");

        // A question put in another's place, going where that one went.
        let asked = ask_bool(&mut flow, "FakeBool", 2, 3).unwrap();
        let name = |flow: &Flowchart| {
            let (_, params) = *events(flow, IS_BOOL).last().unwrap();
            param(params, GAME_DATA).map(str::to_owned)
        };
        assert_eq!(name(&flow).as_deref(), Some("FakeBool"));
        let sets = [(GAME_DATA, string("FakeEntry"))];
        let cases = flow.events[asked as usize].kind.cases().to_vec();
        is_string.replace(&mut flow, asked, sets, cases).unwrap();
        assert_ne!(name(&flow).as_deref(), Some("FakeBool"));
        assert_eq!(events(&flow, IS_STRING).last().unwrap().0, asked);
        assert_eq!(flow.events[asked as usize].kind.cases(), [(0, 2), (1, 3)]);
        let never = Model::first(&flow, (field::GAME_DATA_ACTOR, FADE_IN)).unwrap_err();
        assert!(never.to_string().contains("never runs"), "{never}");
    }

    #[test]
    fn a_copied_entry_runs_its_own_events() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = load(&romfs, flow::ENEMY_SCRUB_BUSINESS_COMMON)
            .unwrap()
            .unwrap();
        let one_time = flow::SIMPLE_SHOP_SUB_SCRUB_BUSINESS_ONE_TIME;
        let before = reachable(&flow, one_time).unwrap();
        let events = flow.events.len();
        let map = copy_entry(&mut flow, one_time, "Copy").unwrap();
        assert_eq!(map.keys().copied().collect::<BTreeSet<_>>(), before);
        assert_eq!(flow.events.len(), events + before.len());
        let copy = reachable(&flow, "Copy").unwrap();
        assert_eq!(copy, map.values().copied().collect::<BTreeSet<_>>());
        assert!(copy.is_disjoint(&before));
        assert_eq!(reachable(&flow, one_time).unwrap(), before);
        // The copy takes the same calls, and reads back from the file.
        let calls = |flow: &Flowchart, set: &BTreeSet<u16>| {
            set.iter()
                .filter(|&&e| matches!(flow.events[e as usize].kind, EventKind::SubFlow { .. }))
                .count()
        };
        assert_eq!(calls(&flow, &copy), calls(&flow, &before));
        let back = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        assert_eq!(reachable(&back, "Copy").unwrap(), copy);
        assert!(copy_entry(&mut flow, one_time, "Copy").is_err());
        assert!(copy_entry(&mut flow, "Nope", "Other").is_err());
    }

    /// Moves one link of each kind somewhere else, then reads the file back.
    /// Needs the dev dump, so it passes vacuously without one.
    #[test]
    fn relink_moves_entries_nexts_and_branches() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = rel(actor::NPC_KAEPORA_LAKE_HYLIA);
        let data = romfs.read(&rel).unwrap();
        let flow = Flowchart::parse(&data).unwrap().unwrap();
        let mut seen = [false; 3];
        for (i, e) in (0u16..).zip(&flow.events) {
            for link in flow.links_to(i) {
                let kind = match link {
                    Link::Entry(_) => 0,
                    Link::Next(_) => 1,
                    Link::Branch(..) => 2,
                    Link::Join(_) => continue,
                };
                let to = (i + 1) % flow.events.len() as u16;
                let mut moved = data.clone();
                relink(&mut moved, link, Some(to)).unwrap();
                let after = Flowchart::parse(&moved).unwrap().unwrap();
                assert!(after.links_to(to).contains(&link), "{link:?} of {}", e.name);
                assert!(!after.links_to(i).contains(&link));
                if kind < 2 {
                    relink(&mut moved, link, None).unwrap();
                    let after = Flowchart::parse(&moved).unwrap().unwrap();
                    assert!(!after.links_to(to).contains(&link));
                } else {
                    assert!(relink(&mut moved, link, None).is_err());
                }
                seen[kind] = true;
            }
        }
        assert_eq!(seen, [true; 3]);
    }
}
