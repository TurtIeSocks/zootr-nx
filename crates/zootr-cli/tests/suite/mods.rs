//! What a written mod holds with everything on, and what it leaves as the
//! game has it with everything off. Which checks a setting deals and what
//! one edit does are tested beside them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use oot_api::Check;
use ounce_formats::{Byml, BymlDoc, Fields, Flowchart, KEYED, Msbt, frame_dict_id, murmur3};
use roead::sarc::Sarc;
use zootr_content::{marks, text};
use zootr_cosmetics::lights;
use zootr_edits::cutscenes::transition;
use zootr_edits::{goron_door, picked, wrapper};
use zootr_game::events::Flows;
use zootr_game::gamedata::{self, GameData};
use zootr_game::known::{MapName, actor, area, field, flag, flow, map, scene};
use zootr_game::placed::dynamic_file;
use zootr_game::saved::TRIFORCE_DUE;
use zootr_game::{actors, checks, flows, world};
use zootr_ids::dogs::{Dog, Stand};
use zootr_ids::keys;
use zootr_logic::check_names;
use zootr_logic::dog_spots;
use zootr_logic::holders::links::Links;
use zootr_logic::holders::pickups::scrub_drops;
use zootr_logic::holders::{cows, fairies, fish, gifts, pickups, roster, scrubs};
use zootr_seed::hints::Kind;

use crate::written::{self, Mod, placed};

fn pack(actor: &str) -> String {
    format!("Pack/Actor/{actor}.pack.zs")
}

#[test]
fn a_kind_of_check_writes_its_flow_only_when_it_is_on() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let sales = gifts::GIFTS.iter().filter(|g| g.is_sale()).map(|g| g.flow);
    let flows = [
        scrubs::FLOW,
        actor::ANIMAL_COW.flow(),
        flow::MINI_GAME_FISHING,
        flow::SIMPLE_SHOP,
        flow::GOSSIP_STONE,
    ];
    for name in flows.into_iter().chain(sales) {
        assert!(every.wrote_flow(name), "{name} with every shuffle on");
        assert!(!off.wrote_flow(name), "{name} with none");
    }
    let cow = "Animal_Cow_Rando_00";
    let gold = zootr_content::marks::marked(cow).unwrap();
    // A shelf holding a line's level has a stand-in for each step it shows.
    for name in [cow, &gold, "Shop_Rando_00"] {
        assert!(every.wrote(&pack(name)), "{name} with every shuffle on");
        assert!(!off.wrote(&pack(name)), "{name} with none");
    }
    let step = |rel: &str| rel.starts_with("Pack/Actor/Shop_Rando_") && rel.ends_with("_1.pack.zs");
    assert!(every.paths().any(step), "a shelf shows a line's steps");
}

/// A skipped scene takes the fade its caller wrapped it in with it. The
/// sages' scenes before their last still play, and the fade back from them
/// stays.
#[test]
fn a_skipped_scene_leaves_no_fade_behind() {
    let Some(every) = written::every() else {
        return;
    };
    let all = Flows::shared(&every.romfs).unwrap();
    let mut skipped = BTreeSet::new();
    let written = (all.charts.iter()).filter(|(name, _)| every.wrote(&flows::rel(name)));
    for (name, vanilla) in written {
        let f = Flowchart::parse(&every.read(&flows::rel(name)));
        let f = f.unwrap().unwrap();
        for (at, e) in (0u16..).zip(&vanilla.events) {
            let Some(scene) = transition(vanilla, &e.kind) else {
                continue;
            };
            if !wrapper::swapped(&f, at, scene) {
                continue;
            }
            assert!(!wrapper::wrapped(&f, at), "{name} #{at} ({scene}) fades");
            skipped.insert((name.as_str(), scene));
            if *flow::ALL_SAGE == **name && *scene::TIME_TEMPLE_0130 == *scene {
                let back = f.next(at).expect("the way on from the sages' flag");
                assert!(wrapper::fades_in(&f, back), "no fade back from the sages");
            }
        }
    }
    for (caller, scene) in [
        (flow::GET_STONE_OF_FIRE, scene::GORON_0020),
        (flow::GET_STONE_OF_FIRE, scene::GORON_0030),
        (flow::DOOR_OF_TIME, scene::TIME_TEMPLE_0010),
        (flow::GOTO_HYRULE_CASTLE, scene::HRL_CASTLE_0030),
        (flow::GOTO_HYRULE_CASTLE, scene::HRL_CASTLE_0060),
        (flow::ALL_SAGE, scene::TIME_TEMPLE_0130),
    ] {
        let skip = (caller.get(), scene.get());
        assert!(skipped.contains(&skip), "{caller} doesn't skip {scene}");
    }
}

/// Every flag a check is known by has its Bool in the table the mod writes,
/// and what breaks, flies or swims to give one has its spot, by which the
/// hook tells whose item it is.
#[test]
fn every_check_dealt_has_its_flags_and_its_spot() {
    let Some(every) = written::every() else {
        return;
    };
    let gd = every.game_data();
    let pieces = pickups::dealt(&every.romfs, &every.new_game).unwrap();
    let cows = cows::find(&every.romfs).unwrap();
    let fish = fish::find(&every.romfs).unwrap();
    let fairies = fairies::find(&every.romfs).unwrap();
    let flags = (picked::known_flags(&pieces, Links::apart()).into_iter())
        .chain(cows.iter().map(|c| c.flag()))
        .chain(zootr_edits::cows::held_flags(&cows))
        .chain(fish::flags(&fish))
        .chain(fairies::flags(&fairies));
    let missing: Vec<String> = flags.filter(|f| gd.kind_of(f) != Some("Bool")).collect();
    assert!(missing.is_empty(), "{missing:#?}");
    let known: HashSet<u64> = every
        .spots()
        .iter()
        .flat_map(|s| [s.placed, s.twin])
        .collect();
    let broken = [
        &pickups::POTS,
        &pickups::FLYING_POTS,
        &pickups::CRATES,
        &pickups::ROCKS,
        &pickups::GRASS,
        &pickups::TALL_GRASS,
        &pickups::FIELD_GRASS,
        &pickups::BUSHES,
        &pickups::TREES,
        &pickups::HIVES,
    ];
    let broken = pieces.iter().filter(|c| broken.iter().any(|k| k.holds(c)));
    let looked_up: Vec<u64> = (broken.map(|c| c.hash))
        .chain(fish.iter().map(|f| f.hash))
        .chain(fairies.iter().map(|f| f.hash))
        .collect();
    let lost: Vec<_> = looked_up.iter().filter(|h| !known.contains(h)).collect();
    assert!(looked_up.len() > 1000);
    assert!(lost.is_empty(), "{} with no spot: {lost:?}", lost.len());
}

/// A placement waiting on a flag the game doesn't know stands, so one a
/// seed means to take out has to wait on a flag the seed adds.
#[test]
fn a_written_placement_waits_only_on_flags_the_seed_has() {
    let Some(every) = written::every() else {
        return;
    };
    let gd = every.game_data();
    let mut unknown = Vec::new();
    let mut out = 0;
    let maps = checks::banc_files(&every.romfs).unwrap();
    for rel in maps.iter().filter(|rel| every.wrote(rel)) {
        for actor in checks::actors(&every.byml(rel).root).unwrap() {
            let Some(gate) = world::presence_of(actor) else {
                continue;
            };
            out += usize::from(gate.flag == checks::NEVER);
            if gd.kind_of(&gate.flag).is_none() {
                unknown.push(format!("{rel}: {gate}"));
            }
        }
    }
    let stays = |s: &Stand| dog_spots::place(s).is_ok_and(|(map, _)| map == *map::MARKET_CHILD);
    let left = (dog_spots::drawn(&every.new_game).iter())
        .filter(|(dog, spot)| dog.stray().is_some() && !spot.stands.iter().any(stays))
        .count();
    // The mask shop's eight masks and keeper, the Water Temple's wall, and
    // the open doors of five Kokiri houses, then the strays that left the
    // Market.
    assert_eq!(out, 15 + left);
    assert!(unknown.is_empty(), "{unknown:#?}");
}

/// A Dog Hunt's win reads each dog's Bool, which the dog's own greeting
/// sets, and none of it is written without one.
#[test]
fn a_dog_hunt_writes_a_greeting_for_each_dog_and_the_win() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let name = flow::ANIMAL_DOG;
    assert!(every.wrote_flow(name) && !off.wrote_flow(name));
    let gd = every.game_data();
    let won = gd.expr(TRIFORCE_DUE.name()).unwrap().unwrap();
    let talks = every.flow(name);
    for dog in Dog::ALL {
        let found = dog.found();
        assert_eq!(gd.kind_of(&found), Some("Bool"), "{dog}");
        let read = format!("#{:08x}", murmur3(&found));
        assert!(won.contains(&read), "{dog}: {won}");
        let marks = flows::running_on(&talks, flows::SET_BOOL, flows::GAME_DATA, &found);
        assert_eq!(marks.len(), 1, "{dog}");
        assert!(every.wrote(&pack(&dog.copy())), "{dog}");
    }
    // Every dog told has one stone.
    let stones = every.report.stones.iter();
    let told: Vec<&str> = (stones.filter(|s| s.kind == Kind::Dog))
        .map(|s| s.item.as_str())
        .collect();
    let once: HashSet<&&str> = told.iter().collect();
    assert_eq!(once.len(), told.len(), "{told:?}");
}

/// Without a key of its own, a step's copy forgets it was broken or taken.
/// Asked in Kokiri Forest, whose rock circle has rocks both ages share. The
/// game gives its trees no key, so a tree's copies have none to take.
#[test]
fn every_step_s_copy_has_a_key() {
    let Some(every) = written::every() else {
        return;
    };
    let doc = every.byml(zootr_game::gamedata::PATH);
    let keys: HashSet<u64> = (doc.root["Data"][KEYED].as_array().unwrap().iter())
        .map(|key| key.as_map().unwrap()["Hash"].as_int::<u64>().unwrap())
        .collect();
    let (mut copies, mut lost) = (0, Vec::new());
    let maps = checks::banc_files(&every.romfs).unwrap();
    let forest = (maps.iter()).filter(|rel| rel.contains(area::KOKIRI_FOREST.get()));
    for rel in forest.filter(|rel| every.wrote(rel)) {
        // A holder and its copies stand on one spot.
        let mut spots: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        for actor in checks::actors(&every.byml(rel).root).unwrap() {
            let gate = world::presence_of(actor);
            if gate.is_some_and(|g| g.flag.starts_with("Rando_Step_")) {
                let spot = format!("{:?}", actor.as_map().unwrap()[checks::TRANSLATE]);
                let hash = checks::hash_of(actor).unwrap();
                spots.entry(spot).or_default().push(hash);
            }
        }
        for steps in spots.values() {
            let (keyed, bare): (Vec<u64>, Vec<u64>) =
                steps.iter().partition(|hash| keys.contains(hash));
            if !keyed.is_empty() {
                copies += steps.len();
                lost.extend(bare.iter().map(|hash| format!("{rel}: {hash}")));
            }
        }
    }
    assert!(copies > 1, "{copies}");
    assert!(lost.is_empty(), "{lost:#?}");
}

/// How many placement keys `seed` resets each way, by reset type.
fn resets(seed: &Mod) -> BTreeMap<i64, usize> {
    let doc = seed.byml(gamedata::PATH);
    let mut count = BTreeMap::new();
    for key in doc.root["Data"][KEYED].as_array().unwrap() {
        let reset = key.as_map().unwrap()[&**field::RESET_TYPE_VALUE].as_int::<i64>();
        *count.entry(reset.unwrap()).or_default() += 1;
    }
    count
}

#[test]
fn queen_gohmas_gate_opens_on_each_load_only_where_link_can_leave_her_alive() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let clears = |seed: &Mod| {
        let gd = GameData::parse(&seed.read(gamedata::PATH)).unwrap();
        let gate = murmur3(flag::INSIDE_THE_DEKU_TREE_BOSS_AREA_SHUT_IN);
        let (.., reset) = gd.resets().find(|(hash, ..)| *hash == gate).unwrap();
        reset & 1 == 1
    };
    assert!(clears(every) && !clears(off));
}

/// The game's own 2444 breakables, and the shuffled ones' twins.
#[test]
fn what_breaks_comes_back_on_each_load_only_with_the_setting() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let (every, off) = (resets(every), resets(off));
    assert_eq!((off.get(&88), off.get(&89)), (Some(&2444), None));
    assert!(every[&89] > 2444 && !every.contains_key(&88), "{every:?}");
}

#[test]
fn goron_citys_trail_and_crater_doors_are_plain_in_a_randomizer_alone() {
    use goron_door::fixture::{door_maps, is_plain};
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let maps = door_maps(&off.romfs);
    assert_eq!(maps.len(), 4);
    for rel in &maps {
        assert!(is_plain(&every.byml(rel).root), "{rel} in a randomizer");
        assert!(
            !is_plain(&off.byml(rel).root),
            "{rel} with nothing shuffled"
        );
    }
}

#[test]
fn a_gold_skulltula_token_lying_in_the_open_clears_the_floor() {
    let Some(every) = written::every() else {
        return;
    };
    let hash = written::TOKEN_AT.hash();
    let dealt = roster::every(&every.romfs).unwrap();
    let rel = &dealt.iter().find(|c| c.hash == hash).unwrap().file;
    let at = |doc: &BymlDoc| checks::vec3(placed(doc, hash), checks::TRANSLATE).unwrap();
    let [x, y, z] = at(&checks::load_banc(&every.romfs, rel).unwrap());
    let [new_x, new_y, new_z] = at(&every.byml(rel));
    assert_eq!((new_x, new_z), (x, z));
    assert!((new_y - y - 0.201).abs() < 0.000_1, "{y} -> {new_y}");
}

/// A pot or a Skulltula holding an item of Link's or a dungeon's compass
/// drops a stand-in, whose take ticks the check without the hook: the
/// stand-in's Bool, read by every gate through the holder's BoolExp, and by
/// the tracker.
#[test]
fn a_pickup_holding_a_major_item_drops_its_stand_in() {
    let Some(every) = written::every() else {
        return;
    };
    let gd = every.game_data();
    let pouch = every.byml(actors::POUCH_ACTOR_INFO);
    let of = |kind: &pickups::Kind| kind.checks(&every.romfs).unwrap();
    let (pots, skulltulas) = (of(&pickups::POTS), of(&pickups::SKULLTULAS));
    let compass = pots.iter().find(|c| c.hash == written::COMPASS_AT.hash());
    for check in [&pots[0], &skulltulas[0], compass.unwrap()] {
        let doc = every.byml(&check.file);
        let actor = placed(&doc, check.hash);
        let dynamic = &actor.as_map().unwrap()[checks::DYNAMIC];
        let drop = checks::str_field(dynamic, checks::DROP_ACTOR).unwrap();
        assert!(drop.starts_with("Obj_Rando_"), "{}: {drop}", check.holder);
        assert!(every.wrote(&pack(drop)), "{drop}");
        actors::row(&pouch, drop).unwrap();
        let taken = zootr_edits::pickups::taken::flag(drop);
        let mut spots = every.report.spots.iter();
        let spot = spots.find(|s| s.hash == check.hash).unwrap();
        assert_eq!(spot.taken, std::slice::from_ref(&taken));
        let got = picked::got(check.hash);
        let named = |n: &str| gd.name(murmur3(n));
        let ours = named(&picked::flag(check.hash));
        assert_eq!(
            gd.expr(&got).unwrap(),
            Some(format!("{ours} || {}", named(&taken)))
        );
        let gate = world::presence_of(actor).unwrap().flag;
        assert!(gate == got || gate == picked::shown(check.hash), "{gate}");
    }
}

/// A placement's own drop falls on the lift, before any table is read: the
/// bug rock by Zora's River's Fairy Note is placed with a bug.
#[test]
fn a_holder_that_drops_on_the_lift_names_its_drop_only_in_its_table() {
    let Some(every) = written::every() else {
        return;
    };
    let kinds = [&pickups::ROCKS, &pickups::GRASS, &pickups::TALL_GRASS];
    let checks = (kinds.iter()).flat_map(|k| k.checks(&every.romfs).unwrap());
    let mut lifters: Vec<_> = checks.filter(|c| marks::lifts(&c.holder)).collect();
    assert_eq!(lifters.len(), 13 + 8);
    lifters.retain(|c| {
        let doc = every.byml(&c.file);
        let dynamic = &placed(&doc, c.hash).as_map().unwrap()[checks::DYNAMIC];
        let named = checks::str_field(dynamic, field::DROP_DROP_TABLE);
        named.is_none() || checks::str_field(dynamic, checks::DROP_ACTOR).is_some()
    });
    let wrong: Vec<_> = lifters.iter().map(|c| (c.hash, &c.holder)).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The Deku Tree's three talking scrubs drop hearts and rupees no shuffle
/// deals, one of which Link needs. Their map and their talk's flow are
/// written all the same.
#[test]
fn the_deku_tree_scrubs_and_their_drops_stay_as_they_are() {
    let Some(every) = written::every() else {
        return;
    };
    let game = |rel: &str| BymlDoc::parse(&every.romfs.read(rel).unwrap()).unwrap();
    // The scrubs and what they drop, and the talk each has once beaten.
    let scrubs = |doc: &BymlDoc| -> (Vec<Byml>, Vec<String>) {
        let list = checks::actors(&doc.root).unwrap();
        let flags = scrub_drops::flags(list);
        let is_scrub = |a: &&Byml| scrub_drops::flag_of(a).is_some();
        let ours = |a: &&Byml| is_scrub(a) || scrub_drops::dropped(a, &flags);
        let talk = |a: &Byml| {
            let event = checks::str_field(a.look(checks::DYNAMIC)?, field::DAMAGE_EVENT_NAME);
            event.map(str::to_owned)
        };
        (
            list.iter().filter(ours).cloned().collect(),
            list.iter().filter(is_scrub).filter_map(talk).collect(),
        )
    };
    let files = pickups::story_files(&every.romfs).unwrap();
    let mut maps = files.iter().filter(|f| !scrubs(&game(f)).1.is_empty());
    let map = maps.next().unwrap();
    assert!(every.wrote(map), "{map} holds dealt items");
    let (placed, talks) = scrubs(&game(map));
    assert_eq!((placed.len(), talks.len()), (3 + 6, 3));
    assert!(scrubs(&every.byml(map)) == (placed, talks.clone()));

    let name = flow::GET_STONE_OF_FOREST;
    assert!(every.wrote_flow(name));
    let (was, now) = (flows::timeline(&every.romfs, name), every.flow(name));
    for talk in &talks {
        assert_eq!(runs(&now, talk), runs(was.as_ref().unwrap(), talk));
    }
}

/// What `flow` does from `entry`, each event by its order of first visit, so
/// two flows compare whatever their events' numbers.
fn runs(flow: &Flowchart, entry: &str) -> Vec<String> {
    let text = flows::render(flow);
    let lines = text.lines().filter_map(|l| {
        let (event, does) = l.strip_prefix('#')?.split_once(' ')?;
        Some((event.parse().ok()?, does))
    });
    let lines: HashMap<u16, &str> = lines.collect();
    let main = |name: &str| flow.entry(name).and_then(|e| e.main);
    let (mut met, mut said) = (Vec::from_iter(main(entry)), Vec::new());
    while let Some(&event) = met.get(said.len()) {
        let mut visit = |event| {
            let known = met.iter().position(|&e| e == event);
            known.unwrap_or_else(|| {
                met.push(event);
                met.len() - 1
            })
        };
        let mut line = String::new();
        for word in lines[&event].split_inclusive(' ') {
            // An event is `#N`, after its case's value and a colon.
            let to = word.rsplit_once('#');
            let to = to.and_then(|(by, to)| Some((by, to.trim_end().parse().ok()?)));
            match to {
                Some((by, to)) => line += &format!("{by}#{} ", visit(to)),
                None => line += word,
            }
            // A call into the flow itself.
            let called = word.strip_prefix("::").and_then(|w| w.split('(').next());
            if let Some(start) = called.and_then(main) {
                line += &format!("(#{}) ", visit(start));
            }
        }
        said.push(line);
    }
    said
}

/// Kakariko burns on a map of its own, which holds the same checks.
#[test]
fn burning_kakariko_holds_what_its_chest_and_hives_were_dealt() {
    let Some(every) = written::every() else {
        return;
    };
    let of = |map: &MapName| every.byml(&dynamic_file(area::KAKARIKO_VILLAGE, map));
    let normal = of(map::KAKARIKO_VILLAGE_ADULT);
    let burning = of(map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE);
    let chest = Check::KakWindmillAdultChest.hash();
    // A gate of its own closes the copy once either is opened.
    let mut copy = placed(&burning, chest).clone();
    copy.as_mut_map().unwrap().remove("Presence");
    assert!(&copy == placed(&normal, chest));
    let dealt = |hash: u64| {
        let mut spots = every.report.spots.iter();
        let spot = spots.find(|s| s.hash == hash).unwrap();
        spot.item != spot.vanilla
    };
    assert!(dealt(chest));
    let opened = every.game_data().expr(&format!("ZootrOpened.{chest}"));
    assert!(opened.unwrap().is_some());
    let hives = pickups::HIVES.checks(&every.romfs).unwrap();
    let here = checks::actors(&normal.root).unwrap().iter();
    let here: Vec<u64> = here.filter_map(checks::hash_of).collect();
    let hives: Vec<u64> = hives.iter().map(|c| c.hash).collect();
    let hives: Vec<u64> = hives.into_iter().filter(|h| here.contains(h)).collect();
    assert_eq!(hives.len(), 7);
    assert!(hives.iter().any(|&h| dealt(h)));
    for hive in hives {
        assert!(
            placed(&burning, hive) == placed(&normal, hive),
            "hive {hive}"
        );
    }
}

/// Each archive of messages a seed writes is packed as the game's is, and the
/// English one holds every line the seed's flows say.
#[test]
fn every_line_a_written_flow_says_is_in_the_messages() {
    let Some(every) = written::every() else {
        return;
    };
    let archives = text::archives(&every.romfs).unwrap();
    for rel in &archives {
        let own = std::fs::read(every.romfs.root().join(rel)).unwrap();
        assert_eq!(frame_dict_id(every.raw(rel)), frame_dict_id(&own), "{rel}");
    }
    let english = archives.iter().find(|r| r.contains("USen")).unwrap();
    let english = every.read(english);
    let english = Sarc::new(&english[..]).unwrap();
    // Whatever param names one: a talk's, a sale's.
    let said = |data: &[u8]| -> BTreeSet<String> {
        let flow = Flowchart::parse(data).unwrap().unwrap();
        let named = flows::strings(&flow).into_iter();
        let lines = named.filter(|s| s.starts_with(field::EVENT_FLOW_MSG.get()));
        lines.map(str::to_owned).collect()
    };
    let (mut files, mut asked) = (HashMap::new(), 0);
    for rel in every.paths().filter(|p| p.ends_with(".bfevfl.zs")) {
        let vanilla = every.romfs.read(rel).map(|own| said(&own));
        let vanilla = vanilla.unwrap_or_default();
        for id in said(&every.read(rel)).difference(&vanilla) {
            // An argument, which whoever calls the flow names.
            let Some((file, label)) = id.split_once(':') else {
                continue;
            };
            let msbt = files.entry(file.to_owned()).or_insert_with(|| {
                let data = english.get_data(&format!("{file}.msbt"));
                Msbt::parse(data.expect(file)).unwrap()
            });
            assert!(msbt.get(label).unwrap().is_some(), "{rel} says {id}");
            asked += 1;
        }
    }
    // A scrub says one line per kind of thing sold, so the draw moves the sum.
    assert!(asked > 50, "{asked} lines of our own");
}

#[test]
fn the_lights_and_their_flag_come_only_with_the_setting() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let kind = |seed: &Mod| {
        let data = seed.game_data();
        data.kind(lights::FLAG.id()).map(str::to_owned)
    };
    assert_eq!((kind(off), kind(every)), (None, Some("Bool".into())));
    let hung = |seed: &Mod| seed.paths().any(|p| p.contains("Land_Rando_Lights"));
    assert_eq!((hung(off), hung(every)), (false, true));
}

/// Every file a feature names by its 1.1.1 stamp lands on 1.0.0's own, the
/// start its settings ask for is in the table, and what Link starts with says
/// the check it came from.
#[test]
fn a_seed_of_the_first_build_writes_its_start() {
    let Some(first) = written::first_build() else {
        return;
    };
    let edits = &first.report.written.defaults;
    let set = |what: &str| {
        let on = |e: &&String| e.contains(what) && e.ends_with("-> true");
        edits.iter().filter(on).count()
    };
    assert_eq!((set(keys::IS_GET_MAP), set(keys::IS_GET_COMPASS)), (10, 10));
    assert_eq!(set("DestroyGerudoThief"), 4, "every cell's guard is beaten");
    let from: Vec<u64> = (first.report.start.items.iter())
        .flat_map(|i| i.from.clone())
        .collect();
    assert!(!from.is_empty() && from.iter().all(|&h| check_names::of(h).is_some()));
}
