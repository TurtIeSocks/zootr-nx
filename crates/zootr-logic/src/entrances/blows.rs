//! What keeps a shuffled boss door from taking a Link who didn't walk through
//! it (boss entrances spec). Walking at the way out takes him, mid-fight
//! too. Behind a door it stands in the hallway, which a Link coming up to the
//! door crosses as well, so it takes only one who has been in the room.
//!
//! Gohma's has no door, and her blow isn't a walk: one hit threw him onto the
//! way out and the next past it, onto the way in. Along the wall he can reach
//! the way in from the room too.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};
use ounce_romfs::{ModBuilder, Romfs};

use crate::graphs::logic;
use crate::known::{field, module};

/// Each way's second area, as its group names it, in the room
/// ([`super::made::Doorway`] says where).
pub(super) const INSIDE: &str = "ZootrInside";

/// Link's state from a blow until he's on his feet again (live, reading
/// every state through Gohma's hit, 2026-12-17).
const REELING: i32 = 7;

/// The ways a boss doorway has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    /// In, shut from the moment Link lands in the room until he leaves the
    /// map.
    In,
    /// Out through a door, open once he has been in the room.
    Door,
    /// Out where no door stands, shut as a blow has him [`INSIDE`], until he
    /// steps clear of the doorway.
    Open,
}

impl Kind {
    /// Its module, named as a module path names it.
    pub fn module(self) -> &'static str {
        match self {
            Kind::In => "ZootrBossWayIn",
            Kind::Door => "ZootrBossDoorOut",
            Kind::Open => "ZootrBossWayOut",
        }
    }
}

/// Writes each kind of way's module.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let set = logic(module::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1);
    let (graph, parts) = (
        romfs.read(&set)?,
        romfs.read(&logic(module::ENEMY_POE_BIG_SET_15D3))?,
    );
    for kind in [Kind::In, Kind::Door, Kind::Open] {
        let path = format!("Logic/{}.logic.module.ainb", kind.module());
        builder.add(&path, &walked(kind, &graph, &parts)?, &set)?;
    }
    Ok(())
}

/// `f`'s first node of class `name`.
pub(super) fn find(f: &File, name: &str) -> Result<usize> {
    f.find(name).with_context(|| format!("no {name}"))
}

/// Adds to `f` whether Link stands [`INSIDE`], then a latch nothing sets
/// yet, and gives both. `parts` holds the nodes.
pub(super) fn latched(f: &mut File, parts: &File) -> Result<(usize, usize)> {
    Ok((stands_in(f, parts, INSIDE)?, latch(f, parts)?))
}

/// Adds to `f` a latch nothing sets yet. `parts` holds the node.
pub(super) fn latch(f: &mut File, parts: &File) -> Result<usize> {
    let latch = field::OPERATE_OR_FIX_INPUT_TRUE_WITH_RESET_MODULE;
    let held = f.copy_node(parts, find(parts, latch)?)?;
    f.add_module(&format!("{latch}.ainb"), "Logic")?;
    Ok(held)
}

/// Adds to `f` whether Link stands in the area its group names `slot`.
/// `parts` holds the nodes.
pub(super) fn stands_in(f: &mut File, parts: &File, slot: &str) -> Result<usize> {
    let area = f.copy_node(parts, find(parts, field::ACTOR_LOGIC_AREA_ACTOR)?)?;
    f.set_property(area, field::INSTANCE_NAME, &Value::String(slot.into()))?;
    let observer = find(parts, field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO)?;
    let stands = f.copy_node(parts, observer)?;
    let info = field::SENSOR_HIT_INFO;
    f.link(stands, field::SENSOR_HIT_INFO_MULTI, area, info)?;
    Ok(stands)
}

/// Has `f`, the entrance set's graph, take Link only while `open` (a node
/// and its output) says so too. `parts` holds the node it asks with.
pub(super) fn takes_if(f: &mut File, parts: &File, open: (usize, &str)) -> Result<()> {
    let hit = find(f, field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO)?;
    let request = find(f, field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR)?;
    let walks = f.copy_node(parts, find(parts, field::OPERATE_AND)?)?;
    f.link(walks, field::BOOL_MULTI, hit, field::IS_HIT)?;
    f.add_source(walks, field::BOOL_MULTI, open.0, open.1)?;
    let trigger = field::EVENT_REQUEST_TRIGGER;
    f.swap_source(request, trigger, (hit, field::IS_HIT), (walks, "True"))
}

/// The entrance set's graph, taking Link only as `kind` says. `parts` holds
/// the nodes it asks with.
fn walked(kind: Kind, set: &[u8], parts: &[u8]) -> Result<Vec<u8>> {
    let (mut f, parts) = (File::parse(set)?, File::parse(parts)?);
    let add = |f: &mut File, name| f.copy_node(&parts, find(&parts, name)?);

    let (inside, latch) = latched(&mut f, &parts)?;
    let takes = if kind == Kind::Door { "True" } else { "False" };
    takes_if(&mut f, &parts, (latch, takes))?;

    match kind {
        Kind::In | Kind::Door => f.link(latch, "Bool", inside, field::IS_HIT)?,
        Kind::Open => {
            let state = add(&mut f, field::HOLD_PLAYERR_CHECK_EVENT_QUERY_PLAYER_STATE)?;
            f.set_input(state, field::EVENT_QUERY_PLAYER_STATE, &Value::Int(REELING))?;
            let thrown = add(&mut f, field::OPERATE_AND)?;
            f.link(thrown, field::BOOL_MULTI, state, field::IS_STATE)?;
            f.add_source(thrown, field::BOOL_MULTI, inside, field::IS_HIT)?;
            f.link(latch, "Bool", thrown, "True")?;
            f.link(latch, "Reset", inside, field::IS_NOT_HIT)?;
        }
    }
    f.to_bytes()
}

#[cfg(test)]
pub(super) mod tests {
    use ounce_formats::ainb::Graph;

    use super::*;

    /// The graph `make` makes of the entrance set's and the nodes' graphs,
    /// each linked input as `node.input <- source.output` beside the
    /// vanilla one's.
    pub fn made_links(make: impl Fn(&[u8], &[u8]) -> Vec<u8>) -> Option<Vec<String>> {
        let romfs = crate::game::dev_dump()?;
        let read = |name| romfs.read(&logic(name)).unwrap();
        let set = read(module::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1);
        let made = make(&set, &read(module::ENEMY_POE_BIG_SET_15D3));
        let of = |bytes: &[u8]| -> Vec<String> {
            let g = Graph::parse(bytes).unwrap();
            let name = |n: usize| format!("{}#{n}", g.nodes[n].name);
            (g.nodes.iter().enumerate())
                .flat_map(|(n, node)| node.inputs.iter().map(move |i| (n, i)))
                .flat_map(|(n, i)| i.sources.iter().map(move |s| (n, i, s)))
                .map(|(n, i, s)| format!("{}.{} <- {}.{}", name(n), i.name, name(s.node), s.output))
                .collect()
        };
        let vanilla = of(&set);
        Some(
            of(&made)
                .into_iter()
                .filter(|l| !vanilla.contains(l))
                .collect(),
        )
    }

    fn links(kind: Kind) -> Option<Vec<String>> {
        made_links(|set, parts| walked(kind, set, parts).unwrap())
    }

    #[test]
    fn only_a_walk_takes_him_through() {
        let request = field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR.get();
        let trigger = field::EVENT_REQUEST_TRIGGER.get();
        let area = field::ACTOR_LOGIC_AREA_ACTOR.get();
        let hit = field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO.get();
        let state = field::HOLD_PLAYERR_CHECK_EVENT_QUERY_PLAYER_STATE.get();
        let latch = field::OPERATE_OR_FIX_INPUT_TRUE_WITH_RESET_MODULE.get();
        let (and, multi) = (field::OPERATE_AND.get(), field::BOOL_MULTI.get());
        let (info, infos) = (field::SENSOR_HIT_INFO, field::SENSOR_HIT_INFO_MULTI);
        let (is_hit, off) = (field::IS_HIT.get(), field::IS_NOT_HIT.get());
        let reeling = field::IS_STATE.get();

        let Some(into) = links(Kind::In) else {
            return;
        };
        let both = |takes: &str| {
            [
                format!("{request}#2.{trigger} <- {and}#7.True"),
                format!("{hit}#5.{infos} <- {area}#4.{info}"),
                format!("{and}#7.{multi} <- {hit}#1.{is_hit}"),
                format!("{and}#7.{multi} <- {latch}#6.{takes}"),
            ]
        };
        let only = |links: Vec<String>, takes: &str| -> Vec<String> {
            let both = both(takes);
            assert!(both.iter().all(|l| links.contains(l)), "{links:#?}");
            links.into_iter().filter(|l| !both.contains(l)).collect()
        };
        // Both by where he has stood since the map loaded: the way in opens
        // to one who hasn't been in the room, the door out to one who has.
        let been = [format!("{latch}#6.Bool <- {hit}#5.{is_hit}")];
        assert_eq!(only(into, "False"), been);
        assert_eq!(only(links(Kind::Door).unwrap(), "True"), been);
        let wanted = [
            format!("{latch}#6.Bool <- {and}#9.True"),
            format!("{latch}#6.Reset <- {hit}#5.{off}"),
            format!("{and}#9.{multi} <- {state}#8.{reeling}"),
            format!("{and}#9.{multi} <- {hit}#5.{is_hit}"),
        ];
        assert_eq!(only(links(Kind::Open).unwrap(), "False"), wanted);
    }
}
