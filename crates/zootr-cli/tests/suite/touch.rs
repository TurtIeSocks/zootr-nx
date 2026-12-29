//! How Link takes what lies in the world, over the whole dump and a whole
//! seed.

use std::collections::BTreeSet;

use ounce_formats::par_map;
use ounce_romfs::{ActorPack, pack_file, pack_of};
use zootr_content::standins::touch::{BUILT_ON_IT, HANDED, WAIT, fetched, unasked};
use zootr_game::actors::actor_path;
use zootr_game::flags::pack_actors;
use zootr_game::game::dev_dump;
use zootr_game::known::{actor, item};

use crate::written;

/// Nothing in the game waits for A, or stays where it is when a hook meets
/// it, but what a randomizer edits, what the minigames hand over and the
/// silver rupees. No other pack holds the Heart Piece's param.
#[test]
fn every_pickup_of_the_games_that_waits_for_a_is_known() {
    let Some(romfs) = dev_dump() else { return };
    let parent = actor_path(item::OBJ_HEART_PIECE);
    let actors = pack_actors(&romfs).unwrap();
    let read = par_map(&actors, |actor| {
        let pack = ActorPack::load(&romfs, actor).unwrap();
        let named = pack.raw(&actor_path(actor)).is_some();
        let takes = unasked(&pack).unwrap().filter(|_| named);
        let stays = takes.is_some() && !fetched(&pack).unwrap();
        (takes == Some(false), pack.raw(&parent).is_some(), stays)
    });
    let which = |is: fn(&(bool, bool, bool)) -> bool| -> BTreeSet<&str> {
        let both = actors.iter().zip(&read);
        both.filter(|(_, r)| is(r)).map(|(a, _)| &**a).collect()
    };
    let waiting = WAIT.iter().map(|w| w.item).chain(HANDED);
    let waiting: BTreeSet<&str> = waiting.map(|n| n.get()).collect();
    assert_eq!(which(|r| r.0), waiting);
    let mut staying = waiting;
    // A hook brings these back in the vanilla game.
    for held in [item::OBJ_ARROW_FIRE, item::OBJ_HEART_IN_WATER] {
        assert!(staying.remove(held.get()), "{held}");
    }
    staying.extend([
        actor::OBJ_RUPEE_TOKEN_SILVER.get(),
        actor::OBJ_RUPEE_SILVER.get(),
    ]);
    assert_eq!(which(|r| r.2), staying);
    let holding = [item::OBJ_HEART_PIECE].into_iter().chain(BUILT_ON_IT);
    let holding: BTreeSet<&str> = holding.map(|n| n.get()).collect();
    assert_eq!(which(|r| r.1), holding);
}

/// The folder of the file, named for the loose one, that every silver
/// rupee's pack holds.
const SILVER: &str = "Component/Blackboard/BlackboardInfo/";

/// Every pickup a seed writes is taken by a touch and fetched, but for what
/// the minigames hand over. The game's silver rupees are only touched: no
/// hook carries one, and a shuffled one's spot holds a stand-in.
#[test]
fn every_pickup_a_seed_writes_is_taken_by_a_touch_and_fetched() {
    let Some(every) = written::every() else {
        return;
    };
    let silver = format!("{SILVER}{}.", actor::OBJ_RUPEE_SILVER.get());
    let mut pickups = 0;
    let mut wrong = Vec::new();
    for name in every.paths().filter_map(pack_of) {
        let pack = every.pack(name);
        let Some(touched) = unasked(&pack).unwrap() else {
            continue;
        };
        if HANDED.iter().any(|h| h.get() == name) {
            continue;
        }
        let is_silver = pack.files().iter().any(|f| f.starts_with(&silver));
        if !(touched && (is_silver || fetched(&pack).unwrap())) {
            wrong.push(name);
        }
        pickups += 1;
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(pickups > WAIT.len(), "{pickups}");
    for waits in &WAIT {
        assert!(every.wrote(&pack_file(waits.item)), "{}", waits.item);
    }
}

/// A game that's no randomizer keeps the game's own pickups.
#[test]
fn with_nothing_shuffled_the_pickups_stay_the_games() {
    let Some(off) = written::off() else { return };
    assert!(!off.new_game.randomized);
    for waits in &WAIT {
        assert!(!off.wrote(&pack_file(waits.item)), "{}", waits.item);
    }
}
