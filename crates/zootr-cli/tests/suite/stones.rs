//! The gossip stones. How a hint is drawn and how it reads are tested
//! beside it.

use std::collections::{BTreeSet, HashMap};

use ounce_formats::{Msbt, Part};
use roead::sarc::Sarc;
use zootr_content::text::{self, fixture::split};
use zootr_game::flows::{self, GAME_DATA, SET_BOOL};
use zootr_game::known::flow;
use zootr_game::names;
use zootr_logic::holders::roster;
use zootr_logic::logic::{World, held};
use zootr_logic::rules::{Book, Ctx};
use zootr_seed::generate::StoneHint;
use zootr_seed::hints::{self, Kind, SPECS, Said, area, barren};

use crate::written::{self, Mod};

/// The stones' lines in `seed`'s text archive `rel`.
fn lines(seed: &Mod, rel: &str) -> Msbt {
    let archive = seed.read(rel);
    let archive = Sarc::new(&archive[..]).unwrap();
    let file = archive.get_data(&format!("{}.msbt", hints::FILE));
    Msbt::parse(file.unwrap()).unwrap()
}

/// `seed`'s stones that say a hint of `kind`.
fn of_kind(seed: &Mod, kind: Kind) -> impl Iterator<Item = &StoneHint> {
    seed.report.stones.iter().filter(move |s| s.kind == kind)
}

#[test]
fn every_stone_hints_only_with_the_option() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let names = hints::names(&every.romfs).unwrap();
    assert_eq!(names.len(), hints::STONES);
    let told = every.report.stones.iter().map(|s| &s.name);
    assert!(told.eq(&names), "each stone once, in the game's order");
    assert!(off.report.stones.is_empty());
    let stones = flow::GOSSIP_STONE;
    assert!(every.wrote_flow(stones) && !off.wrote_flow(stones));
    // A stone's flag marks it read.
    let marked = |seed: &Mod| {
        let gd = seed.game_data();
        let flags = names.iter().map(|n| hints::read_flag(n));
        flags.filter(|f| gd.kind_of(f) == Some("Bool")).count()
    };
    assert_eq!((marked(every), marked(off)), (hints::STONES, 0));
}

#[test]
fn a_stone_says_the_item_its_hint_is_of() {
    let Some(every) = written::every() else {
        return;
    };
    let lines = lines(every, names::TEXT);
    let mut asked = 0;
    for stone in of_kind(every, Kind::Item) {
        let (said, _) = split(&lines.get(&stone.name).unwrap().unwrap());
        // The space a line breaks at is gone.
        let said: String = said.split_whitespace().collect();
        let item: String = stone.item_name.split_whitespace().collect();
        // The game's text calls the token by its last word.
        let item = item.trim_start_matches("GoldSkulltula");
        // Its keys are named for Ganondorf's Castle, not the inside of it.
        let item = item.trim_start_matches("Inside");
        assert!(said.contains(item), "{}: {said}", stone.item_name);
        asked += 1;
    }
    assert!(asked > 10, "{asked}");
}

#[test]
fn a_stone_names_its_check_s_area_on_the_pause_map() {
    for seed in [written::every(), written::ways()].into_iter().flatten() {
        let areas = area::of_spots(&seed.romfs, &seed.report.spots).unwrap();
        let mut asked = 0;
        for stone in of_kind(seed, Kind::Item) {
            assert_eq!(stone.area, areas[&stone.hash.unwrap()], "{stone:?}");
            asked += 1;
        }
        assert!(asked > 10, "{asked}");
    }
}

#[test]
fn no_stone_repeats_another_or_speaks_of_where_it_stands() {
    for seed in [written::every(), written::ways()].into_iter().flatten() {
        let stones = &seed.report.stones;
        let said = stones.iter().map(|s| {
            let way = s.way.as_ref().map(|w| &w.way.exit);
            (&s.area, &s.place, &s.item, way)
        });
        assert_eq!(said.collect::<BTreeSet<_>>().len(), hints::STONES);
        let names: Vec<String> = stones.iter().map(|s| s.name.clone()).collect();
        let stand = area::of_stones(&seed.romfs, &names).unwrap();
        for (stone, here) in stones.iter().zip(&stand) {
            assert!(!here.is_empty(), "{} stands nowhere", stone.name);
            assert!(!here.contains(&stone.area), "{stone:?}");
        }
    }
}

#[test]
fn a_stone_tells_where_a_way_leads() {
    let Some(ways) = written::ways() else {
        return;
    };
    let told: Vec<_> = of_kind(ways, Kind::Door).collect();
    assert_eq!(told.len(), written::TOLD.0);
    for stone in told {
        let way = &stone.way.as_ref().unwrap().way;
        let mut doors = ways.report.entrances.iter();
        let door = doors.find(|d| d.id == way.exit).unwrap();
        assert_eq!(door.dungeon, way.target, "{stone:?}");
    }
}

#[test]
fn a_barren_area_holds_nothing_on_the_way() {
    let Some(ways) = written::ways() else {
        return;
    };
    let told: BTreeSet<&str> = of_kind(ways, Kind::Barren).map(|s| &*s.area).collect();
    let areas = area::of_spots(&ways.romfs, &ways.report.spots).unwrap();
    let all = barren::candidates(&ways.report.spots, &areas);
    // As many as were asked for, or every barren area the seed has.
    assert!(!told.is_empty());
    assert_eq!(told.len(), written::TOLD.1.min(all.len()));
    assert!(told.iter().all(|a| all.iter().any(|c| c.area == *a)));
    let on_the_way = ways.report.spots.iter().filter(|s| s.hero);
    let on_the_way: BTreeSet<&str> = on_the_way.map(|s| &*areas[&s.hash]).collect();
    assert!(!on_the_way.is_empty() && told.is_disjoint(&on_the_way));
    let lines = lines(ways, names::TEXT);
    for stone in of_kind(ways, Kind::Barren) {
        let (said, _) = split(&lines.get(&stone.name).unwrap().unwrap());
        assert!(said.ends_with("hides nothing you need."), "{said}");
    }
    // Nor does a stone send Link there for an item.
    assert!(of_kind(ways, Kind::Item).all(|s| !told.contains(&*s.area)));
}

/// Link can leave every area the stones call barren, all of them at once:
/// no two hold the copies of an item he needs one of.
#[test]
fn the_barren_areas_are_skipped_together() {
    let Some(every) = written::every() else {
        return;
    };
    let told: BTreeSet<&str> = of_kind(every, Kind::Barren).map(|s| &*s.area).collect();
    assert!(told.len() > 1, "{told:?}");
    let (romfs, new_game) = (&every.romfs, &every.new_game);
    let areas = area::of_spots(romfs, &every.report.spots).unwrap();
    let checks = roster::dealt(romfs, new_game).unwrap();
    let (book, ctx) = (Book::load().unwrap(), Ctx::unrolled(new_game));
    let world = World::build(romfs, &book, &ctx, &checks).unwrap();
    let beaten = |skip: &BTreeSet<&str>| {
        let kept = every.report.spots.iter();
        let kept = kept.filter(|s| !skip.contains(&*areas[&s.hash]));
        let at: HashMap<u64, &str> = kept.map(|s| (s.hash, &*s.item)).collect();
        world.beaten(&world.play(&held::start(new_game), &at).have)
    };
    assert!(beaten(&BTreeSet::new()) && beaten(&told), "{told:?}");
}

#[test]
fn a_check_s_name_fits_the_bubble_in_every_language() {
    let Some(ways) = written::ways() else {
        return;
    };
    let archives = text::archives(&ways.romfs).unwrap();
    assert_eq!(archives.len(), 16);
    for rel in archives {
        let lines = lines(ways, &rel);
        for stone in of_kind(ways, Kind::Item) {
            assert!(!stone.place.is_empty(), "{stone:?}");
            let parts = lines.get(&stone.name).unwrap().unwrap();
            let pages = parts.iter().filter_map(|p| match p {
                Part::Text(page) => Some(page.as_str()),
                _ => None,
            });
            let pages: Vec<&str> = pages.collect();
            assert!(pages.len() <= 2, "{rel}: {pages:?}");
            for page in &pages {
                assert!(page.lines().count() <= 2, "{rel}: {page}");
                let widest = page.lines().map(|l| l.chars().count()).max();
                assert!(widest <= Some(50), "{rel}: {page}");
            }
            let all = pages.join(" ").replace('\n', " ");
            assert!(all.contains(&stone.place), "{rel}: {all}");
        }
    }
}

/// Every teller of a seed's hints sets a Bool the seed adds, and the report
/// lists each once.
#[test]
fn each_teller_is_heard_only_with_its_option() {
    let mut most = 0;
    for seed in [written::every(), written::ways(), written::off()]
        .into_iter()
        .flatten()
    {
        let special = &seed.report.special;
        let names: BTreeSet<&str> = special.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names.len(), special.len(), "each teller once");
        let gd = seed.game_data();
        let sets: BTreeSet<String> = (SPECS.iter())
            .map(|s| match s.said {
                Said::In(flow) | Said::At(flow, _) => flow,
            })
            .flat_map(|flow| {
                let flow = seed.flow(flow);
                let sets = flows::events(&flow, SET_BOOL);
                (sets.iter())
                    .filter_map(|(_, p)| flows::param(p, GAME_DATA.get()).map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .collect();
        for line in SPECS.iter().flat_map(|s| s.lines) {
            let (name, flag) = (line.by.name, hints::read_flag(line.by.name));
            let told = names.contains(name);
            assert_eq!(gd.kind_of(&flag) == Some("Bool"), told, "{name}");
            assert_eq!(sets.contains(&flag), told, "{name}");
        }
        most = most.max(special.len());
    }
    if let Some(off) = written::off() {
        assert!(off.report.special.is_empty());
        assert!(most > 15, "{most}");
    }
}
