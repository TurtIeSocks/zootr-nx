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
//! | The Shadow Temple's Keese | their counter is out, which bars the door | is put back outside |
//! | Big Octo | its scene has played, and the door is locked | is shut in with an octo that never wakes |
//!
//! So each map load clears those. Gohma's scene and Dark Link's then play
//! again as Link walks in, since their rooms ask only the flag cleared and
//! whether they're beaten. The Keese's counter comes out again as he walks in.
//! Every other room's waits on the door itself, not on a flag, so it's gone
//! with the load.
//!
//! Big Octo's asks for Princess Ruto on the lift, and she's gone from there
//! once it has played. Its room now plays it again as Link walks up to the
//! lift, with the octo out, not beaten, and the scene not played since the
//! load. Its flags stay out of the save as well: a save made in the fight
//! would load them set, with the octo asleep and the door barred.

use anyhow::{Context, Result, ensure};
use ounce_formats::Byml;
use ounce_formats::ainb::{File, Node};
use ounce_romfs::{ModBuilder, Romfs};

use crate::entrances::quests::leavable;
use crate::gamedata;
use crate::graphs::{logic, node};
use crate::known::{FlagName, ModuleName, Name, field, flag, module};
use crate::settings::NewGame;

/// What each map load clears: Gohma's gate, Dark Link's doors and the
/// Keese's counter.
const CLEARED: [&FlagName; 3] = [
    flag::INSIDE_THE_DEKU_TREE_BOSS_AREA_SHUT_IN,
    flag::WATER_TEMPLE_DARK_LINK_ROOM_LOCKED,
    flag::SHADOW_TEMPLE_LEVEL_ROOM_13_DOOR_CONTROL,
];
/// What no save keeps: Big Octo's scene and its door.
const UNSAVED: [&FlagName; 2] = [OCTO_SCENE, OCTO_DOOR];
const OCTO_SCENE: &FlagName = flag::HAVE_PLAYED_EVENT_GET_STONE_OF_WATER_RUTO_GET_STONE;
const OCTO_DOOR: &FlagName = flag::INSIDE_JABU_JABU_BELLY_GIMIC_MIDBOSS_DOORLOCK;

/// Big Octo's room, and the area round its lift. The one
/// on its floor reaches the door, and would bar it with Link outside.
const OCTO_ROOM: &ModuleName = module::INSIDE_JABU_JABU_BELLY_LEVEL_ROOM_06_PREFAB_336B;
const LIFT: &Name = field::AREA_3D0B;

/// Clears [`CLEARED`] on each map load and keeps [`UNSAVED`] out of the
/// save, when `new_game` lets Link leave a fight alive.
pub fn game_data(root: &mut Byml, new_game: &NewGame) -> Result<()> {
    if leavable(new_game) {
        for flag in CLEARED {
            gamedata::clear_on_load(root, flag)?;
        }
        for flag in UNSAVED {
            gamedata::unsave(root, flag)?;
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
    builder.write(&room, &wakes_again(&romfs.read(&room)?)?)
}

fn wakes_again(room: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(room)?;
    let g = f.graph()?;
    // The node `input` reads, and the first node whose `input` reads `of`.
    let source = |node: &Node, input: &Name| {
        let input = node.input(input.get());
        Some(input?.sources.first()?.node)
    };
    let reader = |input: &Name, of: usize| {
        let reads = |n: &Node| source(n, input) == Some(of);
        (g.nodes.iter().position(reads)).with_context(|| format!("no {input} reads {of}"))
    };
    let all = field::BOOL_MULTI;
    // The octo is out and not beaten.
    let out = (g
        .nodes
        .iter()
        .find_map(|n| source(n, field::CREATE_BIG_OCTO)))
    .context("no octo")?;
    let named = field::GAME_DATA_NAME_BOOL;
    let played = (field::HOLD_GAME_DATA_GET_BOOL_SIMPLE, named);
    let played = reader(all, node(&g, played, OCTO_SCENE.get())?)?;
    // Link is by the lift.
    let lift = (field::ACTOR_LOGIC_AREA_ACTOR, field::INSTANCE_NAME);
    let link = reader(field::SENSOR_HIT_INFO_MULTI, node(&g, lift, LIFT.get())?)?;
    let watched = g.nodes[link].str(field::ACTOR_NAME);
    ensure!(
        watched == Some(field::PLAYER.get()),
        "{watched:?} by the lift"
    );
    // The scene locks the door as it ends.
    let locks = (field::TRIGGER_GAME_DATA_SET_BOOL_TRUE, named);
    let locks = node(&g, locks, OCTO_DOOR.get())?;
    let scene = source(&g.nodes[locks], field::IS_DRIVE).context("nothing locks the door")?;
    let starts = source(&g.nodes[scene], field::EVENT_REQUEST_TRIGGER);
    let starts = starts.context("nothing starts the scene")?;

    let again = f.duplicate(out)?;
    f.add_source(again, all.get(), played, field::FALSE.get())?;
    f.add_source(again, all.get(), link, field::IS_HIT.get())?;
    f.add_source(starts, all.get(), again, field::TRUE.get())?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ounce_formats::ainb::{Graph, check};

    use super::*;
    use crate::gamedata::GameData;
    use crate::graphs::link_from;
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
        let kept = |on: &[Setting]| {
            let new_game = NewGame {
                on: Words::of(on.iter().copied()),
                ..NewGame::default()
            };
            let gd = GameData::edited(&romfs, |root| game_data(root, &new_game)).unwrap();
            let reset = |flag: &FlagName| {
                let flag = ounce_formats::murmur3(flag);
                gd.resets().find(|(hash, ..)| *hash == flag).unwrap().2
            };
            (CLEARED.map(reset), UNSAVED.map(reset))
        };
        // Kept in the save, cleared on each load beside, or only cleared.
        let vanilla = ([8; 3], [8; 2]);
        let edited = ([9; 3], [1; 2]);
        assert_eq!(kept(&[]), vanilla);
        assert_eq!(kept(&[Setting::ReturnToStart]), edited);
        assert_eq!(kept(&[Setting::KeepProgress]), edited);
    }

    /// An enemy counter bars its room's door while it's out. One that comes
    /// out by a flag stays out past a map load, unless the load clears it.
    #[test]
    fn no_flag_keeps_an_enemy_counter_out_past_a_map_load() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut by_flag = BTreeSet::new();
        for file in romfs.files("Logic").unwrap() {
            if !file.contains(".ainb") {
                continue;
            }
            let g = Graph::parse(&romfs.read(&file).unwrap()).unwrap();
            for n in &g.nodes {
                if n.name != field::ACTOR_LOGIC_ENEMY_COUNTER.get() {
                    continue;
                }
                let made = n.input(field::LOGIC_CREATE.get());
                for s in made.iter().flat_map(|i| &i.sources) {
                    by_flag.extend(
                        g.nodes[s.node]
                            .str(field::GAME_DATA_NAME_BOOL)
                            .map(str::to_owned),
                    );
                }
            }
        }
        let held: Vec<_> = by_flag.iter().map(String::as_str).collect();
        assert_eq!(held, [CLEARED[2].get()]);
    }

    /// Ruto's way of starting the scene stays, and Link's asks for an octo
    /// that's out and not beaten, a scene not played, and Link by the lift.
    #[test]
    fn big_octos_scene_plays_again_for_a_link_who_comes_back() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let room = romfs.read(&logic(OCTO_ROOM)).unwrap();
        let was = Graph::parse(&room).unwrap();
        let now = wakes_again(&room).unwrap();
        check(&now).unwrap();
        let now = Graph::parse(&now).unwrap();
        let from = |g: &Graph, n: usize| -> Vec<(usize, String)> {
            let sources = &g.nodes[n].input(field::BOOL_MULTI.get()).unwrap().sources;
            sources.iter().map(|s| (s.node, s.output.clone())).collect()
        };
        assert_eq!(now.nodes.len(), was.nodes.len() + 1);
        let again = was.nodes.len();
        let (starts, ..) = link_from(&now, again, "True").unwrap();
        let [ruto, back] = &from(&now, starts)[..] else {
            panic!("{:?}", from(&now, starts))
        };
        assert_eq!(from(&was, starts), std::slice::from_ref(ruto));
        assert_eq!(*back, (again, "True".into()));

        let mut asks = from(&now, again);
        let (link, hit) = asks.pop().unwrap();
        assert_eq!(hit, "IsHit");
        assert_eq!(now.nodes[link].str(field::ACTOR_NAME), Some("Player"));
        let flags = asks.iter().map(|(n, on)| {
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
    }
}
