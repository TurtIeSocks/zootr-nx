//! A seed with Merge Child and Adult Checks on: each spot the ages both have
//! a copy of is one check, whichever copy gives it.

use std::collections::{BTreeMap, HashMap, HashSet};

use ounce_formats::murmur3;
use zootr_content::marks::marked_actor;
use zootr_edits::enemies::shuffle;
use zootr_edits::pickups::seats;
use zootr_edits::spots::Spot as Row;
use zootr_edits::{picked, signs};
use zootr_game::{checks, world};
use zootr_hook::Spot;
use zootr_logic::holders::links::Links;
use zootr_logic::holders::pickups::RUPEE_TREE;
use zootr_logic::holders::{fairies, fish, pickups, roster};
use zootr_seed::tracker::{Flag, Tracker};

use crate::written::{self, Mod, placed};

/// The seed's own Bools for the check `hash`, held by `holder`.
fn bools(holder: &str, hash: u64) -> Vec<String> {
    let kinds = [signs::flag_at, fish::flag_at, fairies::flag_at];
    match kinds.iter().find_map(|flag| flag(holder, hash)) {
        Some(flag) => vec![flag],
        None => vec![picked::flag(hash), picked::known_flag(hash)],
    }
}

/// A copy the setting folds into a check, and the maps each stands in.
struct Pair {
    main: u64,
    copy: u64,
    main_file: String,
    copy_file: String,
    holder: String,
}

fn pairs(seed: &Mod) -> Vec<Pair> {
    let links = Links::of(&seed.new_game);
    let dealt = roster::dealt(&seed.romfs, &seed.new_game).unwrap();
    let files: HashMap<u64, &str> = (dealt.iter())
        .map(|c| (c.placement(), c.file.as_str()))
        .collect();
    (dealt.iter())
        .filter(|c| links.folded(c.placement()) != c.placement())
        .map(|c| Pair {
            main: c.hash,
            copy: c.placement(),
            main_file: files[&c.hash].to_owned(),
            copy_file: c.file.clone(),
            holder: c.holder.clone(),
        })
        .collect()
}

#[test]
fn each_spot_both_ages_have_is_dealt_once() {
    let Some(seed) = written::merged() else {
        return;
    };
    let pairs = pairs(seed);
    assert_eq!(pairs.len(), 513);
    let mut dealt = HashSet::new();
    for spot in &seed.report.spots {
        assert!(dealt.insert(spot.hash), "{} twice", spot.name());
    }
    for p in &pairs {
        assert!(dealt.contains(&p.main), "{} isn't dealt", p.main);
        assert!(!dealt.contains(&p.copy), "{} is dealt", p.copy);
    }
}

/// The hook ticks the check whichever copy's drop, fairy or fish Link takes,
/// and a taken check stands neither copy up again.
#[test]
fn both_copies_tick_their_one_check() {
    let Some(seed) = written::merged() else {
        return;
    };
    let gd = seed.game_data();
    let mut spots: HashMap<u64, Vec<Spot>> = HashMap::new();
    for s in seed.spots() {
        spots.entry(s.placed).or_default().push(s);
    }
    let mut docs = BTreeMap::new();
    let mut gate = |file: &str, hash| {
        let doc = (docs.entry(file.to_owned())).or_insert_with(|| seed.byml(file));
        // A stone sign's marked look stands under a hash of its own.
        let mut hashes = checks::actors(&doc.root).unwrap().iter();
        let stands = match hashes.any(|a| checks::hash_of(a) == Some(signs::marked(hash))) {
            true => signs::marked(hash),
            false => hash,
        };
        world::presence_of(placed(doc, stands)).map(|p| p.flag)
    };
    let (mut ticked, mut seated, mut read) = (0, 0, 0);
    for p in pairs(seed) {
        let at = |hash| spots.get(&hash).map(|s| (s[0].flag, s[0].known, s[0].held));
        if signs::is_holder(&p.holder) {
            let main = gate(&p.main_file, p.main);
            assert_eq!(main, signs::flag_at(&p.holder, p.main));
            // One a quest puts up or takes down waits on that too.
            let own = checks::load_banc(&seed.romfs, &p.copy_file).unwrap();
            let own = world::presence_of(placed(&own, p.copy)).map(|_| signs::shown(p.copy));
            assert_eq!(gate(&p.copy_file, p.copy), own.or(main), "sign {}", p.copy);
            read += 1;
        } else if seats::places(&p.holder) {
            // One seat, in both ages' maps.
            for file in [&p.main_file, &p.copy_file] {
                gate(file, seats::seat(p.main, 0));
            }
            assert!(at(seats::seat(p.main, 0)).is_some(), "rock {}", p.copy);
            seated += 1;
        } else {
            assert!(at(p.main).is_some(), "{} has no spot", p.main);
            // The child's Blue Rupee tree has no twin to hold back: its
            // module swaps it, by the same picked flag.
            if RUPEE_TREE == p.main {
                assert_eq!(at(p.main).unwrap().0, at(p.copy).unwrap().0);
            } else {
                assert_eq!(at(p.main), at(p.copy), "{} {}", p.holder, p.copy);
            }
            ticked += 1;
        }
        for own in bools(&p.holder, p.copy) {
            assert_eq!(gd.kind_of(&own), None, "{own}");
        }
    }
    assert_eq!((ticked, seated, read), (513 - 21 - 53, 21, 53));
}

/// The tracker ticks each by a Bool of the seed's own: a pickup lying in the
/// open has a key for each copy, and neither tells of the other.
#[test]
fn the_tracker_reads_one_bool_for_both_copies() {
    let Some(seed) = written::merged() else {
        return;
    };
    let gd = seed.game_data();
    let tracker = Tracker::new(&gd, &seed.report.spots).unwrap();
    let loose: HashSet<u64> = (pickups::LOOSE.checks(&seed.romfs).unwrap().iter())
        .map(|c| c.hash)
        .collect();
    let mut open = 0;
    for p in pairs(seed) {
        let row: &Row = (seed.report.spots.iter())
            .find(|s| s.hash == p.main)
            .unwrap();
        assert!(row.shared);
        let Some(Flag::Bool(flag)) = tracker.flag(p.main) else {
            panic!("{} by its own key", row.name());
        };
        let own = murmur3(&bools(&p.holder, p.main)[0]);
        assert_eq!(flag, own, "{}", row.name());
        open += usize::from(loose.contains(&p.main));
    }
    assert_eq!(open, 7);
}

/// A map never holds two copies of one check, but the Spirit Temple's lobby,
/// whose one map has a pot for each age.
#[test]
fn a_map_places_a_check_once() {
    let Some(seed) = written::merged() else {
        return;
    };
    let links = Links::of(&seed.new_game);
    let mut twice = Vec::new();
    for file in checks::banc_files(&seed.romfs).unwrap() {
        if !seed.wrote(&file) {
            continue;
        }
        let doc = seed.byml(&file);
        let mut here = HashSet::new();
        for hash in (checks::actors(&doc.root).unwrap().iter()).filter_map(checks::hash_of) {
            if links.merges(hash) && !here.insert(links.main(hash)) {
                twice.push(file.clone());
            }
        }
    }
    assert_eq!(twice.len(), 4, "{twice:?}");
    assert!(twice.iter().all(|f| f.contains("Spirit")), "{twice:?}");
}

/// Shuffled, each grass shrub that holds a check stands as its marked copy,
/// whose pack the seed wrote: the gold look is how a player tells a shuffled
/// shrub from the plain one that stands beside it.
#[test]
fn every_shuffled_grass_stands_gold() {
    let Some(seed) = written::every() else {
        return;
    };
    let held = pickups::GRASS.checks(&seed.romfs).unwrap();
    let plain: Vec<(u64, String, String)> = held
        .iter()
        .filter_map(|c| {
            let gold = marked_actor(&c.holder)?;
            let stands =
                checks::str_field(placed(&seed.byml(&c.file), c.hash), checks::GYAML)?.to_owned();
            let wrote = seed.wrote(&format!("Pack/Actor/{gold}.pack.zs"));
            (stands != gold || !wrote).then(|| (c.hash, c.holder.clone(), stands))
        })
        .collect();
    assert!(held.len() > 100, "{}", held.len());
    assert!(plain.is_empty(), "{plain:?}");
}

/// Shuffled, an enemy that holds a check stands as the marked copy of the
/// kind drawn, and its twin as that kind.
#[test]
fn a_shuffled_enemy_keeps_its_check() {
    let Some(seed) = written::merged() else {
        return;
    };
    let mut held = pickups::watched(&seed.romfs).unwrap();
    held.retain(pickups::foes::holds);
    let drawn = shuffle::draw(&seed.romfs, &seed.new_game).unwrap();
    let links = Links::of(&seed.new_game);
    let mut moved = 0;
    for holder in picked::holders(&held, &HashMap::new(), links) {
        let Some(kind) = drawn.get(&holder.hash) else {
            continue;
        };
        let file = &held.iter().find(|c| c.hash == holder.hash).unwrap().file;
        let doc = seed.byml(file);
        let actors = checks::actors(&doc.root).unwrap();
        let stands = |hash: u64| {
            let placed = actors.iter().find(|a| checks::hash_of(a) == Some(hash));
            checks::str_field(placed.unwrap(), checks::GYAML).map(str::to_owned)
        };
        let marked = marked_actor(kind).unwrap();
        assert!(
            seed.wrote(&format!("Pack/Actor/{marked}.pack.zs")),
            "{marked}"
        );
        assert_eq!(stands(holder.hash), Some(marked), "{}", holder.hash);
        if let Some(twin) = holder.twin() {
            assert_eq!(stands(twin).as_ref(), Some(kind), "{}", holder.hash);
        }
        moved += 1;
    }
    assert!(moved > 250, "{moved}");
}
