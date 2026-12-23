//! The GameData values and quests the dev panel offers by a plain name, so
//! nobody has to remember the game's.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use zootr_game::gamedata::GameData;
use zootr_game::known::{Name, entry, field, flag, flow, hash};

/// What the Values tab's Common menus offer.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Common {
    /// GameData values.
    pub values: Vec<CommonGroup>,
    /// Quests, each moved by step.
    pub quests: Vec<CommonGroup>,
}

/// A menu's names under one heading.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CommonGroup {
    pub title: &'static str,
    pub names: Vec<CommonName>,
}

/// One of the game's names, and what the menu calls it.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CommonName {
    pub label: &'static str,
    pub name: String,
}

/// Each heading, and the names under it.
type Table = &'static [(&'static str, &'static [(&'static str, &'static Name)])];

const VALUES: Table = &[
    (
        "Link",
        &[
            ("Rupees", flag::PLAYER_STATUS_CURRENT_RUPEE.name()),
            (
                "Max Hearts (4 = One Heart)",
                flag::PLAYER_STATUS_MAX_LIFE.name(),
            ),
            ("Max Magic", flag::PLAYER_STATUS_MP_MAX.name()),
        ],
    ),
    (
        "World",
        &[
            (
                "Mido Blocking",
                flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_CHILD_BLOCKER.name(),
            ),
            (
                "Kakariko Gate Open",
                flag::NPC_HYLIA_SOLDIER_003_GATE_OPEN.name(),
            ),
            ("Jabu-Jabu's Mouth Open", flag::JAB_JAB_OPENED_MOUTH.name()),
            (
                "Door of Time Open",
                flag::MARKET_CHILD_TIME_TEMPLE_DOOR_OPENED.name(),
            ),
            (
                "Water Temple Water Level",
                flag::WATER_TEMPLE_ROOM00_WATER_LEVEL.name(),
            ),
            (
                "Rainbow Bridge Up",
                flag::HAVE_PLAYED_EVENT_GANON_CASTLE_ADULT_FIELD_RAINBOW.name(),
            ),
            (
                "Ganon's Trials Cleared",
                flag::INSIDE_GANON_CASTLE_IS_ALL_BARRIER_CLEAR.name(),
            ),
        ],
    ),
];

/// Every quest the game has.
const QUESTS: Table = &[
    (
        "Main",
        &[
            ("Great Deku Tree", flow::MEET_DEKU_TREE.name()),
            ("Hyrule Castle", flow::GOTO_HYRULE_CASTLE.name()),
            ("Kokiri's Emerald", flow::GET_STONE_OF_FOREST.name()),
            ("Goron's Ruby", flow::GET_STONE_OF_FIRE.name()),
            ("Zora's Sapphire", flow::GET_STONE_OF_WATER.name()),
            ("Door of Time", flow::DOOR_OF_TIME.name()),
            ("Sage of Light", field::SAGE_OF_LIGHT),
            ("Sage of Forest", flow::SAGE_OF_FOREST.name()),
            ("Sage of Fire", flow::SAGE_OF_FIRE.name()),
            ("Sage of Water", flow::SAGE_OF_WATER.name()),
            ("Sage of Shadow", flow::SAGE_OF_SHADOW.name()),
            ("Sage of Spirit", flow::SAGE_OF_SPIRIT.name()),
            ("All Sages", flow::ALL_SAGE.name()),
            ("Defeat Ganon", flow::DEFEAT_GANON.name()),
            (
                "Ganon's Castle Escape",
                flow::ESCAPE_FROM_CRUMBLING_GANON_CASTLE.name(),
            ),
        ],
    ),
    (
        "Side",
        &[
            (
                "Biggoron's Sword",
                flow::SUB_EVENT_GET_SWORD_BIG_GORON.name(),
            ),
            ("Boss Battles", flow::SUB_EVENT_ALL_BOSS_BATTLE.name()),
            ("Bottle Tutorial", field::MARKET_ITEM_BOTTLE_TUTORIAL_EVENT),
            ("Epona", flow::GET_EPONA.name()),
            ("Fire Arrows", flow::SUB_EVENT_GET_FIRE_ARROW.name()),
            ("Gold Skulltulas", flow::GATHERING_TOKEN_GOLD.name()),
            ("Great Fairies", flow::MEET_GREAT_FAIRY.name()),
            ("Ice Arrows", flow::SUB_EVENT_GET_ICE_ARROW.name()),
            ("Lens of Truth", flow::SUB_EVENT_GET_GLASS_TRUTH.name()),
            ("Mask Salesman", flow::SUB_EVENT_MASK_SALESMAN.name()),
            ("Poe Collector", field::SUB_EVENT_GHOST_SHOP),
            ("Richard the Dog", flow::SUB_EVENT_FIND_RICHARD.name()),
            ("Running Man", field::SUB_EVENT_RUNNING_RACE),
            ("Scarecrow", field::SUB_EVENT_GET_SCARECROW),
            ("Song of Storms", field::SUB_EVENT_GET_STORM_SONG),
            ("Sun's Song", field::SUB_EVENT_GET_MELODY_SUN),
        ],
    ),
    (
        "Minigames",
        &[
            ("Anju's Cuccos", flow::MINIGAME_CATCH_CUCCO.name()),
            ("Bombchu Bowling", flow::MINI_GAME_BOMBCHU_BOWLING.name()),
            ("Dampé's Digging", entry::MINI_GAME_DIGGING_HOLE.name()),
            ("Dampé's Race", flow::MINI_GAME_DAMPE_RACE.name()),
            ("Fishing", flow::MINI_GAME_FISHING.name()),
            ("Frogs", flow::MINI_GAME_FROG_TENORS.name()),
            ("Horseback Archery", flow::MINIGAME_HORSEBACK_ARCHERY.name()),
            ("Ingo's Race", field::MINI_GAME_GAMBLE_RACE),
            ("Malon's Race", flow::MINI_GAME_HORSE_RACE.name()),
            ("Shooting Gallery", flow::MINI_GAME_HIT_TARGET.name()),
            ("Skull Kids' Song", field::MINIGAME_SKULL_KID_SESSION),
            ("Talon's Cuccos", flow::MINIGAME_FIND_OUT_CUCCO.name()),
            (
                "Treasure Chest Game",
                flow::MINI_GAME_SEQUENTIAL_CHOICE_TREASURE.name(),
            ),
            ("Zora Diving", flow::MINI_GAME_DIVING.name()),
        ],
    ),
];

/// `table` with each name as `held` spells it. One that isn't held is left
/// out: the dump spells some values only in parts, so a [`Name`] can't read
/// them back.
fn read<'a>(table: Table, held: impl Iterator<Item = &'a str>) -> Vec<CommonGroup> {
    let held: HashMap<u64, &str> = held.map(|n| (hash(n), n)).collect();
    (table.iter())
        .map(|&(title, names)| CommonGroup {
            title,
            names: (names.iter())
                .filter_map(|&(label, name)| {
                    let name = (*held.get(&name.0)?).into();
                    Some(CommonName { label, name })
                })
                .collect(),
        })
        .collect()
}

/// What each Common menu offers, of the values in `gd` and of `quests`.
pub fn common(gd: &GameData, quests: &BTreeMap<String, Vec<String>>) -> Common {
    Common {
        values: read(VALUES, gd.names()),
        quests: read(QUESTS, quests.keys().map(String::as_str)),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use zootr_game::game::dev_dump;
    use zootr_ids::steps;

    #[test]
    fn every_common_value_is_one_the_game_holds() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::named(&romfs).unwrap();
        let listed = common(&gd, &BTreeMap::new()).values;
        for ((title, names), group) in VALUES.iter().zip(listed) {
            let want: Vec<_> = names.iter().map(|(label, _)| *label).collect();
            let got: Vec<_> = group.names.iter().map(|n| n.label).collect();
            assert_eq!(got, want, "{title}");
        }
    }

    #[test]
    fn every_quest_the_game_has_is_listed() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::named(&romfs).unwrap();
        let quests = steps::quests(&gd);
        let listed = common(&gd, &quests).quests;
        let listed: BTreeSet<_> = (listed.iter().flat_map(|g| &g.names))
            .map(|n| &n.name)
            .collect();
        assert_eq!(listed, quests.keys().collect());
    }
}
