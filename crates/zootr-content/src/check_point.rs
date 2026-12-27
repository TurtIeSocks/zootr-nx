//! A point at a locked door that answers A with what opens it: the game's
//! own invisible check point, as at the Water Temple's crest, and an event
//! that says a line. It goes once Link holds what the door asks for, so A
//! opens the door again. The line names the item alone, and a dedicated
//! hint takes it over to say where the item waits.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};
use ounce_formats::{Byml, Flowchart};
use ounce_romfs::{ModBuilder, Romfs};

use crate::asks::{Asks, BOOL};
use crate::checks::{DYNAMIC, copy_hash, placement, referring, triple};
use crate::flows::{Model, string};
use crate::graphs::logic;
use crate::known::{ActorName, FlowName, ItemName, Name, actor, field, flow, module};
use crate::own_graph;
use crate::rsdb;
use crate::text::{Copies, CopyLine, Says};

/// The message file the lines are in, the locked doors' own.
pub const FILE: &FlowName = flow::RESTRICTED_DOOR;
/// The line of it each is made from.
pub(crate) const SOURCE: &Name = field::RESTRICTED_DOOR_COMMON_76;

/// The flow the points' events are in, one any map may run, and the event
/// of it theirs are like.
pub const FLOW: &FlowName = flow::GIMMICK_FLOW_COMMON;
const LIKE: &FlowName = flow::HIDING_HOLE_ENTRY_01;

/// One point: what it calls itself, and what its door asks for.
#[derive(Debug)]
pub struct CheckPoint {
    /// Its event's name, its line's label and its graph's name.
    pub name: &'static str,
    pub item: &'static ItemName,
}

/// What the game's graph calls its point, and the event that starts.
const POINT: &Name = field::CHECK_ATTENTION_ACTOR_FC75;
const EVENT: &Name = field::EVENT_REQUEST_ACTOR_73FA;

/// The game's own graph of a point and the event it starts, as adult Link
/// has them in a tunnel of the Spirit Temple's.
pub(crate) struct Parts {
    like: String,
    tunnel: Vec<u8>,
    asks: Asks,
}

impl Parts {
    pub fn load(romfs: &Romfs) -> Result<Self> {
        let like = logic(module::TUNNEL_ADULT_ATTENTION_PREFAB_152F);
        Ok(Self {
            tunnel: romfs.read(&like)?,
            like,
            asks: Asks::load(romfs)?,
        })
    }
}

impl CheckPoint {
    /// Adds the point's graph: the point goes once Link holds the item.
    pub(crate) fn write(&self, builder: &mut ModBuilder, parts: &Parts) -> Result<()> {
        let mut f = File::parse(&parts.tunnel)?;
        f.rename(self.name);
        let class = field::ACTOR_LOGIC_ATTENTION_ACTOR;
        let point = f.find(class).context("no point in the tunnel")?;
        let held = parts.asks.held(&mut f, self.item)?;
        f.unlink(point, field::LOGIC_CREATE, &Value::Bool(true))?;
        f.unlink(point, field::LOGIC_DELETE, &Value::Bool(false))?;
        f.link(point, field::LOGIC_DELETE, held, BOOL)?;
        builder.add(&own_graph::file(self.name), &f.to_bytes()?, &parts.like)
    }

    /// The point's two placements at `at`, looking along `yaw`, and the
    /// group that runs them. Their hashes are the copies `run` and on of
    /// `door`'s.
    pub(crate) fn placed(
        &self,
        door: u64,
        run: usize,
        at: [f32; 3],
        yaw: f32,
    ) -> ([Byml; 2], Byml) {
        let [point, event, group] = [0, 1, 2].map(|k| copy_hash(door, run + k));
        let stands = |kind: &ActorName, hash, more| {
            placement(kind.get(), hash, triple(at), triple([0.0, yaw, 0.0]), more)
        };
        let starts = Byml::from_iter([(field::REQUEST_EVENT_NAME.get(), Byml::from(self.name))]);
        let over = [(POINT, point), (EVENT, event)]
            .map(|(called, hash)| referring(called.get(), called.get(), hash));
        (
            [
                stands(actor::CHECK_ATTENTION_ACTOR, point, vec![]),
                stands(actor::EVENT_REQUEST_ACTOR, event, vec![(DYNAMIC, starts)]),
            ],
            own_graph::group(self.name, group, over.into()),
        )
    }

    /// Adds the event to [`FLOW`], saying the line by `talk`.
    pub fn entry(&self, flow: &mut Flowchart, talk: &Model) -> Result<()> {
        let id = format!("EventFlowMsg/{FILE}:{}", self.name);
        let says = talk.push(
            flow,
            [
                (field::MESSAGE_ID, string(&id)),
                (
                    field::IS_CLOSE_DIALOG,
                    ounce_formats::Value::Bool(vec![true]),
                ),
            ],
            None,
        )?;
        flow.add_entry(self.name, says)
    }

    /// The event's row.
    pub fn event(&self, events: &mut rsdb::Events) -> Result<()> {
        events.copy(self.name, LIKE.get())
    }
}

/// Each of `points`' lines, with no hint: `says` makes it.
pub fn captions<'a>(
    points: impl Iterator<Item = &'a CheckPoint>,
    says: impl Fn(&CheckPoint) -> String,
) -> Copies<'static> {
    let line = |p: &CheckPoint| CopyLine {
        label: p.name.into(),
        sources: vec![SOURCE.to_string()],
        says: Says::Text(says(p)),
    };
    Copies {
        file: "EventFlowMsg/RestrictedDoor",
        new: points.map(line).collect(),
    }
}
