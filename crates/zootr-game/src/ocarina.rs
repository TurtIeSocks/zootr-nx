//! The warp songs' flow: its prompt and its warp, which events of ours copy.

use std::sync::LazyLock;

use anyhow::{Context, Result};
use ounce_formats::{Flowchart, Params, Value};

use crate::flows::{self, BANC_CHANGE, Model, events};
use crate::known::{ActorName, EntryName, FlowName, Name, actor, entry, field, scene};

const OCARINA: &FlowName = scene::SY_OCARINA;
const TALK: (&ActorName, &EntryName) = (actor::SYSTEM_TEXT_NPC, entry::EVENT_TALK);
const CHOICE: (&ActorName, &EntryName) =
    (actor::GAME_SYSTEM_ACTOR, entry::EVENT_QUERY_TALK_CHOICE2);

/// The flow's message file.
pub static TEXT: LazyLock<String> = LazyLock::new(|| format!("EventFlowMsg/{}", OCARINA.get()));

/// The flow's events, each to push into a flow of ours.
pub struct Models {
    /// A talk that goes on to a two-way choice.
    pub talk: Model,
    /// A talk with no choice, waiting for A.
    pub plain: Model,
    pub choice: Model,
    /// The map change a warp song ends in.
    pub warp: Model,
}

impl Models {
    /// Those of `ocarina`, the flow.
    pub fn of(ocarina: &Flowchart) -> Result<Self> {
        let asks = |(_, p): &(u16, &Params)| holds(p, field::CHOICE_NUMBER, Value::Int(vec![2]));
        let found = events(ocarina, TALK).into_iter().find(asks);
        let talk = found
            .with_context(|| format!("{OCARINA} asks no two-way choice"))?
            .0;
        let items =
            |(_, p): &(u16, &Params)| holds(p, field::IS_ITEM_WARP, Value::Bool(vec![true]));
        let warp = events(ocarina, BANC_CHANGE).into_iter().find(items);
        let warp = warp.with_context(|| format!("{OCARINA} has no warp"))?.0;
        let plain = |(_, p): &(u16, &Params)| {
            holds(p, field::CHOICE_NUMBER, Value::Int(vec![0]))
                && holds(p, field::IS_WAIT_END, Value::Bool(vec![true]))
                && holds(p, field::IS_OVERRIDE_STYLE, Value::Bool(vec![false]))
        };
        let plain = events(ocarina, TALK).into_iter().find(plain);
        let plain = plain
            .with_context(|| format!("{OCARINA} has no plain talk"))?
            .0;
        Ok(Self {
            talk: flows::model(ocarina, TALK, talk)?,
            plain: flows::model(ocarina, TALK, plain)?,
            choice: Model::first(ocarina, CHOICE)?,
            warp: flows::model(ocarina, BANC_CHANGE, warp)?,
        })
    }
}

/// Whether `params` sets `key` to `value`.
fn holds(params: &Params, key: &Name, value: Value) -> bool {
    params.iter().any(|(k, v)| k == key.get() && *v == value)
}
