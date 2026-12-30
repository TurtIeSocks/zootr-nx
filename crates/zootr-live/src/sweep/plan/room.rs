//! What a room needs set before its spot can be reached: water drained or
//! lowered, a note read beside a chest, a scene that would stop Link heard.

use std::sync::LazyLock;

use zootr_game::flags::played_flag;
use zootr_game::known::{ActorName, FlagName, FlowName, MapName, actor, flag, flow, map, scene};

/// A map with water that play drains before its low spots can be
/// reached, and the event that drains it: the Well's first room stays
/// underwater until Zelda's Lullaby is played at its Triforce point. Its
/// flags set alone leave the water up, the event lowers it.
const DRAINS: [(&MapName, &FlowName); 1] = [(
    map::BOTTOM_OF_THE_WELL,
    flow::BOTTOM_OF_THE_WELL_LEVEL_ROOM01_WATER_LEVEL_DOWN,
)];

/// The event that drains `map`'s water, if play drains any.
pub(super) fn drain(map: &MapName) -> Option<String> {
    let mut of = DRAINS.iter().filter(|(m, _)| *m == map);
    of.next().map(|(_, event)| event.to_string())
}

/// Maps whose water level play changes, and the level that has their low
/// rooms dry. A new file starts the Water Temple at 2, its lower rooms
/// flooded and their chests under the surface. At 0, as Zelda's Lullaby at
/// the Map Room's tablet (room 17, Stone Tablet A 01) leaves it, they're
/// dry (Mac, 2026-11-14); the lowest tablet by height, A 03 in room 1,
/// sets the middle level, 1. Each tablet sets a Bool a level too, and the
/// room behind the bow's target reads the high one: left on, its chest stays
/// sunk at level 0 (Mac, 2026-12-30). The map reads the level as it loads, so it's held like a flag. The Forest
/// Temple's well stays full, its chest under the surface, until its switch
/// clears the room: the water plane's own Bool alone left Link swimming
/// over the chest (0 of 52 sweeps), and with the room's cleared flag too
/// he stood beside it and opened it (Mac, 2026-11-17). Morpha's pool stays over the boss heart until her defeat
/// sets its Bool: the quest step alone left the heart 5 m under water
/// (0 of 36 sweeps, Mac 2026-11-16).
static WATER: LazyLock<[(&MapName, String); 6]> = LazyLock::new(|| {
    [
        (
            map::WATER_TEMPLE,
            format!("{}=0", flag::WATER_TEMPLE_ROOM00_WATER_LEVEL),
        ),
        (
            map::WATER_TEMPLE,
            flag::WATER_TEMPLE_WATER_LEVEL_CHANGE01.to_string(),
        ),
        (
            map::WATER_TEMPLE,
            format!("{}=false", flag::WATER_TEMPLE_WATER_LEVEL_CHANGE03),
        ),
        (map::WATER_TEMPLE, flag::MORPHA_DELETE_WATER.to_string()),
        (
            map::FOREST_TEMPLE,
            flag::FOREST_TEMPLE_ROOM07_CHANGE_WATER_LEVEL_ACTOR.to_string(),
        ),
        (
            map::FOREST_TEMPLE,
            flag::FOREST_TEMPLE_ROOM07_CLEARD.to_string(),
        ),
    ]
});

/// The water level `map` is planned at, if play changes it.
pub(super) fn water(map: &MapName) -> Vec<String> {
    let of = WATER.iter().filter(|(m, _)| *m == map);
    of.map(|(_, level)| level.to_string()).collect()
}

/// Chests whose own flow gives the item only once a note beside them is
/// read, by holder, with the flag the note sets. Unread, the Hyrule Field
/// note chest (the field's eleventh note chest) opens empty and Navi talks.
/// It gives only to a child, and its child map is planned first.
const NOTED: [(&ActorName, &FlagName); 1] = [(
    actor::OBJ_T_BOX_A_01_MEMO11,
    flag::HAVE_READ_HRL_FIELD_NOTE11,
)];

/// The flags a chest's note must have set before it gives its item.
pub(super) fn noted(holder: &str) -> Vec<String> {
    let of = NOTED.iter().filter(|(h, _)| *h == holder);
    of.map(|(_, flag)| flag.to_string()).collect()
}

/// Scenes that start as Link nears another holder, by the map they do it
/// in. Sheik teaches the Requiem to a child by the soil at the Colossus, and
/// his talk stopped the sweep before it took what the soil's Gold Skulltula
/// left (other machine, 2026-12-30).
const HEARD: [(&MapName, &FlowName); 1] = [(map::DESERT_COLOSSUS_CHILD, scene::MELODY_GET_SPILIT)];

/// The flags that keep `map`'s scenes from starting beside a holder.
pub(super) fn heard(map: &MapName) -> Vec<String> {
    let of = HEARD.iter().filter(|(m, _)| *m == map);
    of.map(|(_, scene)| played_flag(scene)).collect()
}

/// What lets `event` start again after [`heard`] kept it from starting.
pub(super) fn unheard(event: &str) -> Vec<String> {
    let of = HEARD.iter().filter(|(_, scene)| **scene == event);
    of.map(|(_, scene)| format!("{}=false", played_flag(scene)))
        .collect()
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::super::tests::{chest, gift, held, planned};
    use super::super::{Planner, Trigger};
    use super::*;
    use zootr_game::known::{area, map};

    #[test]
    fn a_chest_in_the_well_is_planned_with_its_water_drained() {
        // The Well's Lower Blue Rupee 1, underwater until the lullaby.
        let lower = chest(Check::BotWB1UnderwaterRightChest, area::BOTTOM_OF_THE_WELL);
        let Some([p]) = planned([lower]) else { return };
        let Trigger::Open { first, .. } = &p.trigger else {
            panic!("{:?}", p.trigger);
        };
        let drain = flow::BOTTOM_OF_THE_WELL_LEVEL_ROOM01_WATER_LEVEL_DOWN;
        assert_eq!(first.as_deref(), Some(drain.get()));
    }

    #[test]
    fn the_field_note_chest_is_opened_by_a_child_with_its_note_read() {
        let holder = actor::OBJ_T_BOX_A_01_MEMO11;
        let note = held(Check::HFFairyNoteChest, holder, area::HYRULE_FIELD);
        let Some([p]) = planned([note]) else { return };
        let Trigger::Open { ready, map, .. } = &p.trigger else {
            panic!("{:?}", p.trigger);
        };
        assert_eq!(ready, &[flag::HAVE_READ_HRL_FIELD_NOTE11]);
        assert_eq!(map, map::HYRULE_FIELD_CHILD);
    }

    #[test]
    fn a_holder_by_sheiks_lesson_is_planned_with_it_heard_and_he_without() {
        let soil = held(
            Check::ColossusGSBeanPatch,
            actor::ENEMY_SKULLTULA_GOLD,
            area::DESERT_COLOSSUS,
        );
        let sheik = gift("Sheik at the Colossus");
        let Some([soil, sheik]) = planned([soil, sheik]) else {
            return;
        };
        let heard = played_flag(scene::MELODY_GET_SPILIT);
        let ready = soil.trigger.ready();
        assert!(ready.contains(&heard), "{ready:?}");
        assert_eq!(sheik.trigger.ready(), [format!("{heard}=false")]);
    }

    #[test]
    fn a_water_temple_chest_is_planned_at_low_water_with_its_gate() {
        needs_names!();
        assert_eq!(
            water(map::WATER_TEMPLE),
            [
                format!("{}=0", flag::WATER_TEMPLE_ROOM00_WATER_LEVEL),
                flag::WATER_TEMPLE_WATER_LEVEL_CHANGE01.to_string(),
                format!("{}=false", flag::WATER_TEMPLE_WATER_LEVEL_CHANGE03),
                flag::MORPHA_DELETE_WATER.to_string()
            ]
        );
        assert!(water(map::BOTTOM_OF_THE_WELL).is_empty());
        assert_eq!(
            water(map::FOREST_TEMPLE),
            [
                flag::FOREST_TEMPLE_ROOM07_CHANGE_WATER_LEVEL_ACTOR.to_string(),
                flag::FOREST_TEMPLE_ROOM07_CLEARD.to_string()
            ]
        );
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut planner = Planner::new(&romfs);
        let (ready, ..) = planner
            .appear(Check::WaterTemple1FTorchesChest.hash())
            .unwrap();
        assert_eq!(ready, [flag::WATER_TEMPLE_ROOM18_TRESURE]);
    }
}
