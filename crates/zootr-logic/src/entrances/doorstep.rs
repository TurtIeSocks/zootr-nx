//! What keeps a room's made ways to a Link who came through its door. The
//! door swings open and stays open, and he walks on by himself: the way in
//! lies past it in the room, the way out past it outside. He crosses both
//! spots without the door too, on his way up to it or past it, and some
//! rooms have a second way in. So each way takes only one who stood at the
//! door's other side and hasn't left the doorway since.

use anyhow::Result;
use ounce_formats::ainb::File;
use ounce_romfs::{ModBuilder, Romfs};

use super::blows::{latch, stands_in, takes_if};
use crate::graphs::logic;
use crate::known::{field, module};

/// The areas of a way, as its group names them: the door's other side,
/// where he opens it, and all from there to the way.
pub(super) const BEFORE: &str = "ZootrBefore";
pub(super) const ALONG: &str = "ZootrAlong";

/// Its module, named as a module path names it.
pub(super) const MODULE: &str = "ZootrRoomWay";

/// Writes the module.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let set = logic(module::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1);
    let (graph, parts) = (
        romfs.read(&set)?,
        romfs.read(&logic(module::ENEMY_POE_BIG_SET_15D3))?,
    );
    let path = format!("Logic/{MODULE}.logic.module.ainb");
    builder.add(&path, &through(&graph, &parts)?, &set)?;
    Ok(())
}

/// The entrance set's graph, taking Link only as he comes through the door.
/// `parts` holds the nodes it asks with.
fn through(set: &[u8], parts: &[u8]) -> Result<Vec<u8>> {
    let (mut f, parts) = (File::parse(set)?, File::parse(parts)?);
    let before = stands_in(&mut f, &parts, BEFORE)?;
    let along = stands_in(&mut f, &parts, ALONG)?;
    let came = latch(&mut f, &parts)?;
    f.link(came, "Bool", before, field::IS_HIT)?;
    f.link(came, "Reset", along, field::IS_NOT_HIT)?;
    takes_if(&mut f, &parts, (came, "True"))?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use super::super::blows::tests::made_links;
    use super::*;

    #[test]
    fn only_one_who_came_through_the_door_is_taken() {
        let Some(links) = made_links(|set, parts| through(set, parts).unwrap()) else {
            return;
        };
        let request = field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR.get();
        let trigger = field::EVENT_REQUEST_TRIGGER.get();
        let area = field::ACTOR_LOGIC_AREA_ACTOR.get();
        let hit = field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO.get();
        let latch = field::OPERATE_OR_FIX_INPUT_TRUE_WITH_RESET_MODULE.get();
        let (and, multi) = (field::OPERATE_AND.get(), field::BOOL_MULTI.get());
        let (info, infos) = (field::SENSOR_HIT_INFO, field::SENSOR_HIT_INFO_MULTI);
        let (is_hit, off) = (field::IS_HIT.get(), field::IS_NOT_HIT.get());
        let mut wanted = [
            // The door's other side, then the whole doorway.
            format!("{hit}#5.{infos} <- {area}#4.{info}"),
            format!("{hit}#7.{infos} <- {area}#6.{info}"),
            format!("{latch}#8.Bool <- {hit}#5.{is_hit}"),
            format!("{latch}#8.Reset <- {hit}#7.{off}"),
            format!("{and}#9.{multi} <- {hit}#1.{is_hit}"),
            format!("{and}#9.{multi} <- {latch}#8.True"),
            format!("{request}#2.{trigger} <- {and}#9.True"),
        ];
        let mut links = links;
        links.sort();
        wanted.sort();
        assert_eq!(links, wanted);
    }
}
