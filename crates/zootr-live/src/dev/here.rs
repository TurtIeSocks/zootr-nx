//! `zootr dev here`: where Link stands, as a room file names a spot.

use std::fmt;

use anyhow::{Result, ensure};
use serde::Serialize;

use super::Dev;
use crate::live::Memory;

/// `DungeonRoom`: the dungeon room Link stands in.
const DUNGEON_ROOM: u32 = 0x9b529f63;

/// Link's spot, map and, in a dungeon, its id and his room.
#[derive(Serialize)]
pub struct Here {
    /// `x,y,z`, to 0.1 m.
    pub at: String,
    pub map: String,
    pub dungeon: Option<&'static str>,
    pub room: Option<i32>,
}

impl fmt::Display for Here {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} in {}", self.at, self.map)?;
        if let (Some(d), Some(r)) = (self.dungeon, self.room) {
            write!(f, ", {d} room {r}")?;
        }
        Ok(())
    }
}

impl Dev {
    pub fn here(&self) -> Result<Here> {
        let at = crate::checks::xyz(self.link()?);
        let (map, room) = self.map_room()?;
        let dungeon = (crate::entrances::DUNGEONS.iter()).find(|d| d.node.get() == map);
        Ok(Here {
            at,
            map,
            dungeon: dungeon.map(|d| d.id),
            room,
        })
    }

    /// Link's map and, in a dungeon, his room: [`Self::here`] without
    /// asking the hook where he stands.
    pub fn map_room(&self) -> Result<(String, Option<i32>)> {
        let map = self.state()?.map;
        let room = self.room(&map)?;
        Ok((map, room))
    }
}

impl<M: Memory> Dev<M> {
    /// The room Link stands in, where `map` is a dungeon's.
    pub(super) fn room(&self, map: &str) -> Result<Option<i32>> {
        if !(crate::entrances::DUNGEONS.iter()).any(|d| d.node.get() == map) {
            return Ok(None);
        }
        let bytes = self.value_of(DUNGEON_ROOM)?;
        ensure!(bytes.len() >= 4, "DungeonRoom is {} bytes", bytes.len());
        Ok(Some(i32::from_le_bytes(bytes[..4].try_into()?)))
    }
}
