//! Trials Need Medallions: each of the six trial doors in Ganon's Castle is
//! barred on the lobby's side until Link holds its medallion. The bars are
//! the game's own, which already stand at the Light Trial's door, taken out.
//! The other five take that door's set. A at the bars says which medallion
//! opens them ([`crate::check_point`]).

mod logic;
mod map;

use anyhow::Result;
use oot_api::Placement;

pub use self::logic::write as write_logic;
pub use self::map::place;
use crate::check_point::{self, CheckPoint, Opener};
use crate::english;
use crate::flows::{self, Rewrites};
use crate::known::{ItemName, ModuleName, Name, field, item, module, scene};
use crate::ocarina::Models;
use crate::rsdb;
use crate::settings::{NewGame, Setting};
use crate::text::Copies;

/// What A at each trial's bars runs and says: an event, and its line in
/// [`check_point::FILE`].
pub const FOREST: &str = "ZootrForestTrialBarred";
pub const FIRE: &str = "ZootrFireTrialBarred";
pub const WATER: &str = "ZootrWaterTrialBarred";
pub const SPIRIT: &str = "ZootrSpiritTrialBarred";
pub const SHADOW: &str = "ZootrShadowTrialBarred";
pub const LIGHT: &str = "ZootrLightTrialBarred";

/// The side of a door the lobby is on, along the door's own Z.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Plus,
    Minus,
}

impl Side {
    fn sign(self) -> f32 {
        match self {
            Side::Plus => 1.0,
            Side::Minus => -1.0,
        }
    }

    fn lock(self) -> &'static Name {
        match self {
            Side::Plus => field::LOCK_PLUS_Z,
            Side::Minus => field::LOCK_MINUS_Z,
        }
    }

    /// The input that takes this side's bars away for good.
    fn no_bars(self) -> &'static Name {
        match self {
            Side::Plus => field::INVALID_LATTICE_PLUS_Z,
            Side::Minus => field::INVALID_LATTICE_MINUS_Z,
        }
    }
}

/// One trial's door.
struct Trial {
    door: Placement,
    lobby: Side,
    /// The graph that runs it, and what that calls the door's set.
    graph: &'static ModuleName,
    set: &'static Name,
    item: &'static ItemName,
    point: CheckPoint,
}

const LOBBY: &ModuleName = module::INSIDE_GANON_CASTLE_LEVEL_ROOM_01_PREFAB_60FE;

const fn trial(
    door: Placement,
    lobby: Side,
    graph: &'static ModuleName,
    set: &'static Name,
    name: &'static str,
    item: &'static ItemName,
) -> Trial {
    Trial {
        door,
        lobby,
        graph,
        set,
        item,
        point: CheckPoint {
            name,
            opener: Opener::Item(item),
            shut: None,
        },
    }
}

const TRIALS: [Trial; 6] = [
    trial(
        Placement::GanonsCastleForestTrialDoor,
        Side::Minus,
        LOBBY,
        field::DUNGEON_SWITCH_SHUTTER_SET_3E0E_DCAF,
        FOREST,
        item::MEDAL_FOREST,
    ),
    trial(
        Placement::GanonsCastleFireTrialDoor,
        Side::Plus,
        LOBBY,
        field::DUNGEON_SWITCH_SHUTTER_SET_3E0E_00D6,
        FIRE,
        item::MEDAL_FIRE,
    ),
    trial(
        Placement::GanonsCastleWaterTrialDoor,
        Side::Minus,
        LOBBY,
        field::DUNGEON_SWITCH_SHUTTER_SET_3E0E_A3C2,
        WATER,
        item::MEDAL_WATER,
    ),
    trial(
        Placement::GanonsCastleSpiritTrialDoor,
        Side::Minus,
        LOBBY,
        field::DUNGEON_SWITCH_SHUTTER_SET_3E0E_33CE,
        SPIRIT,
        item::MEDAL_SPIRIT,
    ),
    trial(
        Placement::GanonsCastleShadowTrialDoor,
        Side::Plus,
        LOBBY,
        field::DUNGEON_SWITCH_SHUTTER_SET_3E0E_6F86,
        SHADOW,
        item::MEDAL_SHADOW,
    ),
    trial(
        Placement::GanonsCastleLightTrialDoor,
        Side::Minus,
        module::INSIDE_GANON_CASTLE_LEVEL_ROOM_12_PREFAB_6F15,
        field::DUNGEON_SWITCH_SHUTTER_WITH_LOCK_SET_3B94_51D5,
        LIGHT,
        item::MEDAL_LIGHT,
    ),
];

/// The door whose set has bars.
const BARRED: Placement = Placement::GanonsCastleLightTrialDoor;

fn points() -> impl Iterator<Item = &'static CheckPoint> {
    TRIALS.iter().map(|t| &t.point)
}

pub fn on(new_game: &NewGame) -> bool {
    new_game.on.has(Setting::TrialsNeedMedallions)
}

/// The events A at the bars runs.
pub fn ask(rewrites: &mut Rewrites) -> Result<()> {
    let talk = Models::of(&flows::timeline(rewrites.romfs(), scene::SY_OCARINA)?)?.plain;
    rewrites.edit(check_point::FLOW.get(), |flow| {
        points().try_for_each(|p| p.entry(flow, &talk))
    })
}

/// Each event's row.
pub fn events(events: &mut rsdb::Events) -> Result<()> {
    points().try_for_each(|p| p.event(events))
}

/// Each event's line, with no hint.
pub fn captions() -> Copies<'static> {
    check_point::captions(TRIALS.iter().map(|t| {
        let name = english::item(t.item).unwrap_or_else(|| t.item.get());
        (&t.point, format!("Only the {name} opens this door."))
    }))
}

#[cfg(test)]
mod tests;
