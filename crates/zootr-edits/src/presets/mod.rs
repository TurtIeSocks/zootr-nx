//! New-game presets: GameData defaults a fresh save starts from, or edits
//! applied to an existing save.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result, bail};
use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use oot_api::{
    GetStoneOfFire, GetStoneOfWater, MeetDekuTree, Step, SubEventGetFireArrow, SubEventMaskSalesman,
};
use ounce_formats::Byml;

use crate::checks::hash_of;
use crate::gamedata::{GameData, got_flag};
use crate::known::{ItemName, field, flag};
use crate::savefile;
use crate::settings::{Setting, Words, def};
use crate::starting::Start;
use crate::steps;
use crate::value;
use crate::vocab::{Item, MASKS};

mod edits;

pub use edits::doors;
pub use edits::{all, clock, forest, forest_progress, is_pickup, met_zelda, navi};
use edits::{deku_tree_clear, jabu_arrival, no_pickup_texts, no_tutorials, page_guides};

pub struct Preset {
    /// Its toggle, and what `--preset` calls it.
    pub name: Setting,
    /// Its `NAME=VALUE` edits.
    edits: fn() -> Vec<String>,
    /// What a new game starts with: each item joins the
    /// starting inventory, so it leaves the pool as any start item does. A
    /// save can't take these.
    pub give: &'static [Item],
    /// Quest steps a new game's opening moves on. A save edit can't: the
    /// challenge system keeps its own state.
    pub progress: &'static [Step],
    /// Placement fields the seed's maps take, as `HASH.PATH=VALUE`. A save
    /// edit can't: they live in the seed.
    fields: fn() -> Vec<String>,
}

impl Preset {
    /// Whether only a new game can take it: it hands over items, moves a
    /// quest on or edits the seed's maps.
    fn new_only(&self) -> bool {
        !self.give.is_empty()
            || !self.progress.is_empty()
            || !(self.fields)().is_empty()
            // Its flags leave out what only the seed's graphs clear.
            || self.name == Setting::DungeonShortcuts
    }
}

/// The step of the quest to meet the Great Deku Tree once Mido lets Link by.
pub const MIDO_LET_BY: Step = MeetDekuTree::Step03;

pub const PRESETS: [Preset; 16] = [
    Preset {
        name: Setting::OpenForestAdult,
        give: &[],
        progress: &[],
        fields: Vec::new,
        edits: || all([flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_ADULT_BLOCKER], "false"),
    },
    Preset {
        name: Setting::KakarikoGate,
        edits: || all([flag::NPC_HYLIA_SOLDIER_003_GATE_OPEN], "true"),
        give: &[],
        // The step the letter moves it to: the trail's Goron and the one at
        // Darunia's door each talk only at their own step.
        progress: &[GetStoneOfFire::DeathMtTrailIn],
        fields: Vec::new,
    },
    Preset {
        name: Setting::KakarikoGateLetter,
        edits: Vec::new,
        give: &[],
        // As Open Kakariko Gate's: only showing the letter moves it here.
        progress: &[GetStoneOfFire::DeathMtTrailIn],
        fields: Vec::new,
    },
    Preset {
        name: Setting::KingZoraMoved,
        // Showing him the letter moves the quest on, then plays the scene
        // whose played flag hides the air wall beside him. The quest step
        // is what moves him aside. The domain's first arrival from the
        // river sets an earlier step, so it counts as played too.
        edits: || {
            all(
                [
                    flag::HAVE_PLAYED_EVENT_DM_ZORA_0000,
                    flag::HAVE_PLAYED_EVENT_DM_ZORA_0010,
                ],
                "true",
            )
        },
        give: &[],
        progress: &[GetStoneOfWater::Step07],
        fields: Vec::new,
    },
    Preset {
        name: Setting::JabuOpen,
        edits: || {
            all(
                [flag::JAB_JAB_OPENED_MOUTH, flag::GAVE_FISH_TO_JAB_JAB],
                "true",
            )
        },
        give: &[],
        progress: &[],
        fields: jabu_arrival,
    },
    Preset {
        name: Setting::RutoInJabu,
        // What the meeting's scene sets: the spots that start it go, the
        // hole she falls through opens.
        edits: || {
            all(
                [
                    flag::HAVE_PLAYED_EVENT_GET_STONE_OF_WATER_MEET_RUTO,
                    flag::MEET_RUTO_FIRST,
                    flag::INSIDE_JABU_JABU_BELLY_HOLE_OPEND,
                    flag::INSIDE_JABU_JABU_BELLY_HOLE_DELETE,
                    flag::INSIDE_JABU_JABU_BELLY_ROOM02_REMOVE_LIGHT_RIG,
                ],
                "true",
            )
        },
        give: &[],
        // After King Zora Moved's step of the same quest, so this one holds.
        progress: &[GetStoneOfWater::Step10],
        fields: Vec::new,
    },
    Preset {
        name: Setting::OpenWaterfall,
        edits: || {
            all(
                [
                    flag::ZORARIVER_THE_WATERFALLSPLITS,
                    flag::ZORARIVER_THE_WATERFALLSPLITS_ADULT,
                ],
                "true",
            )
        },
        give: &[],
        progress: &[],
        fields: Vec::new,
    },
    Preset {
        name: Setting::AdultDekuTree,
        // The mouth child Link's meeting opens, open for an adult who never
        // had it.
        edits: || {
            all(
                [flag::KOKIRI_FOREST_MEET_DEKU_TREE_OPEN_DEKU_TREE_MOUTH],
                "true",
            )
        },
        give: &[],
        progress: &[],
        fields: deku_tree_clear,
    },
    Preset {
        name: Setting::LakeRefilled,
        edits: Vec::new,
        give: &[],
        progress: &[],
        fields: crate::lake::refilled,
    },
    Preset {
        name: Setting::ZorasDomainThawed,
        edits: Vec::new,
        give: &[],
        progress: &[],
        fields: crate::lake::tunnel_open,
    },
    Preset {
        name: Setting::EarlyFireArrows,
        edits: Vec::new,
        give: &[],
        // The shot plays only while its quest stands here.
        progress: &[SubEventGetFireArrow::Step01],
        fields: Vec::new,
    },
    Preset {
        name: Setting::DungeonShortcuts,
        edits: crate::shortcuts::flags,
        give: &[],
        progress: &[],
        fields: Vec::new,
    },
    Preset {
        name: Setting::Menus,
        // The tapestry's menu graph (`Sequence/ChallengeLog`) plays its
        // first-time reveal while the second flag reads false.
        edits: || {
            let mut edits = page_guides();
            edits.extend(all(
                [
                    flag::UI_IS_FINISH_CHALLENGE_MENU_OPEN_EVENT,
                    flag::UI_IS_OPEN_CHALLENGE_MENU_ONCE,
                ],
                "true",
            ));
            edits
        },
        give: &[],
        progress: &[],
        fields: Vec::new,
    },
    Preset {
        name: Setting::NoTutorials,
        edits: no_tutorials,
        give: &[],
        progress: &[],
        fields: Vec::new,
    },
    Preset {
        name: Setting::NoPickupTexts,
        edits: no_pickup_texts,
        give: &[],
        progress: &[],
        fields: Vec::new,
    },
    Preset {
        name: Setting::MaskQuestDone,
        // Else the salesman explains a trade that's over, as on a first visit.
        edits: || all([flag::HAPPY_MASK_SHOP_FIRST_TIME_TALK], "true"),
        give: &MASKS,
        progress: &[SubEventMaskSalesman::Complete],
        fields: Vec::new,
    },
];

/// For clap: each preset's name, with what it does as its help. An old
/// name that became a setting still parses, and says its new form.
pub fn parser() -> impl TypedValueParser<Value = String> {
    let old = crate::settings::OLD_PRESETS.map(|n| PossibleValue::new(n).hide(true));
    let names =
        (PRESETS.iter()).map(|p| PossibleValue::new(p.name.word()).help(def(p.name).description));
    PossibleValuesParser::new(names.chain(old)).map(|name| {
        if let Some(new) = crate::settings::renamed(&name) {
            log::warn!("--preset {name} is now {new}");
        }
        if let Some(why) = crate::settings::dropped(&name) {
            log::warn!("--preset {name} is gone: {why}");
        }
        name
    })
}

/// The presets an existing save can take: those handing over no items,
/// moving no quest and editing none of the seed's maps.
pub fn for_saves() -> impl Iterator<Item = &'static Preset> {
    PRESETS.iter().filter(|p| !p.new_only())
}

/// The presets `names` stand for, as a save edit's are typed.
fn named(names: &[String]) -> Result<Vec<Setting>> {
    names
        .iter()
        .map(|n| {
            let preset = PRESETS.iter().find(|p| p.name.word() == n);
            preset.map(|p| p.name).with_context(|| {
                match (crate::settings::renamed(n), crate::settings::dropped(n)) {
                    (Some(new), _) => format!("{n} is now `{new}`, for a new game"),
                    (None, Some(why)) => format!("{n} is gone: {why}"),
                    (None, None) => format!("no preset {n}"),
                }
            })
        })
        .collect()
}

/// The presets that are on in `on`, in [`PRESETS`]' order.
pub fn picked(on: &Words) -> Vec<Setting> {
    (PRESETS.iter().map(|p| p.name))
        .filter(|&p| on.has(p))
        .collect()
}

/// Each preset of `on`, in its order. A setting that isn't one has none.
fn each(on: &[Setting]) -> impl Iterator<Item = &'static Preset> {
    (on.iter()).filter_map(|&id| PRESETS.iter().find(|p| p.name == id))
}

/// Every edit `presets` stand for, followed by the explicit `edits`.
pub fn expand(presets: &[Setting], edits: &[String]) -> Vec<String> {
    let mut out: Vec<String> = each(presets).flat_map(|p| (p.edits)()).collect();
    out.extend(edits.iter().cloned());
    out
}

/// The preset in `on` that hands a new game `item` or marks it held.
pub fn holding(on: &Words, item: &ItemName) -> Option<Setting> {
    let held = format!("{}=true", got_flag(item));
    (PRESETS.iter())
        .filter(|p| on.contains(p.name.word()))
        .find(|p| Start::of(p.give).owned().contains(item) || (p.edits)().contains(&held))
        .map(|p| p.name)
}

/// Adds what `presets` hand a new game to `start`.
pub fn give(presets: &[Setting], start: &mut Start) -> Result<()> {
    (each(presets).flat_map(|p| p.give)).try_for_each(|&item| match start.holds(item) {
        true => Ok(()),
        false => start.add(item, 1),
    })
}

/// Every quest step `presets` move on in a new game's opening, once each:
/// both of the Kakariko gate's name the same one.
pub fn progress(presets: &[Setting]) -> Vec<(String, String)> {
    let mut seen = BTreeSet::new();
    let steps = each(presets).flat_map(|p| p.progress);
    (steps.map(|&s| steps::named(s)))
        .filter(|s| seen.insert(s.clone()))
        .collect()
}

/// Every placement field `presets` set in the seed's maps. Jabu-Jabu's
/// first arrival would move the quest back from [`Setting::RutoInJabu`]'s step.
pub fn fields(presets: &[Setting]) -> Vec<String> {
    let met = presets.contains(&Setting::RutoInJabu);
    each(presets)
        .filter(|p| !(met && p.name == Setting::JabuOpen))
        .flat_map(|p| (p.fields)())
        .collect()
}

/// [`expand`] for an existing save, which can't be handed items, have its
/// quests moved or have the seed's maps edited.
pub fn for_save(presets: &[String], edits: &[String]) -> Result<Vec<String>> {
    let presets = named(presets)?;
    if let Some(p) = each(&presets).find(|p| p.new_only()) {
        let what = match p.give.is_empty() {
            true if p.progress.is_empty() => "edits the seed's maps".to_owned(),
            true => "moves a quest on".to_owned(),
            false => {
                let words: Vec<_> = p.give.iter().map(|i| i.word()).collect();
                format!("hands over {}", words.join(", "))
            }
        };
        bail!(
            "{} also {what}, which only a new game can. Start one with `shuffle --preset {}`",
            p.name,
            p.name
        );
    }
    Ok(expand(&presets, edits))
}

/// Set each edit's `DefaultValue` in the GameData document. Returns each as
/// `name: old -> new`.
pub fn apply(gd: &GameData, root: &mut Byml, edits: &[String]) -> Result<Vec<String>> {
    let tables = root
        .as_mut_map()?
        .get_mut("Data")
        .context("no Data")?
        .as_mut_map()?;
    let mut log = Vec::new();
    // Where each entry lies in its table, by hash.
    let mut indexed: HashMap<&str, HashMap<u64, usize>> = HashMap::new();
    for edit in edits {
        let (name, text) = savefile::split(edit)?;
        let hash = savefile::hash_of(name);
        let table = gd
            .kind(hash)
            .with_context(|| format!("{name} isn't in {}", field::GAME_DATA))?;
        let raw =
            value::scalar(gd, table, text).with_context(|| format!("setting {name} to {text}"))?;
        let entries = tables
            .get_mut(table)
            .with_context(|| format!("no {table} table"))?
            .as_mut_array()?;
        let at = indexed.entry(table).or_insert_with(|| {
            let at = entries.iter().zip(0..);
            at.filter_map(|(e, i)| Some((hash_of(e)?, i))).collect()
        });
        let entry = (at.get(&hash.into()).map(|&i| &mut entries[i]))
            .with_context(|| format!("{name} isn't in the {table} table"))?
            .as_mut_map()?;
        let old = entry
            .get(&**field::DEFAULT_VALUE)
            .with_context(|| format!("{name} has no default"))?;
        let was = savefile::raw(old).map_or("?".into(), |r| value::render(gd, table, r));
        let new = savefile::to_default(old, raw)
            .with_context(|| format!("{table} defaults can't be set"))?;
        log.push(format!("{name}: {was} -> {text}"));
        entry.insert(field::DEFAULT_VALUE.to_string().into(), new);
    }
    Ok(log)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{Name, item, map};
    use crate::presets::edits::JABU_MOUTH;
    use crate::settings::Settings;

    #[test]
    fn expands_presets_then_edits() {
        let edits = expand(&[Setting::OpenForestAdult], &["X=1".into()]);
        let mido = flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_ADULT_BLOCKER;
        assert_eq!(edits, [format!("{mido}=false"), "X=1".into()]);
    }

    #[test]
    fn a_drop_the_pickup_preset_marks_names_it_only_while_it_is_on() {
        let heart = item::OBJ_HEART;
        let on = Words::of([Setting::NoPickupTexts]);
        assert_eq!(holding(&on, heart), Some(Setting::NoPickupTexts));
        assert_eq!(holding(&Words::default(), heart), None);
        assert_eq!(holding(&on, &ItemName::of("Item_FakeSword")), None);
    }

    #[test]
    fn the_menus_preset_opens_the_tapestry_past_its_first_reveal() {
        let edits = expand(&[Setting::Menus], &[]);
        for flag in [
            flag::UI_IS_FINISH_CHALLENGE_MENU_OPEN_EVENT,
            flag::UI_IS_OPEN_CHALLENGE_MENU_ONCE,
        ] {
            assert!(edits.contains(&format!("{flag}=true")), "{flag}");
        }
    }

    #[test]
    fn every_preset_applies_to_the_game_and_gives_pouch_items() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc = crate::gamedata::document(&romfs).unwrap();
        let pouch = crate::items::scan(&romfs).unwrap();
        for p in &PRESETS {
            let edits = (p.edits)();
            let names: std::collections::HashSet<_> =
                edits.iter().map(|e| e.split_once('=').unwrap().0).collect();
            assert_eq!(names.len(), edits.len(), "{} sets a flag twice", p.name);
            apply(&gd, &mut doc.root, &edits).unwrap_or_else(|e| panic!("{}: {e:#}", p.name));
            let mut start = Start::default();
            give(&[p.name], &mut start).unwrap();
            for g in start.owned() {
                assert!(pouch.iter().any(|i| i.item == g), "{}: {g}", p.name);
            }
        }
    }

    /// The inventory panes lock what the settings say a preset gives.
    #[test]
    fn the_settings_say_what_each_preset_gives() {
        for p in &PRESETS {
            let gives = &def(p.name).gives;
            let said: Vec<Item> = gives.iter().flat_map(|g| g.words.clone()).collect();
            assert_eq!(said, p.give, "{}", p.name);
        }
    }

    #[test]
    fn a_save_is_offered_only_presets_it_can_take() {
        let names: Vec<String> = for_saves().map(|p| p.name.word().into()).collect();
        assert!(!names.is_empty() && !names.iter().any(|n| *n == Setting::KakarikoGate.word()));
        assert!(for_save(&names, &[]).is_ok());
    }

    #[test]
    fn a_save_refuses_presets_that_move_a_quest() {
        let err = for_save(&[Setting::KakarikoGate.word().into()], &[]).unwrap_err();
        assert!(err.to_string().contains("moves a quest on"), "{err}");
        assert!(for_save(&["nope".into()], &[]).is_err());
    }

    #[test]
    fn the_zora_presets_copy_what_their_events_set() {
        needs_names!();
        let edits = |p: Setting| expand(&[p], &[]);
        let on = |f: &Name| format!("{f}=true");
        assert_eq!(
            edits(Setting::KingZoraMoved),
            [
                on(flag::HAVE_PLAYED_EVENT_DM_ZORA_0000),
                on(flag::HAVE_PLAYED_EVENT_DM_ZORA_0010)
            ]
        );
        assert_eq!(
            progress(&[Setting::KingZoraMoved]),
            [steps::named(GetStoneOfWater::Step07)]
        );
        assert!(edits(Setting::JabuOpen).contains(&on(flag::JAB_JAB_OPENED_MOUTH)));
        let door = fields(&[Setting::JabuOpen]);
        assert_eq!(door.len(), 2);
        assert!(
            door.iter()
                .all(|f| f.starts_with(&format!("{}.", JABU_MOUTH.hash())))
        );
        assert!(fields(&[Setting::OpenWaterfall]).is_empty());
    }

    /// The quest ends at the step after the meeting, with the two presets
    /// Ruto's turns on beside it, and no door moves it back.
    #[test]
    fn ruto_in_jabu_is_the_meeting_over_with_its_way_open() {
        needs_names!();
        let settings = Settings::from([(Setting::RutoInJabu, true.into())]);
        let game = crate::start_edits::new_game(&settings).unwrap();
        for on in [Setting::KingZoraMoved, Setting::JabuOpen] {
            assert!(game.on.contains(on.word()), "{on}");
        }
        let met = steps::named(GetStoneOfWater::Step10);
        let mut moved = game.progress.iter().filter(|(q, _)| *q == met.0);
        assert_eq!(moved.next_back(), Some(&met));
        assert!(game.fields.is_empty(), "{:?}", game.fields);
        for set in [
            flag::HAVE_PLAYED_EVENT_GET_STONE_OF_WATER_MEET_RUTO,
            flag::INSIDE_JABU_JABU_BELLY_HOLE_OPEND,
            flag::JAB_JAB_OPENED_MOUTH,
            flag::HAVE_PLAYED_EVENT_DM_ZORA_0010,
        ] {
            assert!(game.defaults.contains(&format!("{set}=true")), "{set}");
        }
    }

    #[test]
    fn mask_quest_done_is_the_quest_over_with_every_mask_held() {
        needs_names!();
        let done = [Setting::MaskQuestDone];
        let over = steps::named(SubEventMaskSalesman::Complete);
        assert_eq!(progress(&done), [over]);
        let visited = format!("{}=true", flag::HAPPY_MASK_SHOP_FIRST_TIME_TALK);
        assert_eq!(expand(&done, &[]), [visited]);
        let mut start = Start::default();
        give(&done, &mut start).unwrap();
        assert_eq!(start, Start::of(&MASKS));
        let on = Words::of(done);
        let bunny = crate::known::item::MASK_BUNNY;
        assert_eq!(holding(&on, bunny), Some(Setting::MaskQuestDone));
        let refused = for_save(&[Setting::MaskQuestDone.word().into()], &[]).unwrap_err();
        assert!(
            refused.to_string().contains("hands over keaton-mask"),
            "{refused}"
        );
    }

    #[test]
    fn a_save_refuses_a_preset_that_edits_the_maps() {
        for on in [Setting::JabuOpen, Setting::DungeonShortcuts] {
            let err = for_save(&[on.word().into()], &[]).unwrap_err();
            assert!(err.to_string().contains("edits the seed's maps"), "{err}");
        }
        assert!(for_save(&[Setting::OpenWaterfall.word().into()], &[]).is_ok());
    }

    /// The Jabu-Jabu open preset's first arrival rides the door into his
    /// belly: a door led there boots it the first time, and his mouth
    /// keeps it when it leads home.
    #[test]
    fn a_door_into_jabus_belly_boots_the_open_presets_first_arrival() {
        use crate::entrances::{BLOCK, Entrances, Table, fixture::doors_in};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut table = Table::read(&romfs).unwrap();
        let on = [Setting::JabuOpen.word().to_string()].into();
        doors(&on, &mut table).unwrap();
        let mouth = (table.exits().iter())
            .find(|e| e.name == field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY.get())
            .unwrap();
        let way = (table.exits().iter())
            .find(|e| e.id.starts_with("kakariko-village>hyrule-field"))
            .unwrap();
        let led = Entrances::led(&table, &[(way.id.as_str(), mouth.id.as_str())]);
        let first = |d: &[String; BLOCK.len()]| [d[5].clone(), d[6].clone()];
        let arrival = crate::known::flow::GET_STONE_OF_WATER_ARRIVE_JABU_JABU_BELLY.to_string();
        let want = [arrival.clone(), crate::flags::played_flag(&arrival)];
        for node in [map::KAKARIKO_VILLAGE_CHILD, map::ZORA_FOUNTAIN_CHILD] {
            let doors = doors_in(&romfs, node, &led, &table);
            assert!(doors.iter().any(|d| first(d) == want), "{node}: {doors:?}");
        }
        // Without the preset no door boots it, nor with Ruto met already.
        let met = [Setting::JabuOpen, Setting::RutoInJabu];
        for on in [vec![], met.map(|s| s.to_string()).to_vec()] {
            let mut plain = Table::read(&romfs).unwrap();
            doors(&on.iter().cloned().collect(), &mut plain).unwrap();
            let doors = doors_in(&romfs, map::KAKARIKO_VILLAGE_CHILD, &led, &plain);
            assert!(!doors.iter().any(|d| first(d) == want), "{on:?}: {doors:?}");
        }
    }

    #[test]
    fn the_defaults_apply_and_match_the_games_keys() {
        use crate::checks::{GYAML, actors, banc_files, hash_of, load_banc, str_field};
        use crate::keys::{BOSS, DUNGEONS, SMALL, defaults, is_dungeon_key};
        use crate::settings::{BossKeys, DungeonKeys, FortressKeys};
        use std::collections::BTreeSet;
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc = crate::gamedata::document(&romfs).unwrap();
        apply(
            &gd,
            &mut doc.root,
            &defaults(
                DungeonKeys::Start,
                BossKeys::Start,
                FortressKeys::Start,
                4,
                false,
            ),
        )
        .unwrap();
        let mut held = BTreeSet::new();
        let mut lying = BTreeSet::new();
        for rel in banc_files(&romfs).unwrap() {
            let area = crate::checks::area_of(&rel).to_owned();
            let doc = load_banc(&romfs, &rel).unwrap();
            for actor in actors(&doc.root).unwrap() {
                let hash = hash_of(actor).unwrap();
                if str_field(actor, GYAML) == Some(item::OBJ_DUNGEON_SMALL_KEY) {
                    lying.insert((area.clone(), hash));
                }
                let item = actor.as_map().unwrap().get(crate::checks::DYNAMIC);
                let item = item.and_then(|d| str_field(d, crate::checks::DROP_ACTOR));
                if let Some(item) = item.filter(|i| is_dungeon_key(&ItemName::of(i))) {
                    held.insert((area.clone(), item.to_owned(), hash));
                }
            }
        }
        for d in DUNGEONS {
            let name = d.name();
            let chests = |key: &str| held.iter().filter(|h| h.0 == name && h.1 == key).count();
            let lying = lying.iter().filter(|l| l.0 == name).count();
            assert_eq!(chests(SMALL) + lying, d.keys() as usize, "{d}");
            assert_eq!(chests(BOSS), usize::from(d.boss_key()), "{d}");
        }
        assert_eq!(held.len(), 43);
    }
}
