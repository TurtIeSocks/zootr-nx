//! Where each gift is given: the placement of who gives it.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::Fields;
use ounce_romfs::Romfs;

use crate::checks::{DYNAMIC, GYAML, actors, banc_area, bancs, hash_of, str_field};
use crate::gifts::GIFTS;
use crate::known::{AreaName, FlowName, Name, actor, field, flow, scene};
use crate::opening;
use crate::per_dump::PerDump;

/// Givers no name leads to, by the gift's flow: what marks where it's
/// given, an actor, a spot or the event a placement starts.
const MARKED: &[(&FlowName, &[&Name])] = &[
    (
        scene::KOKIRI_0155,
        &[flow::KOKIRI_FOREST_ARRIVE_LOST_WOOD.name()],
    ),
    (
        scene::MELODY_GET_TIME,
        &[flow::HYRULE_FIELD_DOOR_OF_TIME_GET_OCARINA_OF_TIME.name()],
    ),
    (
        scene::LOST_WOOD_0040,
        &[flow::LOST_WOOD_HIT_TARGET_OF_DEKU_SCRUB_CLEAR_DEMO.name()],
    ),
    (
        flow::LOST_WOOD_SCRUB_FOREST_STAGE_ELDER_SKULL_MASK_FIRST,
        &[actor::ENEMY_SCRUB_FOREST_STAGE_ELDER.name()],
    ),
    (
        flow::LOST_WOOD_SCRUB_FOREST_STAGE_ELDER_TRUE_MASK_FIRST,
        &[actor::ENEMY_SCRUB_FOREST_STAGE_ELDER.name()],
    ),
    (
        flow::MINI_GAME_FROG_TENORS,
        &[actor::OCARINA_POINT_MINI_GAME_FROG_TENORS.name()],
    ),
    // Richard's owner stands by the fountain by day; Link hands him back
    // south of it, at the hexagonal tower.
    (
        flow::SUB_EVENT_FIND_RICHARD,
        &[field::SUB_EVENT_FIND_RICHARD_LINK_STAY],
    ),
    (
        flow::MINIGAME_CATCH_CUCCO,
        &[actor::NPC_HYLIA_049_CHILD.name()],
    ),
    (
        flow::MINIGAME_FIND_OUT_CUCCO,
        &[actor::NPC_HYLIA_TALON_CHILD.name()],
    ),
    // Each Great Fairy rises where Link plays to her.
    (
        scene::FAIRY_FOUNTAIN_POWER,
        &[actor::OBJ_TRI_FORCE_POINT_A_01.name()],
    ),
    (
        scene::FAIRY_FOUNTAIN_DIN,
        &[actor::OBJ_TRI_FORCE_POINT_A_02.name()],
    ),
    (
        scene::FAIRY_FOUNTAIN_FRORE,
        &[actor::OBJ_TRI_FORCE_POINT_A_03.name()],
    ),
    (
        scene::FAIRY_FOUNTAIN_WISDOM,
        &[actor::OBJ_TRI_FORCE_POINT_A_04.name()],
    ),
    (
        scene::FAIRY_FOUNTAIN_NAYRU,
        &[actor::OBJ_TRI_FORCE_POINT_A_05.name()],
    ),
    (
        scene::FAIRY_FOUNTAIN_COURAGE,
        &[actor::OBJ_TRI_FORCE_POINT_A_06.name()],
    ),
    (scene::GORON_0030, &[actor::NPC_GORON_DARUNIA_CHILD.name()]),
    (
        flow::SAGE_OF_FIRE,
        &[actor::NPC_GORON_DARUNIA_JR_ADULT.name()],
    ),
    (
        flow::SAGE_OF_WATER,
        &[actor::NPC_ZORA_KING_ZORA_ADULT.name()],
    ),
    (
        scene::KOKIRI_0130,
        &[actor::ENEMY_DUNGEON_BOSS_GOHMA.name()],
    ),
    (
        scene::DEATH_MT_TRAIL_0025,
        &[actor::ENEMY_DUNGEON_BOSS_DODONGO.name()],
    ),
    (
        scene::ZORA_FOUNTAIN_0030,
        &[actor::ENEMY_DUNGEON_BOSS_BARINADE.name()],
    ),
    (
        scene::AWAKE_FOREST_GET,
        &[actor::ENEMY_DUNGEON_BOSS_PHANTOM_GANON.name()],
    ),
    (
        scene::AWAKE_FIRE_GET,
        &[actor::ENEMY_DUNGEON_BOSS_VOLVAGIA.name()],
    ),
    (
        scene::AWAKE_WATER_GET,
        &[actor::ENEMY_DUNGEON_BOSS_MORPHA.name()],
    ),
    (
        scene::AWAKE_SHADOW_GET,
        &[actor::ENEMY_DUNGEON_BOSS_BONGO_BONGO.name()],
    ),
    (
        scene::AWAKE_SPIRIT_GET,
        &[actor::ENEMY_DUNGEON_BOSS_TWINROVA.name()],
    ),
    // Rauru's medallion waits behind the Master Sword.
    (
        scene::SAGE_ROOM_0005,
        &[actor::OBJ_TIME_TEMPLE_MASTER_SWORD_A_01.name()],
    ),
    (flow::GATHERING_TOKEN_GOLD, &[actor::NPC_SKULL_DAD.name()]),
    (
        scene::HRL_CASTLE_0050,
        &[actor::NPC_HYLIA_ZELDA_CHILD.name()],
    ),
    (
        flow::GOTO_HYRULE_CASTLE,
        &[actor::NPC_HYLIA_MALON_CHILD.name()],
    ),
    (
        scene::TIME_TEMPLE_0130,
        &[flow::MARKET_ADULT_FIELD_GET_ARROW_LIGHT.name()],
    ),
    (scene::GERUDO_0025, &[actor::NPC_GERUDO_006.name()]),
    (
        flow::MINI_GAME_FISHING,
        &[
            actor::NPC_HYLIA_FISHMAN_001_CHILD.name(),
            actor::NPC_HYLIA_FISHMAN_001_ADULT.name(),
        ],
    ),
    // The Fisherman's Hat is an adult's check.
    (
        flow::MINI_GAME_FISHING_SUB,
        &[actor::NPC_HYLIA_FISHMAN_001_ADULT.name()],
    ),
    (
        flow::MINIGAME_HORSEBACK_ARCHERY,
        &[actor::NPC_GERUDO_008.name()],
    ),
    (flow::MINI_GAME_DIVING, &[actor::MINI_GAME_SUPPORTER.name()]),
    (
        flow::MINI_GAME_BOMBCHU_BOWLING,
        &[actor::NPC_HYLIA_067_SHOP_CHILD.name()],
    ),
    (
        scene::DEATH_MT_TRAIL_0050,
        &[actor::NPC_GORON_BIGGORON_ADULT.name()],
    ),
    (
        flow::MINI_GAME_HIT_TARGET,
        &[actor::MINI_GAME_HIT_TARGET_MANAGER.name()],
    ),
    (
        scene::MELODY_GET_ZELDA,
        &[actor::NPC_HYLIA_IMPA_CHILD.name()],
    ),
    (
        scene::MELODY_GET_EPONA,
        &[actor::NPC_HYLIA_MALON_CHILD.name()],
    ),
    (
        scene::MELODY_GET_SARIA,
        &[actor::NPC_KOKIRI_SARIA_CHILD_SACRED_FOREST_MEADOW.name()],
    ),
    (
        scene::MELODY_GET_FOREST,
        &[flow::FOREST_TEMPLE_SAGE_OF_FOREST_MELODY_GET.name()],
    ),
    (
        scene::MELODY_GET_FIRE,
        &[flow::SAGE_OF_FIRE_MELODY_GET_FIRE.name()],
    ),
    (
        scene::MELODY_GET_WATER,
        &[flow::SAGE_OF_WATER_MELODY_GET_WATER.name()],
    ),
    (scene::MELODY_GET_SHADOW, &[field::KAKARIKO_WELL_SIDE]),
    (
        scene::MELODY_GET_SHINE,
        &[flow::MARKET_ADULT_FIELD_GET_LIGHT_PRELUDE.name()],
    ),
    // The Royal Family's Tomb opens where Link plays at its Triforce.
    (
        scene::MELODY_GET_SUN_03,
        &[actor::OBJ_TRI_FORCE_POINT_A_11.name()],
    ),
    // Link's Pocket is given as he wakes, by his own bed.
    (opening::OPENING, &[actor::OBJ_KOKIRI_BED_A_01.name()]),
];

/// Each gift's givers, by gift hash: in the gift's area, the placements
/// [`MARKED`] names for its flow, else those of the actor its flow is named
/// for, else of the requests that start it, else the same for the flow that
/// calls it. Read once a dump.
pub fn givers(romfs: &Romfs) -> Result<HashMap<u64, Vec<u64>>> {
    static KEPT: PerDump<HashMap<u64, Vec<u64>>> = PerDump::new();
    KEPT.get(romfs, || read(romfs))
}

/// [`givers`], read anew.
fn read(romfs: &Romfs) -> Result<HashMap<u64, Vec<u64>>> {
    // Every placement by its area and each name it goes by: its actor's,
    // its spot's, and the event it starts or gives.
    let mut named: HashMap<(AreaName, String), Vec<u64>> = HashMap::new();
    for (rel, doc) in bancs(romfs)? {
        let Some(area) = banc_area(&rel).map(AreaName::of) else {
            continue;
        };
        for a in actors(&doc?.root)? {
            let Some(hash) = hash_of(a) else {
                continue;
            };
            let dynamic = a.look(DYNAMIC);
            let events = [field::REQUEST_EVENT_NAME, field::GET_EVENT_NAME]
                .map(|f| dynamic.and_then(|d| str_field(d, f)));
            let names = [str_field(a, GYAML), str_field(a, crate::placed::LABEL)];
            for name in names.into_iter().chain(events).flatten() {
                let hashes = named.entry((area, name.to_owned())).or_default();
                if !hashes.contains(&hash) {
                    hashes.push(hash);
                }
            }
        }
    }
    Ok((GIFTS.iter())
        .filter_map(|g| {
            let at = |name: &str| named.get(&(*g.area, name.to_owned()));
            let marked = (MARKED.iter())
                .find(|(f, _)| *f == g.flow)
                .map(|(_, marks)| {
                    marks
                        .iter()
                        .filter_map(|m| at(m.get()))
                        .flatten()
                        .copied()
                        .collect::<Vec<_>>()
                });
            let hashes = match marked {
                Some(m) => m,
                None => at(g.flow.get()).or_else(|| at(g.caller()?))?.clone(),
            };
            (!hashes.is_empty()).then(|| (g.hash(), hashes))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use oot_api::{Check, Placement};

    use super::*;

    #[test]
    fn every_gift_has_a_giver() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let givers = givers(&romfs).unwrap();
        let missing: Vec<_> = (GIFTS.iter())
            .filter(|g| !givers.contains_key(&g.hash()))
            .map(|g| format!("{} {} {}", g.area.get(), g.flow.get(), g.giver))
            .collect();
        assert!(
            missing.is_empty(),
            "{} missing:\n{}",
            missing.len(),
            missing.join("\n")
        );
    }

    /// The Lost Dog's owner takes Richard back south of the fountain,
    /// where the event stands Link, not at her own spot by the fountain.
    #[test]
    fn the_lost_dog_is_given_where_link_hands_richard_back() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let givers = givers(&romfs).unwrap();
        assert_eq!(
            givers[&Check::MarketLostDog.hash()],
            vec![Placement::MarketLostDogHandoverSpot.hash()]
        );
    }
}
