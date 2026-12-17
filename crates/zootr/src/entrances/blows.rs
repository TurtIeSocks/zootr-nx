//! What keeps a shuffled boss door from taking a Link who didn't walk through
//! it (boss entrances spec). Walking at the way out takes him, mid-fight
//! too. A boss's blow isn't a walk: Gohma's entrance and the Iron Knuckle's
//! leave him by the door, where one hit threw him onto the way out and the
//! next past it, onto the way in. Along the wall he can reach the way in
//! from the room too.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};
use ounce_formats::{ModBuilder, Romfs};

use super::Role;
use crate::graphs::logic;
use crate::known::{field, map};

/// Each way's second area, as its group names it: for the way out, the
/// room's side of the doorway, for the way in, where Link lands in the room.
pub(super) const INSIDE: &str = "ZootrInside";

/// Link's state from a blow until he's on his feet again (live, reading
/// every state through Gohma's hit, 2026-12-17).
const REELING: i32 = 7;

/// `way`'s module, named as a module path names it.
pub(super) fn module(way: Role) -> &'static str {
    match way {
        Role::Into(_) => "ZootrBossWayIn",
        Role::OutOf(_) => "ZootrBossWayOut",
    }
}

/// Writes both ways' modules.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let set = logic(field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1);
    let (graph, parts) = (romfs.read(&set)?, romfs.read(&logic(map::BIG_POE_SET))?);
    for way in [Role::Into(0), Role::OutOf(0)] {
        let path = format!("Logic/{}.logic.module.ainb", module(way));
        builder.add(&path, &walked(way, &graph, &parts)?, &set)?;
    }
    Ok(())
}

/// The entrance set's graph with a latch that shuts it. The way out shuts as
/// a blow has Link [`INSIDE`], until he steps clear of the doorway. The way
/// in shuts as he lands in the room, until he leaves the map. `parts` holds
/// the nodes it asks with.
fn walked(way: Role, set: &[u8], parts: &[u8]) -> Result<Vec<u8>> {
    let (mut f, parts) = (File::parse(set)?, File::parse(parts)?);
    let find = |f: &File, name| f.find(name).with_context(|| format!("no {name}"));
    let observer = field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO;
    let hit = find(&f, observer)?;
    let request = find(&f, field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR)?;
    let latch = field::OPERATE_OR_FIX_INPUT_TRUE_WITH_RESET_MODULE;
    let add = |f: &mut File, name| f.copy_node(&parts, find(&parts, name)?);

    let area = add(&mut f, field::ACTOR_LOGIC_AREA_ACTOR)?;
    f.set_property(area, field::INSTANCE_NAME, &Value::String(INSIDE.into()))?;
    let inside = add(&mut f, observer)?;
    let info = field::SENSOR_HIT_INFO;
    f.link(inside, field::SENSOR_HIT_INFO_MULTI, area, info)?;
    let shut = add(&mut f, latch)?;
    f.add_module(&format!("{latch}.ainb"), "Logic")?;
    let walks = add(&mut f, field::OPERATE_AND)?;
    f.link(walks, field::BOOL_MULTI, hit, field::IS_HIT)?;
    f.add_source(walks, field::BOOL_MULTI, shut, "False")?;
    let trigger = field::EVENT_REQUEST_TRIGGER;
    f.swap_source(request, trigger, (hit, field::IS_HIT), (walks, "True"))?;

    match way {
        Role::Into(_) => f.link(shut, "Bool", inside, field::IS_HIT)?,
        Role::OutOf(_) => {
            let state = add(&mut f, field::HOLD_PLAYERR_CHECK_EVENT_QUERY_PLAYER_STATE)?;
            f.set_input(state, field::EVENT_QUERY_PLAYER_STATE, &Value::Int(REELING))?;
            let thrown = add(&mut f, field::OPERATE_AND)?;
            f.link(thrown, field::BOOL_MULTI, state, field::IS_STATE)?;
            f.add_source(thrown, field::BOOL_MULTI, inside, field::IS_HIT)?;
            f.link(shut, "Bool", thrown, "True")?;
            f.link(shut, "Reset", inside, field::IS_NOT_HIT)?;
        }
    }
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::Graph;

    use super::*;

    /// `way`'s graph, each linked input as `node.input <- source.output`
    /// beside the vanilla one's.
    fn links(way: Role) -> Option<Vec<String>> {
        let romfs = crate::game::dev_dump()?;
        let read = |name| romfs.read(&logic(name)).unwrap();
        let set = read(field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1);
        let made = walked(way, &set, &read(map::BIG_POE_SET)).unwrap();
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

    #[test]
    fn only_a_walk_takes_him_through() {
        let request = field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR.get();
        let trigger = field::EVENT_REQUEST_TRIGGER.get();
        let area = field::ACTOR_LOGIC_AREA_ACTOR.get();
        let hit = field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO.get();
        let state = field::HOLD_PLAYERR_CHECK_EVENT_QUERY_PLAYER_STATE.get();
        let shut = field::OPERATE_OR_FIX_INPUT_TRUE_WITH_RESET_MODULE.get();
        let (and, multi) = (field::OPERATE_AND.get(), field::BOOL_MULTI.get());
        let (info, infos) = (field::SENSOR_HIT_INFO, field::SENSOR_HIT_INFO_MULTI);
        let (is_hit, off) = (field::IS_HIT.get(), field::IS_NOT_HIT.get());
        let reeling = field::IS_STATE.get();

        let Some(into) = links(Role::Into(0)) else {
            return;
        };
        let both = [
            format!("{request}#2.{trigger} <- {and}#7.True"),
            format!("{hit}#5.{infos} <- {area}#4.{info}"),
            format!("{and}#7.{multi} <- {hit}#1.{is_hit}"),
            format!("{and}#7.{multi} <- {shut}#6.False"),
        ];
        let only = |links: Vec<String>| -> Vec<String> {
            assert!(both.iter().all(|l| links.contains(l)), "{links:#?}");
            links.into_iter().filter(|l| !both.contains(l)).collect()
        };
        assert_eq!(only(into), [format!("{shut}#6.Bool <- {hit}#5.{is_hit}")]);
        let wanted = [
            format!("{shut}#6.Bool <- {and}#9.True"),
            format!("{shut}#6.Reset <- {hit}#5.{off}"),
            format!("{and}#9.{multi} <- {state}#8.{reeling}"),
            format!("{and}#9.{multi} <- {hit}#5.{is_hit}"),
        ];
        assert_eq!(only(links(Role::OutOf(0)).unwrap()), wanted);
    }
}
