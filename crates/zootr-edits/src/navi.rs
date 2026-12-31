//! Quiet Navi: the talks Navi starts on her own, stepped over. See
//! `docs/superpowers/specs/2026-11-11-quiet-navi-design.md`.

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Link};

use crate::flows::{self, Rewrites};
use crate::known::{EntryName, FlowName, actor, entry, flag, flow, map, scene};

/// Entry points that make Navi talk without Link asking, by flow. Every one
/// the sweep finds is here or in [`ASKED`]/[`ASKED_FLOW`]; the test
/// `every_navi_talk_is_quieted_or_kept` reads the whole dump and says which
/// one a new nag belongs in.
pub const FORCED: [(&FlowName, &[&EntryName]); 28] = [
    (
        scene::SY_BANC_CHANGE_ARRIVE,
        &[
            flow::GET_STONE_OF_FIRE_ARRIVE_FROM_KOKIRI.entry(),
            // The ocarina guide on the first walk into Hyrule Field.
            scene::SY_BANC_CHANGE_ARRIVE_HYRULE_FIELD.entry(),
            // Navi's line on the first ride into Lake Hylia.
            scene::SY_BANC_CHANGE_ARRIVE_LAKE_HYLIA_02.entry(),
        ],
    ),
    // Leaving a dungeon the sages' way: Navi repeats what to do next.
    (
        scene::SY_BANC_CHANGE_ESCAPE_DUNGEON,
        &[
            entry::GET_STONE_OF_FIRE_NAVI_REPEAT,
            flow::GET_STONE_OF_FIRE_COMPLETE.entry(),
            flow::FOREST_TEMPLE_SAGE_OF_FOREST_ESCAPE_FROM_TEMPLE_OUT_SIDE.entry(),
        ],
    ),
    (
        flow::NAVI_HINT,
        &[
            entry::HINT_DUNGEON_TUTORIAL_EVENT,
            entry::HINT_TRIAL,
            flow::NAVI_HINT_SHIELD_HYLIAN.entry(),
            flow::NAVI_HINT_SHIELD_HYLIAN_BUY_SHOP.entry(),
            entry::NAVI_HINT_SHIELD_HYLIAN_PLAY_CHECK,
            entry::NAVI_HINT_SHIELD_HYLIAN_PLAY_CHECK_BUY_SHOP,
        ],
    ),
    (
        flow::ALL_SAGE,
        &[
            flow::NAVI_GUIDE_SHEIK_SPIRIT_TEMPLE.entry(),
            flow::NAVI_GUIDE_SHEIK_UNDER_WELL.entry(),
            // Her own line after the Light Arrow, setting up the run to the
            // castle.
            entry::NAVI_TALK,
            flow::MARKET_ADULT_FIELD_GET_ARROW_LIGHT.entry(),
            flow::GET_ARROW_LIGHT_OCARINA_BACK_TIME_TEMPLE.entry(),
        ],
    ),
    (
        flow::DOOR_OF_TIME,
        &[
            flow::DOOR_OF_TIME_GET_OCARINA_OF_TIME_AREA_OUT.entry(),
            entry::DOOR_OF_TIME_NAVI_REPEAT,
            entry::DOOR_OF_TIME_ESCAPE,
        ],
    ),
    (
        flow::GATHERING_TOKEN_GOLD,
        &[
            flow::NAVI_GUIDE_GATHERING_TOKEN_GOLD.entry(),
            flow::NAVI_GUIDE_TOKEN_GOLD_OVER10.entry(),
        ],
    ),
    (
        flow::GET_STONE_OF_WATER,
        &[flow::STONE_OF_WATER_ELEVATED_FLOOR_NAVI_TALK.entry()],
    ),
    (
        flow::SAGE_OF_SPIRIT,
        &[
            flow::SAGE_OF_SPIRIT_NAVI_CRAWL_TUNNEL.entry(),
            entry::NAVI_LEAVE_DUNGEON,
            // Navi's lines as Link works through the fortress's prison.
            flow::GERUDO_FORTRESS_GOTO_PRISON.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_004.entry(),
            entry::GERUDO_FORTRESS_GOTO_PRISON_ALERT,
            entry::GERUDO_FORTRESS_GOTO_PRISON_PAIR,
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_0.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_014.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_015.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_017.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_018.entry(),
            entry::GERUDO_FORTRESS_GOTO_PRISON_SUB,
            entry::GERUDO_FORTRESS_GOTO_PRISON_SUPRISE,
        ],
    ),
    (
        flow::SAGE_OF_FIRE,
        &[
            entry::SAGE_OF_FIRE_NAVI_SCORCHING,
            flag::SAGE_OF_FIRE_NAVI_CRATER_TALK.entry(),
            // She calls out to Link running into Goron City.
            flow::SAGE_OF_FIRE_CITY_IN.entry(),
            entry::SAGE_OF_FIRE_CITY_IN_03,
            flow::SAGE_OF_FIRE_CITY_IN_CRACK_WALL.entry(),
        ],
    ),
    (
        flow::HOUNTED_WASTELAND_FIELD_RESTART,
        &[
            entry::HOUNTED_WASTE_LAND_RESTART_NAVI,
            flow::HOUNTED_WASTELAND_FIELD_RESTART_TO_ENTRANCE.entry(),
            flow::HOUNTED_WASTELAND_FIELD_RESTART_TO_CHECKPOINT.entry(),
        ],
    ),
    (
        flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER,
        &[
            entry::WINDOWHINT,
            entry::WINDOWHINT_1,
            entry::WINDOWHINT_4,
            entry::STEP_CHECK_CLEAR,
            entry::NAVI_EVENT_CARPENTER_NUMBER,
        ],
    ),
    (
        flow::SAGE_OF_WATER,
        &[
            entry::WATER_TEMPLE_WATER_LEVEL_CHANGE_NAVI,
            entry::DEMO_MELODY_GET_WATER_AFTER,
            // Walking out of Zora's Domain into Zora's River, she reminds
            // Link about the Serenade of Water.
            entry::HOW_TO_GO_TO_WATER_TEMPLE,
        ],
    ),
    (
        map::BOTTOM_OF_THE_WELL.flow(),
        &[
            entry::SUB_EVENT_GET_GLASS_TRUTH_NAVI_REPEAT,
            flow::BOTTOM_OF_THE_WELL_GET_GLASS_TRUTH.entry(),
        ],
    ),
    (
        flow::MINI_GAME_DAMPE_RACE,
        &[
            entry::MINI_GAME_DAMPE_RACE_NAVI_REPEAT,
            flow::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX.entry(),
        ],
    ),
    (
        flow::FOREST_TEMPLE_GIMMICK,
        &[
            entry::FIRST_TIME_BLOCK,
            entry::FOREST_TEMPLE_ROOM25_FIRST_TIME_BLOCK,
            entry::SACRED_FOREST_FIRST_TIME_BLOCK,
        ],
    ),
    // Reading a sign: Navi's line on the back of one, where there's nothing
    // to read. The read itself, the sign's own text, stays.
    (
        flow::SIGNBOARD_WOOD,
        &[
            entry::TALK_READABLE_ONLY_FRONT,
            entry::TALK_NO_LOOK_READABLE_ONLY_FRONT,
            entry::READ_BACK_SIDE,
            entry::TALK_KOKIRI_MESSAGE_BOARD_A_01,
            entry::READ_BACK_SIDE_KOKIRI_MESSAGE_BOARD_A_01,
            entry::TALK_MESSAGE_BOARD_A_01_RON_RON,
            entry::TALK_GORON_CITY_SECRET_HOLE,
        ],
    ),
    // The Kokiri Forest sign about rolling into a tree: she repeats what the
    // sign just said, pushes Link to try it on the tree beside him, and the
    // sign opens its guide whatever the tutorial setting says.
    (
        actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_02.flow(),
        &[entry::ROLL_ATTACK],
    ),
    // The Kokiri Forest message board, which opens the same guide.
    (actor::OBJ_KOKIRI_MESSAGE_BOARD_A_01.flow(), &[entry::TALK]),
    // The notes lying about the field, read the same way.
    (
        flow::HRL_FIELD_NOTE_00,
        &[
            entry::TALK,
            entry::COMMON,
            entry::DATTE,
            entry::NOT_READ_THIS_FAIRY_NOTE,
            entry::HAVE_READ_THIS_FAIRY_NOTE,
            entry::IS_READ_FAIRY_NOTE_FIRST_TIME,
            entry::LOOP_HAVE_READ_THIS_FAIRY_NOTE0,
            entry::FAIRY_SPIRIT_APPEAR_HRL_FIELD_NOTE,
        ],
    ),
    (flow::HRL_FIELD_NOTE_11, &[entry::TALK]),
    (flow::HRL_FIELD_NOTE_12, &[entry::TALK]),
    (flow::HRL_FIELD_NOTE_11_TREAUREBOX, &[entry::TALK]),
    // The drainpipe into the castle: she says it's too small for child Link.
    (flow::FIELD_TUNNEL_TOO_SMALL, &[entry::ENTRY_POINT0]),
    // Caught in the castle: Navi's line with the guards.
    (
        flow::HYRULE_CASTLE_FOUND_BY_SECURITY,
        &[
            entry::FOUND_BY_SECURITY_COURTYARD,
            entry::FOUND_BY_SECURITY_COMMON_COURTYARD,
        ],
    ),
    // Sleeping: her chatter over each bed Link takes.
    (
        flow::LINK_SLEEP_IN_BED,
        &[
            entry::ENTRY_POINT0,
            entry::COMMON_BED,
            entry::CANCEL,
            entry::SLEEP_UNTIL_MORNING,
            entry::SLEEP_UNTIL_NIGHT,
            entry::SLEEP_BEFORE_MEET_ZELDA,
        ],
    ),
    // Each Great Fairy fountain: her comment on the new spell.
    (
        flow::TRI_FORCE_POINT,
        &[
            entry::DEMO_FAIRY_FOUNTAIN_POWER,
            entry::DEMO_FAIRY_FOUNTAIN_DIN,
            entry::DEMO_FAIRY_FOUNTAIN_FRORE,
            entry::DEMO_FAIRY_FOUNTAIN_WISDOM,
            entry::DEMO_FAIRY_FOUNTAIN_NAYRU,
            entry::DEMO_FAIRY_FOUNTAIN_COURAGE,
            entry::SUB_PLAY_OCARINA_SEQUENCE_FAIRY_FOUNTAIN,
        ],
    ),
    // Farore's Wind: she says something on every warp.
    (flow::WARP_EVENT, &[entry::FARORE_WIND]),
    // The Dream World: her lines pushing a rematch.
    (
        flow::DREAM_BOSS_STAGE,
        &[
            flow::NAVI_HINT_REMATCH.entry(),
            entry::NAVI_HINT_REMATCH_SUB,
            entry::DREAM_NAVI_01,
            entry::DREAM_NAVI_02,
            entry::DREAM_NAVI_03,
        ],
    ),
];

/// Entries that do make Navi talk, and are left alone: she answers what Link
/// asked or checked, speaks inside a conversation he started, or the talk is
/// the get, the menu or the scene he chose. Each row says which.
pub const ASKED: [(&FlowName, &[&EntryName]); 15] = [
    // The Melody of Shine scene's own lines, reached from the sages' flow.
    (flow::ALL_SAGE, &[entry::MELODY_OF_SHINE]),
    // Navi's lines inside the Darunia Jr. conversation.
    (
        flow::SAGE_OF_FIRE,
        &[
            entry::READY_NPC_GORON_DARUNIA_JR_ADULT_TALK,
            entry::STEP01_NPC_GORON_DARUNIA_JR_ADULT_TALK,
            entry::STEP02_NPC_GORON_DARUNIA_JR_ADULT_TALK,
            entry::STEP01_NPC_GORON_DARUNIA_JR_ADULT_BOMB_HIT,
            entry::STEP02_DARUNIA_JR_FIRST_TALK,
        ],
    ),
    // Navi's lines inside the King Zora and Impa conversations.
    (flow::SAGE_OF_WATER, &[entry::KING_ZORA_FROZEN_TALK]),
    (
        flow::GET_STONE_OF_WATER,
        &[
            entry::STEP01_NPC_ZORA_KING_ZORA_CHILD_TALK,
            entry::STONE_OF_WATER_TALK_WITH_IMPA,
        ],
    ),
    // What Ingo's race ends with, and the big goron's own line.
    (
        flow::GET_EPONA,
        &[
            entry::AFTER_WON_GAMBLE_RACE_NPC_HYLIA_INGO_002_ADULT_TALK,
            entry::SUB_EVENT_AFTER_WON_GAMBLE_RACE_OCARINA_WARP,
        ],
    ),
    // Link checking something himself: the door, the stone, the soil, the
    // gauntlet.
    (flow::GET_STONE_OF_FIRE, &[flow::CHECK_DARUNIA_DOOR.entry()]),
    (flow::DOOR_OF_TIME, &[flow::CHECK_SPIRIT_STONE_BASE.entry()]),
    (
        flow::FIELD_PLANT_MAGIC_BEAN,
        &[
            entry::CHECK_SOIL,
            flow::CHECK_SOIL_01.entry(),
            flow::CHECK_SOIL_ZORA_RIVER.entry(),
        ],
    ),
    (
        flow::NAVI_TIPS,
        &[
            entry::GAUNTLET_00,
            entry::GAUNTLET_01,
            entry::GAUNTLET_02,
            entry::GAUNTLET_03,
        ],
    ),
    // The warp-out menu Link opens at a boss room's light.
    (
        flow::COMMON_DUNGEON_WARP_FROM_BOSS_AREA,
        &[
            entry::DUNGEON_WARP_CHOICES,
            entry::DUNGEON_WARP_CHOICES_BASIC,
            entry::DUNGEON_WARP_CHOICES_SEQUENCE,
            entry::DUNGEON_WARP_CHOICES_SPIRIT_TEMPLE,
        ],
    ),
    // The Kokiri egg's own get, the owl's own line, the amiibo guide the
    // tutorial setting already covers, and Saria's Song's own scene.
    (
        flow::GET_IN_EVENT_EGG_HATCHE,
        &[flow::GET_IN_EVENT_EGG_HATCHE.entry()],
    ),
    (
        flow::GOTO_HYRULE_CASTLE,
        &[entry::GOTO_HYRULE_CASTLE_KAEPORA_00],
    ),
    (
        flow::OPEN_ACTION_GUIDE_FOR_ASSIGN_AMIIBO,
        &[entry::ENTRY_POINT0],
    ),
    (scene::SY_OCARINA_SARIA_SONG, &[entry::SARIA_SONG]),
    // The guide Skulltula Dad opens at each token count sits inside his own
    // conversation, whose Yes/No prompts Quiet can't settle.
    (
        flow::GATHERING_TOKEN_GOLD,
        &[
            entry::READY_TALK_SKULL_DAD,
            entry::FINISH_TALK_SKULL_DAD,
            entry::REWARD10,
            entry::REWARD20,
            entry::REWARD100,
        ],
    ),
];

/// Flows where every Navi talk is Link's doing: an NPC's own conversation, a
/// shop's, a minigame's, the trade chain's, the hints he asks about an enemy,
/// and the shared talk sub-flows `FORCED` reaches through another entry.
pub const ASKED_FLOW: [&FlowName; 31] = [
    flow::ANIMAL_COW_LINK_HOUSE,
    flow::DIARY_HYLIA_DAMPE_ADULT,
    flow::DIARY_HYLIA_DAMPE_CHILD,
    flow::DISPLAY_SHOP,
    flow::GOSSIP_STONE,
    flow::MINI_GAME_FISHING,
    flow::MINI_GAME_HIT_TARGET,
    flow::MINI_GAME_SEQUENTIAL_CHOICE_TREASURE,
    flow::NAVI_ENEMY_HINT_BOSS,
    flow::NAVI_ENEMY_HINT_NORMAL_1,
    flow::NAVI_ENEMY_HINT_NORMAL_2,
    flow::NAVI_EVENT_COMMON,
    flow::NPC_BONOORU,
    flow::NPC_HYLIA_009_ADULT,
    flow::NPC_HYLIA_017_ADULT,
    flow::NPC_HYLIA_018_SHOP_ADULT,
    flow::NPC_HYLIA_018_SHOP_CHILD,
    flow::NPC_HYLIA_020_SHOP_ADULT,
    flow::NPC_HYLIA_020_SHOP_CHILD,
    flow::NPC_HYLIA_021_SHOP_CHILD,
    flow::NPC_HYLIA_030_CHILD,
    flow::NPC_HYLIA_RUNNING_MAN_ADULT,
    flow::NPC_KOKIRI_003_CHILD,
    flow::NPC_KOKIRI_006_CHILD,
    flow::NPC_KOKIRI_010_CHILD,
    flow::NPC_KOKIRI_011_CHILD,
    flow::NPC_KOKIRI_MIDO_ADULT,
    flow::NPC_KOKIRI_MIDO_CHILD,
    flow::NPC_ZORA_010_ADULT,
    flow::SUB_EVENT_GET_SWORD_BIG_GORON,
    flow::SUB_EVENT_MASK_SALESMAN,
];

/// Entry points of `flow` that reach a Navi talk in it.
pub fn nagging(flow: &Flowchart) -> Vec<String> {
    flow.entry_points
        .iter()
        .filter(|ep| {
            reached(flow, &[ep.name.as_str()])
                .unwrap_or_default()
                .into_iter()
                .any(|e| is_talk(flow, e))
        })
        .map(|ep| ep.name.clone())
        .collect()
}

/// Steps over every Navi talk the `FORCED` entries reach, and the camera
/// moves that frame them.
pub fn quiet(rewrites: &mut Rewrites) -> Result<()> {
    for (flow, entries) in FORCED {
        rewrites.edit(flow, |f| silence(f, entries))?;
    }
    Ok(())
}

fn silence(flow: &mut Flowchart, entries: &[&EntryName]) -> Result<()> {
    let others: Vec<&str> = flow
        .entry_points
        .iter()
        .map(|ep| ep.name.as_str())
        .filter(|n| !entries.iter().any(|e| *e == *n))
        .collect();
    let kept = reached(flow, &others)?;
    let talks: BTreeSet<u16> = reached(flow, entries)?
        .into_iter()
        .filter(|&e| is_talk(flow, e) || (is_framing(flow, e) && !kept.contains(&e)))
        .collect();
    // With none found she'd still talk.
    let talking = talks.iter().any(|&e| is_talk(flow, e));
    ensure!(talking, "{} has no Navi talk to quiet", flow.name);
    for &at in &talks {
        let to = past(flow, at, &talks)?;
        for link in flow.links_to(at) {
            match (link, to) {
                // Another talk, itself stepped over.
                (Link::Next(i), _) if talks.contains(&i) => {}
                (Link::Branch(..), None) => {
                    // A flow that ends only on its own talk has no quiet
                    // event to end on: take its own, or fade in and end.
                    let end =
                        flows::ending_or_new(flow).unwrap_or_else(|| flows::fade_in(flow, None));
                    flow.link(link, Some(end))?;
                }
                _ => flow.link(link, to)?,
            }
        }
    }
    // A Yes/No she asks went with her talk: take its first answer.
    for at in reached(flow, entries)? {
        if !kept.contains(&at) && asks(flow, at) {
            flow.settle(at, EventKind::YES)?;
        }
    }
    Ok(())
}

/// Whether `e` asks which answer Link chose in a talk.
fn asks(flow: &Flowchart, e: u16) -> bool {
    let EventKind::Switch { actor, query, .. } = &flow.events[e as usize].kind else {
        return false;
    };
    let query = &flow.actor_of(*actor).queries[*query as usize];
    [
        entry::EVENT_QUERY_TALK_CHOICE2,
        entry::EVENT_QUERY_TALK_CHOICE3,
        entry::EVENT_QUERY_TALK_CHOICE4,
    ]
    .iter()
    .any(|n| ***n == **query)
}

/// Every event `entries` can run, through calls into the flow's own
/// entries.
fn reached(flow: &Flowchart, entries: &[impl AsRef<str>]) -> Result<BTreeSet<u16>> {
    let runs = entries.iter().map(|e| flows::reachable(flow, e.as_ref()));
    Ok(runs
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect())
}

/// Whether `entry` is one of `talk`'s Navi entries (`talk` then `Navi`).
fn navis(entry: &str, talk: &str) -> bool {
    entry
        .strip_prefix(talk)
        .is_some_and(|rest| rest.starts_with("Navi"))
}

/// Navi saying something, flying in to say it, or the tutorial screen
/// after.
fn is_talk(flow: &Flowchart, e: u16) -> bool {
    match &flow.events[e as usize].kind {
        EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        } => {
            (flowchart == flow::NAVI_EVENT_COMMON && navis(entry_point, "EventTalk_"))
                || navis(entry_point, "InitTalk_")
                || entry_point == entry::INIT_TALK_NAVI_HELP
                || flowchart == flow::ACTION_GUIDE
        }
        EventKind::Action { actor, action, .. } => {
            let actor = flow.actor_of(*actor);
            actor.name == actor::NPC_NAVI
                && actor.actions[*action as usize].starts_with(entry::EVENT_TALK.get())
        }
        _ => false,
    }
}

/// A camera move that frames Navi's talk, short of the flow's end. Kept
/// where an entry left alone reaches it too.
fn is_framing(flow: &Flowchart, e: u16) -> bool {
    let EventKind::Action {
        actor,
        action,
        next: Some(_),
        ..
    } = &flow.events[e as usize].kind
    else {
        return false;
    };
    let actor = flow.actor_of(*actor);
    actor.name == actor::EVENT_CAMERA
        && actor.actions[*action as usize] == entry::EVENT_MOVE_TO_TARGET_POS_CAMERA
}

/// Where to go instead of talk `at`: its next event, past any further
/// talks. `None` is the end of the flow.
fn past(flow: &Flowchart, mut at: u16, talks: &BTreeSet<u16>) -> Result<Option<u16>> {
    for _ in 0..flow.events.len() {
        let next = flows::next_of(&flow.events[at as usize].kind)
            .with_context(|| format!("talk {at} has no next"))?;
        match next {
            Some(n) if talks.contains(&n) => at = n,
            _ => return Ok(next),
        }
    }
    bail!("talks loop back on themselves")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{FlagName, field, flag, flow, scene};
    use ounce_romfs::Romfs;

    fn quieted(romfs: &Romfs) -> Rewrites<'_> {
        let mut rewrites = Rewrites::new(romfs);
        quiet(&mut rewrites).unwrap();
        rewrites
    }

    fn parse(rewrites: &Rewrites, flow: &str) -> Flowchart {
        Flowchart::parse(&rewrites[&flows::rel(flow)])
            .unwrap()
            .unwrap()
    }

    fn talks(flow: &Flowchart, entries: &[impl AsRef<str>]) -> usize {
        let reached = reached(flow, entries).unwrap();
        reached.into_iter().filter(|&e| is_talk(flow, e)).count()
    }

    #[test]
    fn forced_entries_reach_no_navi_talk() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        for (name, entries) in FORCED {
            let before = flows::load(&romfs, name).unwrap().unwrap();
            assert!(talks(&before, entries) > 0, "{name} had nothing to quiet");
            assert_eq!(talks(&parse(&rewrites, name), entries), 0, "{name}");
        }
    }

    /// A Yes/No Navi asks is stepped over with her talk, so nothing may ask
    /// for its answer after (the training ground's exit).
    #[test]
    fn forced_entries_ask_no_choice() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        for (name, entries) in FORCED {
            let flow = parse(&rewrites, name);
            let asked: Vec<u16> = reached(&flow, entries)
                .unwrap()
                .into_iter()
                .filter(|&e| asks(&flow, e))
                .collect();
            assert!(asked.is_empty(), "{name} asks at {asked:?}");
        }
    }

    #[test]
    fn a_flow_with_no_talk_left_to_quiet_is_refused() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        for (name, entries) in FORCED {
            let err = silence(&mut parse(&rewrites, name), entries).unwrap_err();
            assert!(err.to_string().contains("no Navi talk"), "{name}: {err}");
        }
    }

    /// The skips rewrite these flows first, and leave each a talk.
    #[test]
    fn every_forced_flow_still_talks_after_the_skips() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flows = crate::events::Flows::shared(&romfs).unwrap();
        let skips = crate::settings::Skips::every();
        let (mut rewrites, _) = crate::cutscenes::skip(&romfs, &flows, &skips).unwrap();
        quiet(&mut rewrites).unwrap();
    }

    #[test]
    fn kept_entries_still_talk() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        let door = parse(&rewrites, flow::DOOR_OF_TIME);
        assert!(talks(&door, &[flow::CHECK_SPIRIT_STONE_BASE]) > 0);
        assert!(!rewrites.contains_key(&flows::rel(flow::FIELD_PLANT_MAGIC_BEAN)));
        let soil = flows::load(&romfs, flow::FIELD_PLANT_MAGIC_BEAN)
            .unwrap()
            .unwrap();
        assert!(talks(&soil, &[entry::CHECK_SOIL]) > 0);
    }

    #[test]
    fn the_deku_tree_arrival_keeps_the_camera_still() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        let flow = parse(&rewrites, flow::NAVI_HINT);
        let reached = reached(&flow, &[entry::HINT_DUNGEON_TUTORIAL_EVENT]).unwrap();
        assert!(!reached.into_iter().any(|e| is_framing(&flow, e)));
    }

    #[test]
    fn every_forced_entry_exists() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (name, entries) in FORCED {
            let flow = flows::load(&romfs, name).unwrap().unwrap();
            for e in entries {
                assert!(flow.entry(e).is_some(), "{name}::{e}");
            }
        }
    }

    #[test]
    fn the_lost_woods_arrival_keeps_its_flags() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        const FLAG: &FlagName =
            flag::HAVE_TALKED_SPECIAL_DM_SY_BANC_CHANGE_ARRIVE_GET_STONE_OF_FIRE_ARRIVE_FROM_KOKIRI_EVENT312;
        let flow = parse(&rewrites, scene::SY_BANC_CHANGE_ARRIVE);
        let sets = reached(&flow, &[flow::GET_STONE_OF_FIRE_ARRIVE_FROM_KOKIRI])
            .unwrap()
            .into_iter()
            .any(|e| match &flow.events[e as usize].kind {
                EventKind::Action { params, .. } => params.iter().any(|(k, v)| {
                    k == field::GAME_DATA_NAME && v.as_str().is_some_and(|v| v == FLAG)
                }),
                _ => false,
            });
        assert!(sets);
    }
}
