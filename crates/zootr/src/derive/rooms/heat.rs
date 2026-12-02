//! The rooms a dungeon's data heats (GTG heat spec): its `DungeonParam`
//! gives each room an environment file, and one that sets
//! `IsEnvScorching` drains Link without the Goron Tunic. Logic asks the
//! tunic on the way in (`rules::rooms::heat`).

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, Romfs};
use roead::sarc::Sarc;

use crate::checks::str_field;
use crate::known::field;

/// The pack holding the rooms' environment files.
pub(crate) const ENV_PACK: &str = "Pack/DungeonRoomEnvParam.pack.zs";

/// Scorching rooms a play found cool, by dungeon folder and room, with the
/// play as evidence: derive leaves them unmarked. None yet. Play, a slot,
/// 2026-12-02: no Goron Tunic, Kokiri Tunic worn, health switch off;
/// standing 60 s, the Training Ground's room 6 at 44.5,96.0,-27.5 and room
/// 4 at -11.0,98.2,-70.0 each lost about 12 hearts (1 heart per 4.9 s)
/// from the first frame; room 7 at 44.4,98.0,-8.0 lost none.
const COOL: &[(&str, u32, &str)] = &[];

/// Whether the environment file `path` (as a `DungeonParam` names it) is
/// scorching.
fn scorching(pack: &Sarc, path: &str) -> Result<bool> {
    let member = (path.strip_prefix("Work/").unwrap_or(path)).replace(".gyml", ".bgyml");
    let data = (pack.get_data(&member)).with_context(|| format!("{ENV_PACK} has no {member}"))?;
    let doc = BymlDoc::parse(data)?;
    let flag = doc.root.as_map()?.get(field::IS_ENV_SCORCHING.get());
    Ok(flag.and_then(|b| b.as_bool().ok()) == Some(true))
}

/// The rooms of the dungeon at `node` its data heats, less [`COOL`]'s.
pub(super) fn hot_rooms(romfs: &Romfs, node: &str) -> Result<BTreeSet<u32>> {
    let param = field::DUNGEON_PARAM.get();
    let rel = format!("Scene/Component/{param}/{node}.game__scene__{param}.bgyml");
    let doc = BymlDoc::parse(&crate::game::read_any(romfs, &rel)?)?;
    let pack = romfs.read(ENV_PACK)?;
    let pack = Sarc::new(&pack)?;
    let rooms = doc.root.as_map()?.get(field::ROOM_PARAM.get());
    let rooms = rooms.map(Byml::as_array).transpose()?.unwrap_or_default();
    let folder = crate::rules::rooms::folder(node);
    let mut out = BTreeSet::new();
    for (room, param) in (0..).zip(rooms) {
        let Some(env) = str_field(param, field::ENV_PARAM_FILE).filter(|e| !e.is_empty()) else {
            continue;
        };
        let cool = COOL.iter().any(|&(f, r, _)| f == folder && r == room);
        if !cool && scorching(&pack, env).with_context(|| format!("{rel} room {room}"))? {
            out.insert(room);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::map;

    /// The research note's table, read back from the data.
    #[test]
    fn the_fire_temple_and_the_training_ground_have_their_hot_rooms() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let hot = |m: &crate::known::Name| hot_rooms(&romfs, m.get()).unwrap();
        let fire = [1, 2, 6, 8, 13, 16, 22, 33];
        assert_eq!(hot(map::FIRE_TEMPLE), BTreeSet::from(fire));
        assert_eq!(hot(map::GERUDO_TRAINING_GROUND), BTreeSet::from([4, 6]));
        assert_eq!(hot(map::INSIDE_THE_DEKU_TREE), BTreeSet::new());
    }
}
