//! Queen Gohma's gate, open again to a Link who left her alive (#1751).
//!
//! The scene as he walks in sets [`SHUT`], and the map keeps her gate down
//! for as long as it's set. It wakes her too. Her room clears it only once
//! the Deku Tree's quest is complete, and the save holds it: vanilla never
//! lets Link leave before that. A seed does, by Return to Start, a shuffled
//! boss door or a Try Again that keeps his progress, and the gate then
//! stayed shut for good.
//!
//! So each map load clears it. The gate is up as Link comes back, and the
//! scene plays again as he walks in, since her room asks only [`SHUT`] and
//! the quest for it. Once she's beaten her room takes the scene away, so the
//! gate stays up.

use anyhow::Result;
use ounce_formats::Byml;

use crate::entrances::quests::leavable;
use crate::gamedata;
use crate::known::{FlagName, flag};
use crate::settings::NewGame;

/// Her gate is down, and she's awake.
const SHUT: &FlagName = flag::INSIDE_THE_DEKU_TREE_BOSS_AREA_SHUT_IN;

/// Clears [`SHUT`] on each map load, when `new_game` lets Link leave a boss
/// alive.
pub fn game_data(root: &mut Byml, new_game: &NewGame) -> Result<()> {
    if leavable(new_game) {
        gamedata::clear_on_load(root, SHUT)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::GameData;
    use crate::known::{actor, map};
    use crate::placed::Map;
    use crate::settings::{Setting, Words};

    #[test]
    fn the_flag_a_map_load_clears_is_what_holds_her_gate_down() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let deku = Map::open(&romfs, map::INSIDE_THE_DEKU_TREE).unwrap();
        let gate = actor::OBJ_INSIDE_THE_DEKU_TREE_SWITCH_SHUTTER_A_01;
        let gate = (deku.placements().into_iter())
            .find(|p| *gate == p.name)
            .unwrap();
        let falls = &deku.shifts()[&gate.hash.unwrap()];
        assert_eq!(falls.flag, SHUT.get());
        assert!(falls.by[1] < -2.0, "{falls:?}");
    }

    #[test]
    fn a_map_load_opens_her_gate_only_where_link_can_leave_her_alive() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let reset = |on: &[Setting]| {
            let new_game = NewGame {
                on: Words::of(on.iter().copied()),
                ..NewGame::default()
            };
            let gd = GameData::edited(&romfs, |root| game_data(root, &new_game)).unwrap();
            let shut = ounce_formats::murmur3(SHUT);
            let found = gd.resets().find(|(hash, ..)| *hash == shut);
            found.unwrap().2
        };
        // Kept in the save, and cleared on each load beside.
        let (kept, cleared) = (8, 9);
        assert_eq!(reset(&[]), kept);
        assert_eq!(reset(&[Setting::ReturnToStart]), cleared);
        assert_eq!(reset(&[Setting::KeepProgress]), cleared);
    }
}
