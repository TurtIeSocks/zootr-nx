//! The app's map over the whole dump: where every check, gossip stone and
//! grotto pins, the area each is in, and how near it is. How one pin is
//! placed is tested beside it.

use std::collections::{BTreeSet, HashMap, HashSet};

use oot_api::Check;
use ounce_formats::vec3::{dist, flat};
use ounce_romfs::Romfs;

use zootr_game::game::{dev_dump, no_names};
use zootr_game::known::{MapName, actor, map};
use zootr_game::names::Names;
use zootr_game::placed;
use zootr_game::world::plain_map;
use zootr_ids::dogs::{Dog, HUNTED};
use zootr_ids::settings::{Settings, every_shuffle, favorites};
use zootr_logic::area_volumes::Regions;
use zootr_logic::check_names;
use zootr_logic::dog_spots;
use zootr_logic::goals::{Gate, SeedGoal};
use zootr_logic::holders::roster;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::UNDER;
use zootr_seed::generate::plando::{self, PlandoPins};
use zootr_seed::generate::{Report, Spot, fixture};
use zootr_seed::hints::{self, area};
use zootr_seed::ledger;
use zootr_seed::map::art;
use zootr_seed::map::dogs;
use zootr_seed::map::grottos::{SAME_MOUTH, grottos};
use zootr_seed::map::links::{Link, links};
use zootr_seed::map::nearby::{Near, nearby};
use zootr_seed::map::pins::{self, Floors, HintPin, Pin};
use zootr_seed::shuffle::Fixed;

use crate::pictures::pictures;
use crate::written::Shared;

/// What the app builds to draw the map: every link, and every check pinned.
struct World {
    romfs: Romfs,
    floors: HashMap<String, Floors>,
    links: Vec<Link>,
    checks: Vec<Spot>,
    pins: Vec<Pin>,
}

fn drawn_world() -> Option<&'static World> {
    static WORLD: Shared<World> = Shared::new();
    WORLD.get(|| {
        let romfs = dev_dump()?;
        if no_names() {
            return None;
        }
        let floors = pins::dungeon_floors(&romfs).unwrap();
        let regions = Regions::all(&romfs).unwrap();
        let checks = pins::every_check(&romfs).unwrap();
        Some(World {
            links: links(&romfs, &floors, &regions).unwrap(),
            pins: pins::pins_on(&romfs, &floors, &checks).unwrap(),
            checks,
            floors,
            romfs,
        })
    })
}

/// Every dungeon check gets a floor its dungeon has a picture for.
#[test]
fn every_dungeon_check_lands_on_a_drawn_floor() {
    let (Some(world), Some(pictures)) = (drawn_world(), pictures()) else {
        return;
    };
    let drawn: HashMap<&str, HashSet<&str>> = (pictures.areas.iter())
        .filter_map(|a| {
            let floors = pictures.floors.get(&a.pictures[0])?;
            let labels = floors.iter().map(|f| f.label.as_str()).collect();
            Some((a.maps[0].as_deref()?, labels))
        })
        .collect();
    let (mut stray, mut seen) = (Vec::new(), BTreeSet::new());
    for pin in &world.pins {
        let Some(drawn) = drawn.get(pin.map.as_str()) else {
            continue;
        };
        seen.insert(&pin.map);
        let floor = pin.floor.as_deref().unwrap();
        if !drawn.contains(floor) {
            stray.push(format!("{} {} {floor}", pin.map, pin.hash));
        }
    }
    assert!(world.pins.len() > 500, "only {} pins", world.pins.len());
    assert!(seen.len() >= 10, "only {seen:?}");
    assert!(stray.is_empty(), "on an undrawn floor: {stray:?}");
}

#[test]
fn stones_pin_by_name_in_each_age_s_map() {
    let Some(world) = drawn_world() else { return };
    let stones = pins::stones(&world.romfs, &world.floors).unwrap();
    let names: BTreeSet<&str> = stones.iter().map(|s| s.name.as_str()).collect();
    let hinted: Vec<String> = hints::names(&world.romfs).unwrap();
    assert_eq!(names, hinted.iter().map(String::as_str).collect());
    // Every placement is named: the unnamed pair is another actor.
    let unnamed = placed::placed_by_map(&world.romfs, |_| true).unwrap();
    let unnamed = (unnamed.values().flatten())
        .filter(|p| *actor::OBJ_GOSSIP_STONE_A_01 == p.name)
        .filter(|p| p.label.is_none())
        .count();
    assert_eq!(unnamed, 0);
    let in_map = |m: &str| -> BTreeSet<&str> {
        (stones.iter())
            .filter(|s| s.map == m)
            .map(|s| s.name.as_str())
            .collect()
    };
    let child = in_map(map::KOKIRI_FOREST_CHILD);
    assert!(!child.is_empty());
    assert_eq!(child, in_map(map::KOKIRI_FOREST_ADULT));
    let once: BTreeSet<(&str, &str)> = (stones.iter())
        .map(|s| (s.name.as_str(), s.map.as_str()))
        .collect();
    assert_eq!(once.len(), stones.len(), "a stone pins once a map");
    assert!(stones.iter().all(|s| !s.map.ends_with("_Alternative")));
}

/// Every teller of a dedicated hint pins where it's told: on a dungeon's
/// floor, in a room plan, or within its area's picture.
#[test]
fn every_teller_pins_on_a_drawn_map() {
    let Some(world) = drawn_world() else { return };
    let tellers = pins::tellers(&world.romfs, &world.floors).unwrap();
    for teller in hints::Teller::ALL {
        let maps: Vec<&str> = (tellers.iter())
            .filter(|t| t.name == teller.name)
            .map(|t| t.map.as_str())
            .collect();
        assert_eq!(maps.len(), teller.stands.len(), "{}: {maps:?}", teller.name);
    }
    all_drawn(&art::areas(&world.romfs).unwrap(), &tellers);
}

/// Each of `pins` is on a dungeon's floor, in a room plan, or within its
/// area's picture.
fn all_drawn(areas: &[art::Area], pins: &[HintPin]) {
    let inside = |[left, top, w, d]: [f32; 4], [x, _, z]: [f32; 3]| {
        (left..=left + w).contains(&x) && (top..=top + d).contains(&z)
    };
    for t in pins {
        let mut on = (areas.iter()).filter(|a| a.maps.iter().any(|m| m.as_deref() == Some(&t.map)));
        let framed = on.any(|a| a.frame.is_some_and(|f| inside(f, t.at)));
        let shown = t.room.is_some() || t.floor.is_some() || framed;
        assert!(shown, "past its picture's edge: {t:?}");
    }
}

/// Every spot a dog can be moved to draws on the map, and so does each dog
/// where the game has it.
#[test]
fn every_dog_pins_on_a_drawn_map() {
    let Some(world) = drawn_world() else { return };
    let areas = art::areas(&world.romfs).unwrap();
    let pinned = |report: &Report| {
        let pins = dogs::pins(&world.romfs, &world.floors, &areas, report).unwrap();
        all_drawn(&areas, &pins);
        pins
    };
    for spots in dog_spots::all().chunks(Dog::ALL.len()) {
        let moved = Dog::ALL.iter().copied().zip(spots.iter().cloned());
        let report = Report {
            dogs: moved.collect(),
            ..fixture::report(1)
        };
        let pins = pinned(&report);
        for dog in report.dogs.keys() {
            assert!(pins.iter().any(|p| p.name == dog.name()), "{dog}");
        }
    }
    let hunt = Report {
        goals: vec![SeedGoal {
            gate: Gate::Win,
            text: HUNTED.into(),
        }],
        ..fixture::report(1)
    };
    assert_eq!(pinned(&hunt).len(), Dog::ALL.len());
    assert_eq!(pinned(&fixture::report(1)), []);
}

/// The pause map tells Lake Hylia and Lon Lon Ranch from the field whose
/// folder their checks share, and every area has a name in the game's text.
#[test]
fn a_check_s_area_is_the_pause_map_s() {
    let Some(world) = drawn_world() else { return };
    let areas = area::of_spots(&world.romfs, &world.checks).unwrap();
    let named = |prefix: &str| -> Vec<&Spot> {
        let starts = |s: &&Spot| check_names::of(s.hash).is_some_and(|n| n.starts_with(prefix));
        world.checks.iter().filter(starts).collect()
    };
    let (lake, ranch, field) = (named("LH "), named("LLR "), named("HF "));
    assert!(lake.len() > 10 && ranch.len() > 5 && field.len() > 10);
    let shared = |s: &&Spot| s.area == "HyruleField";
    assert!(lake.iter().chain(&ranch).all(shared));
    assert!(lake.iter().all(|s| areas[&s.hash] == "LakeHylia"));
    assert!(ranch.iter().all(|s| areas[&s.hash] == "LonLonRanch"));
    let mut field = field.into_iter().filter(shared);
    assert!(field.all(|s| areas[&s.hash] != "LakeHylia"));

    let names = Names::load(&world.romfs, []).unwrap();
    let mut held: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
    for s in &world.checks {
        let area = &areas[&s.hash];
        assert!(names.knows_area(area), "{area} has no text name");
        *(held.entry(area).or_default().entry(&s.area)).or_default() += 1;
    }
    // The folder the Checks tab lists an area's checks under holds most.
    for (id, folders) in held {
        let most = folders.iter().max_by_key(|(_, n)| **n).unwrap().0;
        assert_eq!(area::folder(id), *most, "{id}: {folders:?}");
    }
}

/// The Plando page's map has every check its list can name, most of them on
/// a drawn map, and neither has a check kept out of every deal.
#[test]
fn the_plando_map_pins_every_check_its_list_names() {
    let Some(world) = drawn_world() else { return };
    let romfs = &world.romfs;
    let got = plando::pins(romfs, &world.floors).unwrap();
    let json = serde_json::to_vec(&got).unwrap();
    let back: PlandoPins = serde_json::from_slice(&json).unwrap();
    assert_eq!(back, got, "the app's disk cache gives back what it kept");

    let listed = |settings: &Settings| -> BTreeSet<u64> {
        let options = plando::options(romfs, settings, &Fixed::new()).unwrap();
        options.checks.into_iter().map(|c| c.hash).collect()
    };
    let list = listed(&favorites::randomizer());
    let spots: BTreeSet<u64> = got.spots.iter().map(|s| s.hash).collect();
    let missing: Vec<_> = list
        .difference(&spots)
        .map(|h| check_names::of(*h))
        .collect();
    assert!(missing.is_empty(), "listed, but on no map: {missing:?}");
    assert!(got.spots.iter().all(|s| s.kind.is_some()));

    let pinned: BTreeSet<u64> = got.pins.iter().map(|p| p.hash).collect();
    let on_map = list.intersection(&pinned).count();
    assert!(on_map * 10 >= list.len() * 9, "{on_map} of {}", list.len());
    assert!(
        got.pins.iter().any(|p| p.floor.is_some()),
        "a dungeon's floor"
    );
    assert!(!got.pins.iter().any(Pin::left_out));

    let every = roster::all(romfs).unwrap();
    let kept_out: BTreeSet<u64> = (every.iter())
        .filter(|c| ledger::kept_out(c))
        .map(|c| c.hash)
        .collect();
    assert!(
        !kept_out.is_empty(),
        "the Treasure Chest Game's room chests"
    );
    assert!(kept_out.is_disjoint(&spots));
    assert!(kept_out.is_disjoint(&listed(&every_shuffle())));
}

/// Link at the first way out of `map`, and how near each check is, as the
/// app's `checks_nearby` asks.
fn from_map(world: &World, map: &MapName) -> HashMap<u64, Near> {
    let map = map.get();
    let at = world.links.iter().find(|l| l.map == map).unwrap().at;
    let spots = world.pins.iter().flat_map(|p| {
        let hashes = std::iter::once(p.hash).chain(p.also.iter().copied());
        hashes.map(|h| (h, p.map.as_str(), p.at))
    });
    nearby(&world.links, map, at, spots)
}

/// Link reads the pin of his own age for a check both ages' maps pin, and
/// the one pin of a check only one map has, however far.
#[test]
fn link_reads_the_pin_of_his_own_age() {
    let Some(world) = drawn_world() else { return };
    let beside = |map: &MapName, metres: f32, checks: [Check; 2]| {
        let near = from_map(world, map);
        for check in checks {
            let n = near[&check.hash()];
            assert!(n.doors == 0 && n.metres < metres, "{map} {check:?}: {n:?}");
        }
        near
    };
    let pool = [Check::ZDPoolBlueRupee1, Check::ZDPoolBlueRupee2];
    let river = [Check::ZROpenGrottoChest, Check::ZRNearDomainFreestandingPoH];
    beside(map::ZORA_DOMAIN_CHILD, 60.0, pool);
    beside(map::ZORA_RIVER_ADULT, 300.0, river);
    let near = beside(map::ZORA_DOMAIN_ADULT, 60.0, pool);
    // The Gold Skulltula behind the frozen waterfall is the adult's alone,
    // the torches chest the child's.
    let close = near[&Check::ZDGSFrozenWaterfall.hash()];
    assert_eq!(close.doors, 0);
    assert!((close.metres - 21.973139).abs() < 0.01, "{close:?}");
    let far = near[&Check::ZDChest.hash()];
    assert_eq!(far.doors, 4);
    assert!((far.metres - 290.3797).abs() < 0.01, "{far:?}");
}

/// The word naming a grotto's checks.
const GROTTO: &str = "Grotto";

/// Mouths with no grotto under them, for a cause outside the grotto code:
/// the child's meadow has no floor in a room under this mouth, where the
/// adult's has.
const NO_GROTTO: [(&MapName, [f32; 3]); 1] = [(
    map::SACRED_FOREST_MEADOW_CHILD,
    [-4.1511016, 100.04277, 1.9202919],
)];

/// Checks in a grotto that derive puts in none, by map, for a cause outside
/// the grotto code. The tektite grotto's crates lie on a pond floor the
/// navmesh leaves out, so derive takes them from the field's main part (the
/// adult's hand file says the pond's edge). Derive writes no entry for
/// either cow.
const STRAYS: [(&MapName, &str); 8] = [
    (map::HYRULE_FIELD_CHILD, "HF Tektite Grotto Child Crate 1"),
    (map::HYRULE_FIELD_CHILD, "HF Tektite Grotto Child Crate 2"),
    (map::HYRULE_FIELD_CHILD, "HF Tektite Grotto Child Crate 3"),
    (map::HYRULE_FIELD_ADULT, "HF Tektite Grotto Adult Crate 1"),
    (map::HYRULE_FIELD_ADULT, "HF Tektite Grotto Adult Crate 2"),
    (map::HYRULE_FIELD_ADULT, "HF Tektite Grotto Adult Crate 3"),
    (map::HYRULE_FIELD_CHILD, "HF Cow Grotto Cow"),
    (map::DEATH_MOUNTAIN_TRAIL_CHILD, "DMT Cow Grotto Cow"),
];

/// Every mouth in a live area map has one grotto under it, no check is
/// in two of a map's grottos, every check in a grotto lies more than
/// [`UNDER`] under its mouth, and none named at a grotto's entrance is
/// in one. Every check named in a grotto that
/// lies that far under its nearest mouth is in one. (`Near X Grotto` is
/// often a grotto's own name, so names don't mark the surface.)
#[test]
fn every_mouth_has_one_grotto_holding_what_lies_under_it() {
    let Some(world) = drawn_world() else { return };
    let book = Book::built_in().unwrap();
    let g = grottos().unwrap();
    let placed = placed::placed_by_map(&world.romfs, |_| true).unwrap();
    let mouth = actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE;
    let mut mouths: HashMap<&str, Vec<[f32; 3]>> = HashMap::new();
    let (mut odd, mut twice) = (vec![], vec![]);
    for room in (book.rooms.iter()).filter(|r| r.live && r.leaf.contains("/map-")) {
        let held = (room.file.grotto.iter()).flat_map(|gr| &gr.checks);
        let mut seen = HashSet::new();
        twice.extend(
            held.filter(|&&h| !seen.insert(h))
                .map(|h| format!("{} {h}", room.node)),
        );
        let here = (placed.get(&MapName::of(&room.node)).into_iter().flatten())
            .filter(|p| **mouth == p.name)
            .map(|p| p.pose.at);
        for at in here {
            let drawn = plain_map(&room.node);
            mouths.entry(drawn).or_default().push(at);
            let n = (room.file.grotto.iter())
                .filter(|gr| dist(gr.mouth.0, at) <= SAME_MOUTH)
                .count();
            if n != 1 && !NO_GROTTO.iter().any(|&(m, a)| room.node == **m && a == at) {
                odd.push(format!("{} {at:?}: {n}", room.node));
            }
        }
    }
    let (mut high, mut entrance, mut missed) = (vec![], vec![], vec![]);
    for p in &world.pins {
        let Some(name) = check_names::of(p.hash) else {
            continue;
        };
        let words: Vec<&str> = name.split_whitespace().collect();
        let grotto = (p.room.as_ref()).and_then(|id| g.pins.iter().find(|q| q.id == *id));
        if let Some(q) = grotto
            && p.at[1] >= q.at[1] - UNDER
        {
            high.push(name);
        }
        if words.windows(2).any(|w| w == [GROTTO, "Entrance"]) && grotto.is_some() {
            entrance.push(name);
        }
        let nearest = (mouths.get(p.map.as_str()).into_iter().flatten())
            .min_by(|a, b| flat(**a, p.at).total_cmp(&flat(**b, p.at)));
        let under = nearest.is_some_and(|m| p.at[1] < m[1] - UNDER);
        let stray = STRAYS.iter().any(|&(m, n)| p.map == **m && n == name);
        if words.contains(&GROTTO) && under && grotto.is_none() && !stray {
            missed.push(format!("{} {name}", p.map));
        }
    }
    assert!(
        [&odd, &missed, &twice].iter().all(|l| l.is_empty())
            && high.is_empty()
            && entrance.is_empty(),
        "mouths without one grotto: {odd:?}\nin two grottos: {twice:?}\nnot under its mouth: {high:?}\nat an entrance: {entrance:?}\nin a grotto, but in none: {missed:?}"
    );
    assert!(g.pins.len() > 20, "only {} grottos", g.pins.len());
}
