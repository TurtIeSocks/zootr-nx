//! Boss Door Hints: A at a chained boss door, while Link lacks its boss key,
//! says which key opens it ([`crate::check_point`]), and a dedicated hint adds
//! where that waits. The game says nothing there. The Dream World's copies of
//! these doors stay as they are.

use anyhow::{Context, Result};
use oot_api::Placement;
use ounce_formats::Byml;
use ounce_romfs::{ModBuilder, Romfs};

use crate::check_point::{self, CheckPoint, Opener, Parts};
use crate::dungeon::Dungeon;
use crate::flows::{self, Rewrites};
use crate::keys::KeyModes;
use crate::known::{FlagName, flag, scene};
use crate::ocarina::Models;
use crate::placed::is_static;
use crate::rsdb;
use crate::settings::{NewGame, Setting};
use crate::text::Copies;
use crate::world::node_of;

#[cfg(test)]
mod tests;

/// What A at each door runs and says: an event, and its line in
/// [`check_point::FILE`].
pub const FOREST: &str = "ZootrForestBossDoor";
pub const FIRE: &str = "ZootrFireBossDoor";
pub const WATER: &str = "ZootrWaterBossDoor";
pub const SHADOW: &str = "ZootrShadowBossDoor";
pub const SPIRIT: &str = "ZootrSpiritBossDoor";
pub const CASTLE: &str = "ZootrCastleBossDoor";

/// One boss door on a chain.
struct Door {
    dungeon: Dungeon,
    /// The chain's lock, whose Z faces the hallway.
    lock: Placement,
    point: CheckPoint,
    /// The line with no hint, which the hint opens with.
    says: &'static str,
}

const fn door(
    dungeon: Dungeon,
    lock: Placement,
    name: &'static str,
    shut: Option<&'static FlagName>,
    says: &'static str,
) -> Door {
    Door {
        dungeon,
        lock,
        point: CheckPoint {
            name,
            opener: Opener::BossKey(dungeon),
            shut,
        },
        says,
    }
}

const DOORS: [Door; 6] = [
    door(
        Dungeon::ForestTemple,
        Placement::ForestTempleBossDoorLock,
        FOREST,
        None,
        "Only the Forest Temple's Boss Key opens this door.",
    ),
    door(
        Dungeon::FireTemple,
        Placement::FireTempleBossDoorLock,
        FIRE,
        // Darunia stands there first. The chain hangs once he's gone in.
        Some(flag::FIRE_TEMPLE_ROOM02_CREATE_CHAIN),
        "Only the Fire Temple's Boss Key opens this door.",
    ),
    door(
        Dungeon::WaterTemple,
        Placement::WaterTempleBossDoorLock,
        WATER,
        None,
        "Only the Water Temple's Boss Key opens this door.",
    ),
    door(
        Dungeon::ShadowTemple,
        Placement::ShadowTempleBossDoorLock,
        SHADOW,
        None,
        "Only the Shadow Temple's Boss Key opens this door.",
    ),
    door(
        Dungeon::SpiritTemple,
        Placement::SpiritTempleBossDoorLock,
        SPIRIT,
        None,
        "Only the Spirit Temple's Boss Key opens this door.",
    ),
    door(
        Dungeon::GanonsCastle,
        Placement::GanonsCastleBossDoorLock,
        CASTLE,
        None,
        // The key's own name in the game (`key_tints`).
        "Only Ganondorf's Castle's Boss Key opens this door.",
    ),
];

/// What a door adds when a goal gives its key.
const BY_GOAL: &str = "It comes once this seed's goal for it is met.";

pub fn on(new_game: &NewGame) -> bool {
    new_game.on.has(Setting::BossDoorHints)
}

/// The events A at the doors runs.
pub fn ask(rewrites: &mut Rewrites) -> Result<()> {
    let talk = Models::of(&flows::timeline(rewrites.romfs(), scene::SY_OCARINA)?)?.plain;
    rewrites.edit(check_point::FLOW.get(), |flow| {
        DOORS.iter().try_for_each(|d| d.point.entry(flow, &talk))
    })
}

/// Each event's row.
pub fn events(events: &mut rsdb::Events) -> Result<()> {
    DOORS.iter().try_for_each(|d| d.point.event(events))
}

/// Each event's line, with no hint.
pub fn captions(new_game: &NewGame) -> Copies<'static> {
    let modes = KeyModes::of(new_game);
    check_point::captions(DOORS.iter().map(|d| {
        let says = match modes.boss(d.dungeon) {
            None => format!("{}\n{BY_GOAL}", d.says),
            Some(_) => d.says.to_owned(),
        };
        (&d.point, says)
    }))
}

/// Each point's graph.
pub fn write_logic(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let parts = Parts::load(romfs)?;
    (DOORS.iter()).try_for_each(|d| d.point.write(builder, &parts))
}

/// Stands the point in Banc `root`, at `rel`, where that's a map with a
/// chained boss door. Says whether it was.
pub fn place(rel: &str, root: &mut Byml, new_game: &NewGame) -> Result<bool> {
    if !on(new_game) || !is_static(rel) {
        return Ok(false);
    }
    let (map, _) = node_of(rel);
    let Some(door) = DOORS.iter().find(|d| d.dungeon.name().get() == map) else {
        return Ok(false);
    };
    (door.point.stand(root, door.lock.hash(), 1, 1.0))
        .with_context(|| format!("a point at {:?}", door.lock))?;
    Ok(true)
}
