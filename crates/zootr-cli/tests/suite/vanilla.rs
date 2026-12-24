//! What a seed leaves as the game has it while its setting is off, and what
//! the comforts add.

use std::collections::{HashMap, HashSet};

use ounce_formats::{Byml, BymlDoc, Flowchart};
use ounce_romfs::pack_file;
use zootr_content::{menu_slots, znx_menu};
use zootr_edits::{drops, retry};
use zootr_game::checks;
use zootr_game::game::POUCH_TABLE;
use zootr_game::known::{ActorName, actor};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::progressive::{self, Lines};
use zootr_ids::{keys, steps};

use crate::written::{self, Mod, placed};

/// The game's own events a seed edits with every setting off, by flow and
/// event: each only does something of the randomizer's own, out of sight.
const UNSEEN: [(&ActorName, &str); 1] = [
    // The scarecrow's song question also sets its gift's flag.
    (actor::NPC_BONOORU, "Event159"),
];

/// With every setting off a seed plays as the game does: no map or logic
/// graph differs, the new file starts with the game's own values, and the
/// game's events run as they were, [`UNSEEN`] aside. A seed may add values,
/// events and entries, which nothing of the game's asks for.
#[test]
fn every_setting_off_leaves_the_games_own_world_flags_and_flows() {
    let Some(off) = written::off() else {
        return;
    };
    assert!(!off.new_game.randomized);
    let mut seen = HashSet::new();
    for rel in off.paths() {
        assert!(
            !rel.starts_with("Banc/") && !rel.starts_with("Logic/"),
            "{rel} is written"
        );
        let Ok(was) = off.romfs.read(rel) else {
            continue;
        };
        if rel.starts_with("GameData/") {
            keeps_every_value(&was, &off.read(rel));
        } else if rel.starts_with("Event/EventFlow/") {
            seen.extend(edited_events(&was, &off.read(rel)));
        }
    }
    let unseen = UNSEEN.map(|(flow, event)| (flow.to_string(), event.to_owned()));
    assert_eq!(seen, HashSet::from(unseen));
}

/// Fails unless `ours` holds each value of `was` as it starts there. A
/// Struct may gain members.
fn keeps_every_value(was: &[u8], ours: &[u8]) {
    let values = |data: &[u8]| -> HashMap<(String, u64), Byml> {
        let root = BymlDoc::parse(data).unwrap().root;
        let lists = root.as_map().unwrap()["Data"].as_map().unwrap();
        let of = |(kind, list): (&_, &Byml)| {
            let kind = format!("{kind}");
            let each = list.as_array().unwrap().iter();
            each.map(move |v| ((kind.clone(), hash(v)), v.clone()))
                .collect::<Vec<_>>()
        };
        lists.iter().flat_map(of).collect()
    };
    let ours = values(ours);
    for (key, was) in values(was) {
        let now = ours.get(&key).unwrap_or_else(|| panic!("{key:?} is gone"));
        if key.0 != "Struct" {
            assert_eq!(now, &was, "{key:?}");
            continue;
        }
        let members = |v: &Byml| {
            let members = v.as_map().unwrap()["DefaultValue"].as_array();
            members.unwrap().to_vec()
        };
        let now = members(now);
        for member in members(&was) {
            assert!(now.contains(&member), "{key:?} lost {member:?}");
        }
    }
}

fn hash(value: &Byml) -> u64 {
    match value.as_map().unwrap()["Hash"] {
        Byml::U32(h) => h.into(),
        Byml::U64(h) => h,
        ref other => panic!("{other:?}"),
    }
}

/// The flow and name of each event of `was` that `ours` changes. Fails when
/// an entry of the game's starts elsewhere.
fn edited_events(was: &[u8], ours: &[u8]) -> Vec<(String, String)> {
    let parse = |data: &[u8]| Flowchart::parse(data).unwrap().unwrap();
    let (was, ours) = (parse(was), parse(ours));
    for entry in &was.entry_points {
        let now = ours.entry(&entry.name);
        assert_eq!(now.map(|e| e.main), Some(entry.main), "{}", entry.name);
    }
    (was.events.iter().zip(&ours.events))
        .filter(|(was, now)| was != now)
        .map(|(e, _)| (was.name.clone(), e.name.clone()))
        .collect()
}

#[test]
fn each_comfort_writes_its_part_and_none_is_vanilla() {
    let (Some(comforts), Some(off)) = (written::comforts(), written::off()) else {
        return;
    };
    let wrote = |seed: &Mod| {
        let rows = |data: &[u8]| menu_slots::rows(&BymlDoc::parse(data).unwrap().root);
        let game = rows(&seed.romfs.read(POUCH_TABLE).unwrap());
        [
            ("a retry", seed.wrote(&retry::path())),
            (
                "a key in its color",
                seed.wrote(&pack_file(&keys::chest_key(Dungeon::BottomOfTheWell))),
            ),
            (
                "a thief's key in its color",
                seed.wrote(&pack_file(&format!("{}01", keys::FORTRESS_KEY))),
            ),
            // Roc's Feather adds a row of its own.
            ("a row an item", rows(&seed.read(POUCH_TABLE)) > game + 1),
            ("the menu's tab", seed.wrote(&znx_menu::path())),
            (
                "the way back to the start",
                (seed.flow(steps::BANC))
                    .entry(&steps::arg(zootr_hook::RETURN_EVENT))
                    .is_some(),
            ),
            ("Bombchu drops", seed.wrote(drops::GLOBALS)),
        ]
    };
    for (part, there) in wrote(comforts) {
        assert!(there, "{part}");
    }
    for (part, there) in wrote(off) {
        assert!(!there, "{part} with nothing on");
    }
}

/// A chest holding a line's level gives the next one Link lacks, so it names
/// the line's first and swaps for nothing.
#[test]
fn line_chests_hold_their_first_level_and_no_swap() {
    let Some(comforts) = written::comforts() else {
        return;
    };
    // An unshuffled first level (the Power Bracelet) is held from the start,
    // so the next level opens the line.
    let lines = Lines::of(&comforts.new_game);
    let mut moved = 0;
    let chests = checks::scan(&comforts.romfs).unwrap();
    for chest in chests
        .iter()
        .filter(|c| progressive::line(&c.item).is_some())
    {
        let doc = comforts.byml(&chest.file);
        let dynamic = &placed(&doc, chest.hash).as_map().unwrap()[checks::DYNAMIC];
        let fields = [checks::DROP_ACTOR, checks::CHECK_ACTOR, checks::SUBSTITUTE];
        let [drop, check, substitute] = fields.map(|k| checks::str_field(dynamic, k));
        assert_eq!((check, substitute), (None, None), "{}", chest.file);
        // Unshuffleable chests keep the level they name.
        let level = drop.unwrap();
        assert!(level == lines.first(&chest.item) || level == chest.item);
        moved += usize::from(level != chest.item);
    }
    // The Water Temple's Longshot chest holds the Hookshot.
    assert!(moved > 0);
}
