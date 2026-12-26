//! Fights that start over for a Link who left them alive.
//!
//! Vanilla never lets Link leave these. A seed does, by Return to Start, a
//! shuffled boss door or a Try Again that keeps his progress. What a fight
//! had set by then is in the save, and it kept him from ever finishing:
//!
//! | Fight | Set as it starts | So a Link who comes back |
//! |---|---|---|
//! | Queen Gohma (#1751) | her gate is down | can't get in |
//! | Dark Link | his doors are locked | can't get in |
//! | Big Octo | its scene has played, and the door is locked | is shut in with an octo that never wakes |
//!
//! So each map load clears those. Gohma's scene and Dark Link's then play
//! again as Link walks in, since their rooms ask only the flag cleared and
//! whether they're beaten.
//!
//! Big Octo's asks for Princess Ruto on the lift, and she's gone from there
//! once it has played. Its room now plays it again as Link comes in, with
//! the octo out, not beaten, and the scene not played since the load.

use anyhow::{Context, Result};
use ounce_formats::Byml;
use ounce_formats::ainb::{File, Node};
use ounce_romfs::{ModBuilder, Romfs};

use crate::entrances::quests::leavable;
use crate::gamedata;
use crate::graphs::{link_from, logic, node};
use crate::known::{FlagName, ModuleName, Name, field, flag, module};
use crate::settings::NewGame;

/// What each map load clears: Gohma's gate, Dark Link's doors, then Big
/// Octo's scene and its door.
const CLEARED: [&FlagName; 4] = [
    flag::INSIDE_THE_DEKU_TREE_BOSS_AREA_SHUT_IN,
    flag::WATER_TEMPLE_DARK_LINK_ROOM_LOCKED,
    OCTO_SCENE,
    OCTO_DOOR,
];
const OCTO_SCENE: &FlagName = flag::HAVE_PLAYED_EVENT_GET_STONE_OF_WATER_RUTO_GET_STONE;
const OCTO_DOOR: &FlagName = flag::INSIDE_JABU_JABU_BELLY_GIMIC_MIDBOSS_DOORLOCK;

/// Big Octo's room, and one whose graph asks if Link is in the room.
const OCTO_ROOM: &ModuleName = module::INSIDE_JABU_JABU_BELLY_LEVEL_ROOM_06_PREFAB_336B;
const ASKS_THE_ROOM: &ModuleName = module::INSIDE_JABU_JABU_BELLY_LEVEL_ROOM_12_PREFAB_1D03;

/// Clears [`CLEARED`] on each map load, when `new_game` lets Link leave a
/// fight alive.
pub fn game_data(root: &mut Byml, new_game: &NewGame) -> Result<()> {
    if leavable(new_game) {
        for flag in CLEARED {
            gamedata::clear_on_load(root, flag)?;
        }
    }
    Ok(())
}

/// Big Octo's room, its scene played again when `new_game` lets Link leave a
/// fight alive.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, new_game: &NewGame) -> Result<()> {
    if !leavable(new_game) {
        return Ok(());
    }
    let room = logic(OCTO_ROOM);
    let asks = romfs.read(&logic(ASKS_THE_ROOM))?;
    builder.write(&room, &wakes_again(&romfs.read(&room)?, &asks)?)
}

fn wakes_again(room: &[u8], asks: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(room)?;
    let g = f.graph()?;
    let source = |node: &Node, input: &Name| {
        let input = node
            .input(input.get())
            .with_context(|| format!("no {input}"))?;
        Ok::<_, anyhow::Error>(input.sources.first().context("reads nothing")?.node)
    };
    // The octo is out and not beaten.
    let out = field::CREATE_BIG_OCTO;
    let octo = (g.nodes.iter().find(|n| n.input(out.get()).is_some())).context("no octo")?;
    let out = source(octo, out)?;
    let named = field::GAME_DATA_NAME_BOOL;
    let played = (field::HOLD_GAME_DATA_GET_BOOL_SIMPLE, named);
    let played = node(&g, played, OCTO_SCENE.get())?;
    let (played, ..) = link_from(&g, played, field::BOOL.get())?;
    // The scene locks the door as it ends.
    let locks = (field::TRIGGER_GAME_DATA_SET_BOOL_TRUE, named);
    let locks = node(&g, locks, OCTO_DOOR.get())?;
    let scene = source(&g.nodes[locks], field::IS_DRIVE)?;
    let starts = source(&g.nodes[scene], field::EVENT_REQUEST_TRIGGER)?;

    let other = File::parse(asks)?;
    let query = field::HOLD_DUNGEON_ROOM_QUERY_IS_IN_CURRENT_ROOM.get();
    let inside = f.copy_node(&other, other.find(query).context("no room query")?)?;
    let again = f.duplicate(out)?;
    let all = field::BOOL_MULTI.get();
    f.add_source(again, all, played, field::FALSE.get())?;
    f.add_source(again, all, inside, field::IS_IN_CURRENT_ROOM.get())?;
    f.add_source(starts, all, again, field::TRUE.get())?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, check};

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
        assert_eq!(falls.flag, CLEARED[0].get());
        assert!(falls.by[1] < -2.0, "{falls:?}");
    }

    #[test]
    fn a_map_load_clears_them_only_where_link_can_leave_a_fight_alive() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let resets = |on: &[Setting]| {
            let new_game = NewGame {
                on: Words::of(on.iter().copied()),
                ..NewGame::default()
            };
            let gd = GameData::edited(&romfs, |root| game_data(root, &new_game)).unwrap();
            CLEARED.map(|flag| {
                let flag = ounce_formats::murmur3(flag);
                gd.resets().find(|(hash, ..)| *hash == flag).unwrap().2
            })
        };
        // Kept in the save, and cleared on each load beside.
        let (kept, cleared) = ([8; 4], [9; 4]);
        assert_eq!(resets(&[]), kept);
        assert_eq!(resets(&[Setting::ReturnToStart]), cleared);
        assert_eq!(resets(&[Setting::KeepProgress]), cleared);
    }

    /// Ruto's way of starting the scene stays, and Link's asks for an octo
    /// that's out and not beaten, a scene not played, and Link in the room.
    #[test]
    fn big_octos_scene_plays_again_for_a_link_who_comes_back() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let read = |module| romfs.read(&logic(module)).unwrap();
        let was = Graph::parse(&read(OCTO_ROOM)).unwrap();
        let now = wakes_again(&read(OCTO_ROOM), &read(ASKS_THE_ROOM)).unwrap();
        check(&now).unwrap();
        let now = Graph::parse(&now).unwrap();
        let from = |g: &Graph, n: usize| -> Vec<(usize, String)> {
            let sources = &g.nodes[n].input(field::BOOL_MULTI.get()).unwrap().sources;
            sources.iter().map(|s| (s.node, s.output.clone())).collect()
        };
        assert_eq!(now.nodes.len(), was.nodes.len() + 2);
        let (inside, again) = (was.nodes.len(), was.nodes.len() + 1);
        let (starts, ..) = link_from(&now, again, "True").unwrap();
        let [ruto, link] = &from(&now, starts)[..] else {
            panic!("{:?}", from(&now, starts))
        };
        assert_eq!(from(&was, starts), std::slice::from_ref(ruto));
        assert_eq!(*link, (again, "True".into()));

        let asks = from(&now, again);
        let flags = asks.iter().filter(|(n, _)| *n != inside).map(|(n, on)| {
            let [(hold, _)] = from(&now, *n)[..] else {
                panic!("{n} reads more than a flag")
            };
            let flag = now.nodes[hold].str(field::GAME_DATA_NAME_BOOL).unwrap();
            (flag, on.as_str())
        });
        let wanted = [
            (flag::GET_STONE_OF_WATER_BIG_OCTO_APPEAR.get(), "True"),
            (flag::GET_STONE_OF_WATER_BIG_OCTO_DEFEAT.get(), "False"),
            (OCTO_SCENE.get(), "False"),
        ];
        assert_eq!(flags.collect::<Vec<_>>(), wanted);
        assert_eq!(asks.last().unwrap().0, inside);
    }
}
