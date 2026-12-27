//! A point at a locked door that answers A with what opens it: the game's
//! own invisible check point, as at the Water Temple's crest, and an event
//! that says a line. It goes once Link holds what the door asks for, so A
//! opens the door again. The line names the item alone, and a dedicated
//! hint takes it over to say where the item waits.

use std::f32::consts::PI;

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};
use ounce_formats::{Byml, Flowchart};
use ounce_romfs::{ModBuilder, Romfs};

use crate::asks::{Asks, BOOL};
use crate::checks::{
    self, DYNAMIC, ROTATE, TRANSLATE, actor_list, copy_hash, hash_of, placement, referring, triple,
};
use crate::dungeon::Dungeon;
use crate::flows::{Model, string};
use crate::gamedata::got_flag;
use crate::graphs::logic;
use crate::keys;
use crate::known::{ActorName, FlagName, FlowName, ItemName, Name, actor, field, flow, module};
use crate::own_graph;
use crate::placed::Pose;
use crate::rsdb;
use crate::shape;
use crate::text::{Copies, CopyLine, Says};

/// The message file the lines are in, the locked doors' own.
pub const FILE: &FlowName = flow::RESTRICTED_DOOR;
/// The line of it each is made from.
pub(crate) const SOURCE: &Name = field::RESTRICTED_DOOR_COMMON_76;

/// The flow the points' events are in, one any map may run, and the event
/// of it theirs are like.
pub const FLOW: &FlowName = flow::GIMMICK_FLOW_COMMON;
const LIKE: &FlowName = flow::HIDING_HOLE_ENTRY_01;

/// How far from its door a point is, along the door's Z.
const OUT: f32 = 0.6;

/// What opens a door.
#[derive(Debug, Clone, Copy)]
pub enum Opener {
    Item(&'static ItemName),
    BossKey(Dungeon),
}

impl Opener {
    /// The Bool that says Link holds it.
    pub(crate) fn flag(self) -> String {
        match self {
            Self::Item(item) => got_flag(item),
            Self::BossKey(dungeon) => keys::boss_flag(dungeon),
        }
    }
}

/// One point: what it calls itself, and what its door asks for.
#[derive(Debug)]
pub struct CheckPoint {
    /// Its event's name, its line's label and its graph's name.
    pub name: &'static str,
    pub opener: Opener,
    /// The Bool that shuts the door, where it isn't shut from the start.
    pub shut: Option<&'static FlagName>,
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
    /// Adds the point's graph: the point comes once the door is shut, and
    /// goes once Link holds what opens it.
    pub(crate) fn write(&self, builder: &mut ModBuilder, parts: &Parts) -> Result<()> {
        let mut f = File::parse(&parts.tunnel)?;
        f.rename(self.name);
        let class = field::ACTOR_LOGIC_ATTENTION_ACTOR;
        let point = f.find(class).context("no point in the tunnel")?;
        let held = parts.asks.on(&mut f, &self.opener.flag())?;
        f.unlink(point, field::LOGIC_CREATE, &Value::Bool(true))?;
        if let Some(shut) = self.shut {
            let shut = parts.asks.on(&mut f, shut)?;
            f.link(point, field::LOGIC_CREATE, shut, BOOL)?;
        }
        f.unlink(point, field::LOGIC_DELETE, &Value::Bool(false))?;
        f.link(point, field::LOGIC_DELETE, held, BOOL)?;
        builder.add(&own_graph::file(self.name), &f.to_bytes()?, &parts.like)
    }

    /// Stands the point in the map `root` before the placement `door`, on
    /// the side `side` of its Z. Its placements' hashes are the copies `run`
    /// and on of `door`'s.
    pub(crate) fn stand(&self, root: &mut Byml, door: u64, run: usize, side: f32) -> Result<()> {
        let actors = actor_list(root)?.context("no actors")?;
        let shut = (actors.iter().find(|a| hash_of(a) == Some(door))).context("no door")?;
        let pose = pose_of(shut)?;
        let at = shape::place([0.0, 0.0, side * OUT], &pose);
        let (stands, runs) = self.placed(door, run, at, facing(&pose, side));
        let hashes: Vec<_> = stands.iter().filter_map(hash_of).collect();
        actors.extend(stands);
        for own in hashes {
            checks::stand_together(root, door, own)?;
        }
        checks::list_mut(root, field::AI_GROUPS.get())?.push(runs);
        Ok(())
    }

    /// The point's two placements at `at`, looking along `yaw`, and the
    /// group that runs them. Their hashes are the copies `run` and on of
    /// `door`'s.
    fn placed(&self, door: u64, run: usize, at: [f32; 3], yaw: f32) -> ([Byml; 2], Byml) {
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

/// Where the placement `door` stands and how it's turned.
pub(crate) fn pose_of(door: &Byml) -> Result<Pose> {
    Ok(Pose {
        at: checks::vec3(door, TRANSLATE).context("a door that stands nowhere")?,
        rotate: checks::vec3(door, ROTATE).unwrap_or_default(),
        scale: [1.0; 3],
    })
}

/// The turn of one who stands on `side` of the door at `pose` with his back
/// to it.
pub(crate) fn facing(pose: &Pose, side: f32) -> f32 {
    let yaw = shape::rotation(pose.rotate).map(|row| row[2] * side);
    let turned = yaw[0].atan2(yaw[2]);
    debug_assert!(turned.abs() <= PI);
    turned
}

/// Each point's line, with no hint.
pub fn captions<'a>(points: impl Iterator<Item = (&'a CheckPoint, String)>) -> Copies<'static> {
    let line = |(point, says): (&CheckPoint, String)| CopyLine {
        label: point.name.into(),
        sources: vec![SOURCE.to_string()],
        says: Says::Text(says),
    };
    Copies {
        file: "EventFlowMsg/RestrictedDoor",
        new: points.map(line).collect(),
    }
}
