//! The calls flows are asked and told things by, copied from a flow's own
//! events to make new ones.

use anyhow::{Context, Result, bail};
use ounce_formats::{Actor, EventKind, Flowchart, Link, Params, Value};

use super::{next_of, running, set, string};
use crate::known::{ActorName, EntryName, Name, actor, entry, field};

/// Adds or removes a pouch item, e.g. Saria's ocarina.
pub const GRANT: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT,
);

/// The item a `GRANT` adds.
pub const ACTOR: &Name = field::ACTOR;

/// How many a `GRANT` adds, or takes when negative.
pub const NUM: &Name = field::NUM;

/// The param naming the GameData entry an event reads or sets.
pub const GAME_DATA: &Name = field::GAME_DATA_NAME;

/// The setter of a GameData Int.
pub const SET_INT: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_TRIGGER_SET_GAME_DATA_INT,
);

/// The action adding its `Value` to a GameData Int.
pub const ADD_INT: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_TRIGGER_ADD_OR_SUB_GAME_DATA_INT,
);

/// The setter of a GameData String64.
pub const SET_STRING: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_TRIGGER_SET_GAME_DATA_STRING64,
);

/// Taking a GameData Int's rupees.
pub const PAY: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_ADD_GAME_DATA_INT_TO_RUPEE,
);

/// The rupee count settling after a sum is taken.
pub const WAIT_PAID: (&ActorName, &EntryName) =
    (actor::UI_SYSTEM_ACTOR, entry::EVENT_WAIT_STABLE_NUM_DISPLAY);

/// The query whether a GameData Bool is set.
pub const IS_BOOL: (&ActorName, &EntryName) =
    (actor::GAME_DATA_ACTOR, entry::EVENT_QUERY_IS_GAME_DATA_BOOL);

/// The query reading a GameData BoolExp.
pub const IS_EXP: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_QUERY_IS_GAME_DATA_BOOL_EXP,
);

/// The query whether a GameData String64 is its `Value`.
pub const IS_STRING: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_QUERY_IS_GAME_DATA_STRING64,
);

/// The query comparing a GameData Int with its `Value`: [`LESS`], [`EQUAL`]
/// or [`GREATER`].
pub const IS_INT: (&ActorName, &EntryName) =
    (actor::GAME_DATA_ACTOR, entry::EVENT_QUERY_IS_GAME_DATA_INT);

/// [`IS_INT`]'s answer when the entry is under its `Value`.
pub const LESS: u32 = 0;

/// [`IS_INT`]'s answer when the two are the same.
pub const EQUAL: u32 = 1;

/// [`IS_INT`]'s answer when the entry is over its `Value`.
pub const GREATER: u32 = 2;

/// A change of map, as a talk or a warp ends on it.
pub const BANC_CHANGE: (&ActorName, &EntryName) =
    (actor::GAME_SYSTEM_ACTOR, entry::EVENT_RESERVE_BANC_CHANGE);

/// The setter of a GameData Bool.
pub const SET_BOOL: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_TRIGGER_SET_GAME_DATA_BOOL,
);

/// The query whether Link holds an `Actor`.
pub const IN_POUCH: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_QUERY_IS_EXIST_IN_POUCH,
);

/// The query whether an `Actor` fits Link's pouch.
pub const FITS_POUCH: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_QUERY_CAN_ADD_TO_PORCH,
);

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
    let next = next_of(&flow.events[at as usize].kind)
        .with_context(|| format!("{} event {at} is neither an action nor a call", flow.name))?;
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

/// An event of a template flow, kept to build copies of.
#[derive(Clone, Debug)]
pub struct Model {
    pub actor: Actor,
    pub name: &'static str,
    pub params: Params,
}

impl Model {
    /// A copy of the first event of `flow` that runs `what`.
    pub fn first(flow: &Flowchart, what: (&ActorName, &EntryName)) -> Result<Self> {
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
    pub fn asking(&self, (_, query): (&ActorName, &EntryName)) -> Self {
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
pub fn said((actor, name): (&ActorName, &EntryName)) -> (&'static str, &'static str) {
    (actor.get(), name.get())
}

/// A copy of the call at event `e` of `flow`, which runs `(actor, name)`.
pub fn model(flow: &Flowchart, (actor, name): (&ActorName, &EntryName), e: u16) -> Result<Model> {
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
    /// Models `flow`'s first Bool question and first Bool set.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::*;
    use crate::known::flow;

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
        let never =
            Model::first(&flow, (actor::GAME_DATA_ACTOR, entry::EVENT_EVENT_FADE_IN)).unwrap_err();
        assert!(never.to_string().contains("never runs"), "{never}");
    }
}
