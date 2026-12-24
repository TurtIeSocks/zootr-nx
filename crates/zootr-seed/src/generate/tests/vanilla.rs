//! What a seed leaves as the game has it while its setting is off.

use ounce_formats::{Byml, Fields};

use super::*;
use crate::known::ActorName;
use crate::settings::Setting;

#[test]
fn only_a_randomizer_carries_the_fortress_edits() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("vanilla-world");
    // The bridge's graph.
    let edited = |name: &str, randomized| {
        let dir = dir.join(name);
        let new_game = NewGame {
            vanilla: true,
            randomized,
            ..Default::default()
        };
        let silent = Run::silent();
        shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &silent).unwrap();
        let bridge = crate::graphs::logic(crate::known::module::GERUDO_VALLEY_ADULT_PREFAB_9E43);
        dir.join("romfs").join(bridge).is_file()
    };
    assert!(!edited("vanilla", false));
    assert!(edited("randomizer", true));
}

/// What each comfort toggle puts in a seed, and only it.
#[test]
fn each_comfort_toggle_writes_its_own_part_and_none_is_vanilla() {
    use crate::settings::favorites::COMFORTS;
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("comforts");
    let wrote = |name: &str, on: &[Setting]| {
        let dir = dir.join(name);
        let new_game = NewGame {
            vanilla: true,
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
        let mod_at = dir.join("romfs");
        let has = |rel: &str| mod_at.join(rel).is_file();
        let rows = |data: &[u8]| {
            let doc = ounce_formats::BymlDoc::parse(data).unwrap();
            crate::menu_slots::rows(&doc.root)
        };
        let table = crate::game::POUCH_TABLE;
        let ours = rows(&crate::game::read_built(&romfs, &dir, table));
        // Roc's Feather adds a row of its own.
        let split = ours > rows(&romfs.read(table).unwrap()) + 1;
        let flow = crate::game::read_built(&romfs, &dir, &crate::flows::rel(crate::steps::BANC));
        let flow = ounce_formats::Flowchart::parse(&flow).unwrap().unwrap();
        let asks = crate::steps::arg(zootr_hook::RETURN_EVENT);
        let returns = flow.entry(&asks).is_some();
        let tinted = crate::keys::chest_key(crate::dungeon::Dungeon::BottomOfTheWell);
        // In the order of `COMFORTS`.
        [
            has(&crate::retry::path()),
            has(&ounce_romfs::pack_file(&tinted)),
            split,
            has(&crate::znx_menu::path()),
            returns,
        ]
    };
    assert_eq!(wrote("none", &[]), [false; 5]);
    assert_eq!(wrote("all", &COMFORTS), [true; 5]);
    for (i, id) in COMFORTS.into_iter().enumerate() {
        let want = std::array::from_fn(|n| n == i);
        assert_eq!(wrote(id.word(), &[id]), want, "{id}");
    }
}

/// What each chest and floor spot in `rel` holds in the seed at `dir`, or in
/// the game where the seed doesn't write that map.
fn placed(romfs: &Romfs, dir: &Path, rel: &str) -> Vec<(Option<String>, Option<String>)> {
    use crate::checks::{DROP_ACTOR, DYNAMIC, GYAML, str_field};
    let doc = match dir.join("romfs").join(rel).is_file() {
        true => ounce_formats::BymlDoc::parse(&crate::game::read_built(romfs, dir, rel)),
        false => ounce_formats::BymlDoc::parse(&romfs.read(rel).unwrap()),
    }
    .unwrap();
    let actors = checks::actors(&doc.root).unwrap().iter().map(|a| {
        let held = a.look(DYNAMIC).and_then(|d| str_field(d, DROP_ACTOR));
        let name = str_field(a, GYAML);
        (name.map(str::to_owned), held.map(str::to_owned))
    });
    actors.collect()
}

/// A dungeon's own keys, in its chests and on its floor, take its color with
/// Keys in Dungeon Colors on and keep the game's look with it off, whatever
/// other kind of key is shuffled. The Fortress's follow the same setting.
#[test]
fn keys_left_in_their_dungeons_take_its_color_only_with_the_setting() {
    use crate::settings::{DungeonKeys, FortressKeys};
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("key-colors");
    let seed = |name: &str, settings: Settings| {
        let dir = dir.join(name);
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        write_drops(&romfs, &dir, &HashMap::new(), new_game);
        dir
    };
    let on = seed("on", Settings::from([(Setting::KeyColors, true.into())]));
    let fortress = seed(
        "fortress",
        Settings::from([(Setting::FortressKeys, FortressKeys::Singles.into())]),
    );
    let dungeons = seed(
        "dungeons",
        Settings::from([(Setting::Keys, DungeonKeys::Singles.into())]),
    );
    let mut colored: HashMap<_, usize> = HashMap::new();
    for rel in checks::banc_files(&romfs).unwrap() {
        let Some(dungeon) = keys::dungeon_of(&rel) else {
            continue;
        };
        let game = placed(&romfs, &dir.join("none"), &rel);
        assert!(placed(&romfs, &fortress, &rel) == game, "{rel}");
        let ours = placed(&romfs, &on, &rel);
        assert_eq!(ours.len(), game.len(), "{rel}");
        for (now, was) in ours.iter().zip(&game) {
            let floor = item::OBJ_DUNGEON_SMALL_KEY.get();
            assert_ne!(now.0.as_deref(), Some(floor), "{rel}");
            let held = was.1.as_deref().map(ItemName::of);
            if held.is_some_and(|h| h == keys::SMALL) {
                let color = keys::chest_key(dungeon);
                assert_eq!(now.1.as_deref(), Some(color.get()), "{rel}");
                *colored.entry(dungeon).or_default() += 1;
            } else if held.is_some_and(|h| h == keys::BOSS) {
                assert_eq!(
                    now.1.as_deref(),
                    Some(keys::boss_copy(dungeon).get()),
                    "{rel}"
                );
            }
        }
    }
    assert_eq!(colored.len(), keys::DUNGEONS.len(), "{colored:?}");
    let thief = ounce_romfs::pack_file(&format!("{}01", keys::FORTRESS_KEY));
    let thieves = |dir: &Path| dir.join("romfs").join(&thief).is_file();
    assert!(thieves(&on) && thieves(&fortress));
    assert!(!thieves(&dungeons));
}

/// Bombchus join the drops of a game with nothing shuffled only when asked.
#[test]
fn a_vanilla_game_drops_bombchus_only_with_the_setting() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("vanilla-bombchu-drops");
    let stocked = |on: bool| {
        let dir = dir.join(on.to_string());
        let settings = Settings::from([(Setting::BombchuDrops, on.into())]);
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        assert!(!new_game.randomized);
        shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
        let globals = dir.join("romfs").join(crate::drops::GLOBALS);
        globals.is_file()
    };
    assert!(!stocked(false));
    assert!(stocked(true));
}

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
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("all-off");
    let new_game = crate::start_edits::new_game(&Settings::new()).unwrap();
    assert!(!new_game.randomized);
    shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
    let mut seen = HashSet::new();
    for path in tree(&dir.join("romfs")).into_keys() {
        let rel = path.to_str().unwrap();
        assert!(
            !rel.starts_with("Banc/") && !rel.starts_with("Logic/"),
            "{rel} is written"
        );
        let Ok(was) = romfs.read(rel) else {
            continue;
        };
        let ours = crate::game::read_built(&romfs, &dir, rel);
        if rel.starts_with("GameData/") {
            keeps_every_value(&was, &ours);
        } else if rel.starts_with("Event/EventFlow/") {
            seen.extend(edited_events(&was, &ours));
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
            v.as_map().unwrap()["DefaultValue"]
                .as_array()
                .unwrap()
                .to_vec()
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
