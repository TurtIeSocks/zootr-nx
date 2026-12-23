//! The rooms a dungeon's data heats: its `DungeonParam` gives each room an
//! environment file, and one marked scorching drains Link without the
//! tunic for it.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ActorPack, Romfs};

use crate::key::{Field, Key};

/// The pack holding the rooms' environment files.
pub const ENV_PACK: &str = "Pack/DungeonRoomEnvParam.pack.zs";

/// A dungeon's rooms in order, each with the environment file it names.
const ROOMS: Key = Key(0x283b_254b_58d7_a6eb);
const ENV: Key = Key(0x83ca_6fa3_e851_5753);
/// Whether an environment file is scorching.
const SCORCHING: Key = Key(0x250c_b6e5_1421_d5a4);

/// Whether the environment file `path` (as a `DungeonParam` names it) is
/// scorching.
fn scorching(pack: &ActorPack, path: &str) -> Result<bool> {
    let (_, data) = (pack.find(path)).with_context(|| format!("{ENV_PACK} has no {path}"))?;
    let doc = BymlDoc::parse(data)?;
    Ok(SCORCHING.flag(doc.root.as_map()?) == Some(true))
}

/// The rooms of the dungeon at `node` its data heats.
pub fn hot_rooms(romfs: &Romfs, node: &str) -> Result<BTreeSet<u32>> {
    let rel = format!("Scene/Component/DungeonParam/{node}.game__scene__DungeonParam.bgyml");
    let doc = BymlDoc::parse(&romfs.read(&rel)?)?;
    let pack = ActorPack::from_bytes(ENV_PACK, romfs.read(ENV_PACK)?)?;
    let rooms = ROOMS.find(doc.root.as_map()?).map(Byml::as_array);
    let rooms = rooms.transpose()?.unwrap_or_default();
    let mut out = BTreeSet::new();
    for (room, param) in (0..).zip(rooms) {
        let env = ENV.of(param).and_then(|e| e.as_string().ok());
        let Some(env) = env.filter(|e| !e.is_empty()) else {
            continue;
        };
        if scorching(&pack, env).with_context(|| format!("{rel} room {room}"))? {
            out.insert(room);
        }
    }
    Ok(out)
}
