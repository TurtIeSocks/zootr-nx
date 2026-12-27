use std::collections::{BTreeMap, HashMap};

use oot_api::Check;
use zootr_edits::pool;
use zootr_game::known::map::BOTTOM_OF_THE_WELL;
use zootr_game::progress::Run;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::foes;
use zootr_ids::living::SOULS;
use zootr_ids::settings::{
    DungeonKeys, KeyRings, NewGame, Setting, Settings, SilverRupees, favorites,
};
use zootr_logic::logic::spend::Sim;
use zootr_logic::{keys, rules};
use zootr_seed::fill::fill;
use zootr_seed::shuffle::{self, Fixed};

use super::*;

/// With the silver rupees in pouches, the way from the Spirit Temple's
/// hand room out to the Silver Gauntlets ledge asks the sun block
/// room's pouch, a need code adds with no words: a gate. Holding every
/// item and each count of every dungeon's keys, the sim lets Link
/// stand where logic gives him a check, through such a gate too. A check
/// the Water Temple gives at several water levels is his at any one.
#[test]
fn the_sim_lets_link_through_a_gate_he_meets() {
    if no_names() {
        return;
    }
    let settings = Settings::from([
        (Setting::Keys, DungeonKeys::Anywhere.into()),
        (Setting::SilverRupees, SilverRupees::Pouches.into()),
    ]);
    let settings = favorites::randomizer_and(settings);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let ctx = Ctx::unrolled(&new_game);
    let checks = dealt(&new_game);
    let book = Book::built_in().unwrap();
    let world = built(&ctx, &checks);
    let sim = Sim::new(&world, book, &ctx).unwrap();
    let all = all_of(&new_game, &checks);
    let dungeons = keys::DUNGEONS;
    // One more than its locks too: a dungeon with a spare key deals it.
    let most = dungeons.map(|d| d.keys()).into_iter().max().unwrap() + 1;
    let mut lost = Vec::new();
    for k in 0..=most {
        let mut have = all.clone();
        for d in dungeons {
            have.items
                .insert(keys::ring(d).to_string(), k.min(d.keys() + 1));
        }
        let (_play, [_, gate]) = sim.play(&world, &have, &HashMap::new()).unwrap();
        let have = world.play(&have, &HashMap::new()).have;
        let seen = world.seen(&have);
        let mut given: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for l in &world.locations {
            let era = world.places[l.place].1;
            if seen[l.place] && l.need.met(&have, era) {
                given.entry((l.hash, era)).or_default().push(l.place);
            }
        }
        for ((hash, _), places) in given {
            if !places.iter().any(|&p| gate[p]) {
                let name = Book::name(hash).unwrap_or("?");
                let at: Vec<_> = places.iter().map(|&p| &world.places[p]).collect();
                lost.push(format!("{k} keys: {name} at {at:?}"));
            }
        }
    }
    lost.dedup();
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}

/// The sim asks a fight what logic does: with one enemy's soul missing
/// and all else in his bags, it stands Link nowhere logic doesn't.
#[test]
fn the_sim_waits_for_a_soul_where_logic_does() {
    if no_names() {
        return;
    }
    let mut settings = Settings::from([(Setting::Keys, DungeonKeys::Anywhere.into())]);
    settings.extend(foes::SETTINGS.map(|s| (s, true.into())));
    let settings = favorites::randomizer_and(settings);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let ctx = Ctx::unrolled(&new_game);
    let checks = dealt(&new_game);
    let world = built(&ctx, &checks);
    let sim = Sim::new(&world, Book::built_in().unwrap(), &ctx).unwrap();
    let mut wrong = Vec::new();
    for soul in SOULS.iter().filter(|s| s.shuffled(&new_game)) {
        let mut have = all_of(&new_game, &checks);
        let others = pool::added(&new_game);
        let others = others.iter().filter(|i| *i != soul.actor);
        others.for_each(|i| have.add(i));
        let (_play, [stands, _]) = sim.play(&world, &have, &HashMap::new()).unwrap();
        let seen = world.seen(&world.play(&have, &HashMap::new()).have);
        let past = (0..stands.len()).filter(|&p| stands[p] && !seen[p]);
        wrong.extend(past.map(|p| format!("{}: {:?}", soul.english, world.places[p])));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A Bottom of the Well token in room 5, the skulltula cell, behind
/// one of the well's three locks.
const CELL_TOKEN: u64 = Check::BotWB1GSWestInnerRoom.hash();

/// With one key, the worst player can spend it on the main hall's
/// side door and leave the skulltula cell locked. A seed whose logic
/// asks one key there and hides an item Ganondorf needs in the cell
/// passes logic and fails the sim, which passes with the second key.
#[test]
fn a_count_a_bad_order_breaks_fails_the_sim_and_the_right_count_passes() {
    if no_names() {
        return;
    }
    let settings = Settings::from([(Setting::Keys, DungeonKeys::Anywhere.into())]);
    let settings = favorites::randomizer_and(settings);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let ctx = Ctx::unrolled(&new_game);
    let world_of = |book: &Book| built_by(book, &ctx, every_check());
    let mut book = Book::load().unwrap();
    let world = world_of(&book);
    let sim = Sim::new(&world, &book, &ctx).unwrap();
    let ring = keys::ring(Dungeon::BottomOfTheWell);
    let mut all = all_of(&new_game, every_check());
    all.items.remove(ring.get());
    // The first item by name that no source gives, without which Link
    // can't win.
    let given = |i: &String| world.sources.iter().any(|s| s.item == *i);
    let mut names: Vec<String> = all.items.keys().filter(|i| !given(i)).cloned().collect();
    names.sort();
    let needed = names.into_iter().find(|i| {
        let mut less = all.clone();
        less.items.remove(i);
        !world.beaten(&world.play(&less, &HashMap::new()).have)
    });
    let needed = needed.expect("an item Ganondorf needs");
    all.items.remove(&needed);
    let at = HashMap::from([(CELL_TOKEN, needed.as_str())]);
    let with = |keys: u32| {
        let mut have = all.clone();
        have.items.insert(ring.to_string(), keys);
        have
    };
    let stuck = |world: &World, keys: u32| {
        let logic = world.play(&with(keys), &at);
        assert!(world.beaten(&logic.have), "logic beats it");
        sim.stuck(world, &with(keys), &at, &logic)
    };
    assert!(!world.beaten(&world.play(&with(1), &at).have));
    assert_eq!(stuck(&world, 2), None);

    let well = (book.places.iter_mut())
        .find(|p| p.rooms.as_deref() == Some(BOTTOM_OF_THE_WELL.get()))
        .unwrap();
    let cell = well.keys.iter_mut().find(|r| r.part == "5").unwrap();
    cell.expr = rules::parse("keys:bottom-of-the-well:1").unwrap();
    let loose = world_of(&book);
    let why = stuck(&loose, 1).expect("the sim finds it stuck");
    assert!(why.contains("BotW B1 GS West Inner Room"), "{why}");
    // Where logic and the sim part ways: the cell, shut by the hall's door.
    let spent = "Bottom of the Well with 1 of its 2 keys, the door from 1 to 1k first: ";
    assert!(why.contains(spent), "{why}");
}

/// The seeds [`fills`] fills in each key mode.
const SEEDS: u64 = 10;

/// Fills [`SEEDS`] Randomizer seeds with the small keys dealt as `keys` and `rings`
/// and the sim in the fill. `each` gets a seed's number, why the sim
/// threw out each try before the one the fill returned, and what the sim
/// finds stuck in that one.
fn fills(keys: DungeonKeys, rings: KeyRings, mut each: impl FnMut(u64, &[String], Option<String>)) {
    let settings = Settings::from([
        (Setting::Keys, keys.into()),
        (Setting::KeyRings, rings.into()),
    ]);
    let settings = favorites::randomizer_and(settings);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let ctx = Ctx::unrolled(&new_game);
    let checks = dealt(&new_game);
    let world = built(&ctx, &checks);
    let sim = Sim::new(&world, Book::built_in().unwrap(), &ctx).unwrap();
    let (fixed, run, start) = (Fixed::new(), Run::silent(), held::start(&new_game));
    for seed in 1..=SEEDS {
        let deal = shuffle::deal(&checks, &fixed, &new_game).unwrap();
        let filled = fill(&world, Some(&sim), &checks, deal, seed, &new_game, &run).unwrap();
        let stuck = sim.stuck(&world, &start, &filled.at, &filled.play);
        each(seed, &filled.stuck, stuck);
    }
}

/// In Vanilla each key lies in its own chest, and a shuffle can still
/// hand Link a dungeon before the items that keep a bad spender out of
/// trouble there. The fill throws such a try out, as in every key mode:
/// the play of each seed it returns passes the sim.
#[test]
fn a_vanilla_seed_the_fill_returns_passes_the_sim() {
    if no_names() {
        return;
    }
    fills(DungeonKeys::Vanilla, KeyRings::Off, |seed, _, stuck| {
        assert_eq!(stuck, None, "seed {seed}");
    });
}

/// With the keys dealt, the rules alone keep a bad spender out of
/// trouble: each asks the keys its part needs in the worst order. So
/// the sim throws out no try, and a try it does throw out is a rule that
/// asks too few.
#[test]
fn a_seed_with_its_keys_dealt_fills_with_no_try_thrown_out() {
    if no_names() {
        return;
    }
    let dealt = [
        (DungeonKeys::Anywhere, KeyRings::Off),
        (DungeonKeys::Anywhere, KeyRings::On),
        (DungeonKeys::Anywhere, KeyRings::Random),
        (DungeonKeys::Start, KeyRings::Off),
    ];
    for (keys, rings) in dealt {
        fills(keys, rings, |seed, thrown, stuck| {
            assert!(
                thrown.is_empty(),
                "{keys:?} {rings:?}, seed {seed}: {thrown:?}"
            );
            assert_eq!(stuck, None, "{keys:?} {rings:?}, seed {seed}");
        });
    }
}
