//! Where Link is on the map as the app draws it, and which of its floors'
//! drawings the running game shows.

use anyhow::{Context, Result};
use serde::Serialize;

use super::Dev;
use crate::live;
use zootr_derive::map::drawn::Drawn;
use zootr_game::saved::{Saved, WATER_TEMPLE_LEVEL};
use zootr_seed::map::art::DungeonFloors;
use zootr_seed::map::pins;
use zootr_seed::map::states::{self, Following};

/// Where Link is, as the map shows it.
#[derive(Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Here {
    /// His map, by Banc param name.
    pub map: String,
    /// x, y (up), z in m: the lake and the ranch share Hyrule Field's
    /// map, so the spot picks between their pictures.
    pub at: [f32; 3],
    /// In a dungeon, the floor its map shows him on.
    pub floor: Option<String>,
    /// Which way he faces, in radians: toward `(sin, 0, cos)` of it.
    pub yaw: f32,
    /// Whether he's a child: a dungeon's map is both ages'.
    pub child: bool,
    /// The area he stands in, where his map holds several (the field
    /// holds the ranch and the lake).
    pub area: Option<String>,
    /// The room plan whose floor he stands on: a grotto's, or a room's
    /// past its picture's edge.
    pub room: Option<String>,
}

impl Dev {
    /// Where Link is on the map `drawn`.
    pub fn on_map(&self, drawn: &Drawn) -> Result<Here> {
        // One question to the hook: the map polls this often.
        let at = self.link()?;
        let (map, room) = self.map_room()?;
        let yaw = self.yaw()?;
        let child = self.child()?;
        let (map, mut floor) = pins::followed(&drawn.heights, &map, room, at[1]);
        let area = (drawn.regions.get(&map))
            .and_then(|r| r.link_at(at, child))
            .map(str::to_owned);
        let room = (drawn.rooms.iter())
            .find(|r| r.map == map && r.holds(at))
            .map(|r| r.id.clone());
        if let Some(room) = &room {
            floor = drawn.heights.get(room).map(|f| f.at(at[1]));
        }
        Ok(Here {
            map,
            at,
            floor,
            yaw,
            child,
            area,
            room,
        })
    }

    /// The way the game now draws each of the dungeons' `floors` it draws
    /// several ways.
    pub fn floors_drawn(&self, floors: &DungeonFloors) -> Result<Following> {
        let (game, global) = (self.game(), self.global());
        let bools = live::bools(game, global, &states::BOOLS.map(Saved::id))?;
        let level = live::value(game, global, WATER_TEMPLE_LEVEL.id())?;
        let level = i32::from_le_bytes(level.get(..4).context("a short water level")?.try_into()?);
        Ok(states::following(floors, |hash| {
            match states::BOOLS.iter().position(|b| b.id() == hash) {
                Some(i) => i64::from(bools[i]),
                None if hash == WATER_TEMPLE_LEVEL.id() => i64::from(level),
                None => 0,
            }
        }))
    }
}
