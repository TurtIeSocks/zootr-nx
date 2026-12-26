use std::collections::HashMap;

use ounce_formats::{EntryPoint, EventKind, Flowchart, Value};

use super::edits::{edits, plain};
use super::placements::{seller, sells};
use super::sales::{run_into, secret};
use super::*;
use crate::checks::Dropped;
use crate::flows::{
    self, ACTOR as ACTOR_PARAM, GAME_DATA, IN_POUCH, IS_BOOL, IS_STRING, PAY, Rewrites, SET_STRING,
    WAIT_PAID, calls, events, held, held_at, param, reachable, running_on,
};
use crate::game::dev_dump;
use crate::known::field::VALUE;
use crate::known::{ItemName, area, field, flag, item};
use crate::prices::{Asking, Prices, Pricing};
use crate::settings::Scrubs;

/// Every scrub dealt, as the tests below mean it.
const ALL: Scrubs = Scrubs::All;

const KOKIRI: usize = 0;
const LW_STICKS: usize = 1;
const LW_NUTS: usize = 2;
const DMC_HEART: usize = 3;
const HF_HEART: usize = 4;
const HF_BOMBS: usize = 7;
/// A price no spot asks in the vanilla game, so a sale at it shows the
/// setting took.
const PRICE_SET: i32 = 25;

/// The index consts point at the spots they're named for, so a spot added
/// to the table can't move them onto another.
#[test]
fn the_test_spots_are_the_ones_named() {
    let spots = [
        (KOKIRI, area::KOKIRI_FOREST, "sticks"),
        (LW_STICKS, area::LOST_WOOD, "sticks"),
        (LW_NUTS, area::LOST_WOOD, "nuts"),
        (DMC_HEART, area::DEATH_MOUNTAIN_CRATER, "heart piece"),
        (HF_HEART, area::HYRULE_FIELD, "heart piece"),
        (HF_BOMBS, area::HYRULE_FIELD, "bombs"),
    ];
    for (at, area, name) in spots {
        let s = &SCRUBS[at];
        assert!(s.area == area && s.name == name, "{at}: {}", s.name);
    }
}

fn drops(at: &[(usize, impl AsRef<str>)]) -> HashMap<u64, Dropped> {
    at.iter()
        .map(|(s, item)| {
            (
                SCRUBS[*s].hash(),
                Dropped::from(ItemName::of(item.as_ref())),
            )
        })
        .collect()
}

/// The questions the chains ask.
fn model(romfs: &ounce_romfs::Romfs) -> crate::gifts::levels::Asks {
    let flows = crate::events::Flows::shared(romfs).unwrap();
    crate::gifts::levels::model(&flows).unwrap()
}

/// The flow before and after `write` with progressive items on, or `None`
/// without a dump.
fn written(at: &[(usize, impl AsRef<str>)]) -> Option<(Flowchart, Flowchart)> {
    written_at(at, Asking::new(Prices::fixed(PRICE_SET), 0))
}

/// `written`, with the scrubs asking `scrubs`.
fn written_at(at: &[(usize, impl AsRef<str>)], scrubs: Asking) -> Option<(Flowchart, Flowchart)> {
    written_after(at, scrubs, |_| ())
}

/// `written_at`, over what `first` rewrites.
fn written_after(
    at: &[(usize, impl AsRef<str>)],
    scrubs: Asking,
    first: impl FnOnce(&mut Rewrites),
) -> Option<(Flowchart, Flowchart)> {
    let romfs = dev_dump()?;
    let parse = |data: &[u8]| Flowchart::parse(data).unwrap().unwrap();
    let before = parse(&romfs.read(&flows::rel(FLOW)).unwrap());
    let mut rewrites = Rewrites::new(&romfs);
    first(&mut rewrites);
    let model = model(&romfs);
    let level = Level {
        model: &model,
        lines: crate::progressive::Lines::climbing(),
    };
    write(&mut rewrites, &drops(at), ALL, scrubs, level).unwrap();
    Some((before, parse(&rewrites[&flows::rel(FLOW)])))
}

fn head(flow: &Flowchart) -> u16 {
    let compares = running_on(flow, IS_STRING, GAME_DATA, TEMP);
    let heads = running_on(flow, IS_STRING, VALUE, HEAD);
    heads.into_iter().find(|e| compares.contains(e)).unwrap()
}

/// What the pouch root's chain sells `item` as: the call's item and price.
fn branch(flow: &Flowchart, item: &ItemName) -> Option<String> {
    let compares = running_on(flow, IS_STRING, GAME_DATA, TEMP);
    let root = reachable(flow, ROOT).unwrap();
    let hit = running_on(flow, IS_STRING, VALUE, item)
        .into_iter()
        .find(|e| compares.contains(e) && root.contains(e))?;
    let at = flow.case(hit, EventKind::YES).unwrap();
    let EventKind::SubFlow { params, .. } = &flow.events[at as usize].kind else {
        panic!("{item} doesn't sell")
    };
    let p = |k| param(params, k).map_or(String::new(), str::to_owned);
    let price = held(params, PRICE_PARAM).unwrap();
    assert_eq!(p(SELLER), seller(item), "{item}");
    Some(format!("{} {:?}", p(field::ACTOR_NAME), price))
}

/// The price spot `spot`'s talk passes the pouch root, selling `item`.
fn passed(flow: &Flowchart, spot: usize, item: &ItemName) -> Option<Value> {
    let entry = reachable(flow, &sells(&SCRUBS[spot], item)).unwrap();
    entry
        .into_iter()
        .find_map(|e| match &flow.events[e as usize].kind {
            EventKind::SubFlow {
                entry_point,
                params,
                ..
            } if entry_point == ROOT => held(params, PRICE_PARAM).cloned(),
            _ => None,
        })
}

/// What a shared sale asks: the price the spot's talk passed.
const ASKED: &str = "Argument(\"Price\")";

#[test]
fn a_changed_pouch_scrub_sells_its_item_ahead_of_the_vanilla_chain() {
    let Some((before, after)) = written(&[(KOKIRI, item::BOOMERANG)]) else {
        return;
    };
    let sold = branch(&after, item::BOOMERANG).unwrap();
    assert_eq!(sold, format!("{} {ASKED}", item::BOOMERANG));
    let price = passed(&after, KOKIRI, item::BOOMERANG);
    assert_eq!(price, Some(Value::Int(vec![PRICE_SET])));
    assert_eq!(head(&after), head(&before));
    let root = reachable(&after, ROOT).unwrap();
    assert!(root.contains(&head(&after)), "vanilla chain cut off");
    let vanilla = running_on(&after, IS_STRING, GAME_DATA, TEMP);
    for e in [
        head(&after),
        after.case(head(&after), EventKind::NO).unwrap(),
    ] {
        assert!(vanilla.contains(&e) && root.contains(&e));
    }
}

const SONG: &ItemName = item::MELODY_SUN_SONG;
const MEDAL: &ItemName = item::MEDAL_WATER;
const STONE: &ItemName = item::STONE_FIRE;

/// The bag settings hold back what the undealt scrubs sell, never a check:
/// a scrub dealt a bag still sells it to a Link with none. Ours is the
/// compare the pouch root asks first, ahead of the vanilla chain.
#[test]
fn a_dealt_scrub_sells_its_bag_whatever_link_has() {
    let price = || Asking::new(Prices::fixed(PRICE_SET), 0);
    let hold = |r: &mut Rewrites| bags::write(r, true, true).unwrap();
    let full = format!("{}:{}", *TEXT, field::ENEMY_SCRUB_BUSINESS_COMMON_004);
    for (at, bag) in [
        (LW_STICKS, item::STICK_BAG_MEDIUM),
        (LW_NUTS, item::NUT_BAG_MEDIUM),
    ] {
        let Some((_, flow)) = written_after(&[(at, bag)], price(), hold) else {
            return;
        };
        let compares = running_on(&flow, IS_STRING, VALUE, bag);
        let ours = compares.into_iter().max().unwrap();
        let mut on = vec![flow.case(ours, EventKind::YES).unwrap()];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(e) = on.pop() {
            if seen.insert(e) {
                on.extend(flow.events[e as usize].kind.after());
            }
        }
        let refusals = flows::talking(&flow, |said| said == full);
        assert!(!refusals.is_empty());
        assert!(!refusals.iter().any(|e| seen.contains(e)), "{bag} refused");
        assert!(calls(&flow, ONE_TIME).iter().any(|e| seen.contains(e)));
    }
}

fn entry_of<'a>(flow: &'a Flowchart, name: &str) -> &'a EntryPoint {
    flow.entry(name).expect(name)
}

/// A pair of names as text, to read against what the flow runs.
fn texts<'a>(what: (&'a ActorName, &'a EntryName)) -> (&'a str, &'a str) {
    (what.0.get(), what.1.get())
}

/// What an action runs, as the actor's name and the action's.
fn action_of(flow: &Flowchart, e: u16) -> (&str, &str) {
    match &flow.events[e as usize].kind {
        EventKind::Action { actor, action, .. } => {
            let actor = flow.actor_of(*actor);
            (&actor.name, &actor.actions[*action as usize])
        }
        other => panic!("{other:?} isn't an action"),
    }
}

/// The calls `entry` makes into other flows, as `FLOW::ENTRY`.
fn called(flow: &Flowchart, entry: &str) -> Vec<String> {
    let reached = reachable(flow, entry).unwrap();
    let calls = reached
        .iter()
        .filter_map(|&e| match &flow.events[e as usize].kind {
            EventKind::SubFlow {
                flowchart,
                entry_point,
                ..
            } if !flowchart.is_empty() => Some(format!("{flowchart}::{entry_point}")),
            _ => None,
        });
    calls.collect()
}

/// Where the pouch root's compare for `item` goes on a match.
fn sale(flow: &Flowchart, item: &ItemName) -> u16 {
    let compares = running_on(flow, IS_STRING, GAME_DATA, TEMP);
    let root = reachable(flow, ROOT).unwrap();
    let hit = running_on(flow, IS_STRING, VALUE, item)
        .into_iter()
        .find(|e| compares.contains(e) && root.contains(e))
        .unwrap();
    flow.case(hit, EventKind::YES).unwrap()
}

/// Every sale call reachable from `at`, as its item and seller line.
fn sales_from(flow: &Flowchart, at: u16) -> Vec<(String, String)> {
    let reached = flows::reachable_from(flow, Some(at));
    let mut sales: Vec<_> = (reached.into_iter())
        .filter_map(|e| match &flow.events[e as usize].kind {
            EventKind::SubFlow { params, .. } => {
                let p = |k| param(params, k).map(str::to_owned);
                Some((p(field::ACTOR_NAME)?, p(SELLER)?))
            }
            _ => None,
        })
        .collect();
    sales.sort();
    sales.dedup();
    sales
}

/// Whether `e` asks the pouch for `item`.
fn asks_for(flow: &Flowchart, e: u16, item: &ItemName) -> bool {
    let asks = events(flow, IN_POUCH).into_iter().any(|(at, _)| at == e);
    asks && held_at(flow, e, ACTOR_PARAM).and_then(Value::as_str) == Some(item)
}

#[test]
fn a_plain_item_sells_through_the_rupee_deduction_and_the_plain_grant() {
    for item in [SONG, MEDAL, STONE] {
        let Some((before, after)) = written(&[(LW_NUTS, item)]) else {
            return;
        };
        let call = sale(&after, item);
        let EventKind::SubFlow { entry_point, .. } = &after.events[call as usize].kind else {
            panic!("{item} doesn't sell")
        };
        assert_eq!(entry_point, PLAIN_ONE_TIME);
        let named = |key| held_at(&after, call, key).and_then(Value::as_str);
        assert_eq!(named(field::ACTOR_NAME), Some(item.get()));
        // The price the spot's talk passed.
        assert_eq!(
            held_at(&after, call, PRICE_PARAM),
            Some(&Value::Argument(PRICE_PARAM.into()))
        );
        assert_eq!(named(SELLER), Some(seller(item).as_str()));

        // The copy takes the rupees, waits for the count, then grants by
        // the sale's own `ActorName`, and never shows the item in hand.
        let show = format!("{SHOW_FLOW}::{SHOW}");
        assert_eq!(
            called(&after, PLAIN_ONE_TIME),
            [format!("{}::{}", GRANT.0, GRANT.1)]
        );
        assert!(called(&after, ONE_TIME).contains(&show));
        let reached = reachable(&after, PLAIN_ONE_TIME).unwrap();
        let pay = events(&after, PAY);
        let pay: Vec<_> = pay.iter().filter(|(e, _)| reached.contains(e)).collect();
        let [(pay, _)] = pay[..] else {
            panic!("{pay:?}")
        };
        let wait = after.next(*pay).unwrap();
        let grant = after.next(wait).unwrap();
        assert_eq!(action_of(&after, wait), texts(WAIT_PAID));
        let by = held_at(&after, grant, field::ACTOR_NAME);
        assert_eq!(by, Some(&Value::Argument(field::ACTOR_NAME.to_string())));
        assert_eq!(
            held_at(&after, *pay, GAME_DATA).and_then(Value::as_str),
            Some(PRICE.get())
        );

        // The vanilla sale is untouched. The copy has its own argument
        // actor, so its events never talk through the original's.
        assert_eq!(entry_of(&after, ONE_TIME), entry_of(&before, ONE_TIME));
        let at = |name: &str| after.entry_points.iter().position(|e| e.name == name);
        let argument = |name: &str| {
            let at = at(name).map(|i| i as u16);
            after
                .actors
                .iter()
                .position(|a| a.argument_entry == at && at.is_some())
        };
        let (old, new) = (
            argument(ONE_TIME).unwrap(),
            argument(PLAIN_ONE_TIME).unwrap(),
        );
        assert_ne!(old, new);
        for e in reached {
            if let EventKind::Action { actor, .. } | EventKind::Switch { actor, .. } =
                &after.events[e as usize].kind
            {
                assert_ne!(*actor as usize, old, "event {e}");
            }
        }
    }
}

#[test]
fn a_plain_pouch_spot_names_the_item_after_reading_the_placement() {
    let Some((before, after)) = written(&[(LW_NUTS, SONG)]) else {
        return;
    };
    let nuts = &SCRUBS[LW_NUTS];
    // The placement keeps the item it came with and runs its own entry,
    // so the talk starts the way every other scrub's does.
    let fields = fields(&drops(&[(LW_NUTS, SONG)]), ALL);
    for h in nuts.hashes() {
        assert!(fields.contains(&format!("{h}.Dynamic.{ITEM}={}", nuts.item)));
        let entry = sells(nuts, SONG);
        assert!(fields.contains(&format!("{h}.Dynamic.{TALK}={entry}")));
        assert!(
            !fields
                .iter()
                .any(|f| f.starts_with(&format!("{h}.Dynamic.{ATTACKED}")))
        );
    }
    // The entry sets the item, then runs the vanilla entry's call, then
    // the spot's own sold flag.
    let main = entry_of(&after, &sells(nuts, SONG)).main.unwrap();
    assert_eq!(action_of(&after, main), texts(SET_STRING));
    assert_eq!(
        held_at(&after, main, GAME_DATA).and_then(Value::as_str),
        Some(SELECTED.get())
    );
    assert_eq!(
        held_at(&after, main, VALUE).and_then(Value::as_str),
        Some(SONG.get())
    );
    let call = after.next(main).unwrap();
    let vanilla = entry_of(&before, nuts.talk).main.unwrap();
    let EventKind::SubFlow { entry_point, .. } = &after.events[call as usize].kind else {
        panic!("no call")
    };
    assert_eq!(entry_point, ROOT);
    assert_eq!(
        held_at(&after, call, "Greeting_00"),
        held_at(&before, vanilla, "Greeting_00")
    );
    assert_eq!(sold_flag(&after, call), nuts.flag());
    // After the talk reads the placement, the item set there goes into
    // `TEMP`, and is cleared. With none set the talk carries on as before.
    let reads = events(&before, WRITE_ITEM);
    let read = reads
        .iter()
        .find(|(e, _)| reachable(&before, ROOT).unwrap().contains(e));
    let read = read.unwrap().0;
    let carry_on = before.next(read).unwrap();
    let compare = after.next(read).unwrap();
    assert_eq!(
        held_at(&after, compare, GAME_DATA).and_then(Value::as_str),
        Some(SELECTED.get())
    );
    assert_eq!(
        held_at(&after, compare, VALUE).and_then(Value::as_str),
        Some(SONG.get())
    );
    assert_eq!(after.case(compare, EventKind::NO).unwrap(), carry_on);
    let set = after.case(compare, EventKind::YES).unwrap();
    assert_eq!(action_of(&after, set), texts(SET_STRING));
    assert_eq!(
        held_at(&after, set, GAME_DATA).and_then(Value::as_str),
        Some(TEMP.get())
    );
    assert_eq!(
        held_at(&after, set, VALUE).and_then(Value::as_str),
        Some(SONG.get())
    );
    let clear = after.next(set).unwrap();
    assert_eq!(
        held_at(&after, clear, GAME_DATA).and_then(Value::as_str),
        Some(SELECTED.get())
    );
    assert_eq!(
        held_at(&after, clear, VALUE).and_then(Value::as_str),
        Some("")
    );
    assert_eq!(after.next(clear), Some(carry_on));
}

#[test]
fn every_spot_can_sell_a_plain_item_at_once() {
    let items = [SONG, MEDAL, STONE, item::MEDAL_FIRE];
    let at: Vec<_> = (0..SCRUBS.len()).map(|s| (s, items[s % 4])).collect();
    let Some((_, after)) = written(&at) else {
        return;
    };
    for &(s, item) in &at {
        let spot = &SCRUBS[s];
        if spot.branch != Branch::Secret {
            let main = entry_of(&after, &sells(spot, item)).main.unwrap();
            assert_eq!(
                held_at(&after, main, VALUE).and_then(Value::as_str),
                Some(item.get())
            );
        }
    }
    // One entry per spot, and one plain sale for all of them.
    let entries = after.entry_points.iter();
    assert_eq!(
        entries.filter(|e| e.name.contains("Sells")).count(),
        SCRUBS.len() - 1
    );
    let plain = after
        .entry_points
        .iter()
        .filter(|e| e.name == PLAIN_ONE_TIME);
    assert_eq!(plain.count(), 1);
}

#[test]
fn a_heart_piece_sale_beside_a_plain_item_writes() {
    // Selling the vanilla chain's own head item adds a second compare
    // for it ahead of the chain.
    let Some((_, after)) = written(&[(KOKIRI, HEART), (LW_NUTS, SONG)]) else {
        return;
    };
    let main = entry_of(&after, &sells(&SCRUBS[LW_NUTS], SONG)).main;
    assert!(main.is_some());
}

#[test]
fn an_edited_spot_with_an_attack_entry_takes_it_over_too() {
    needs_names!();
    let dm = SCRUBS
        .iter()
        .position(|s| s.talk == flow::ENEMY_SCRUB_BUSINESS_HEART_02.entry())
        .unwrap();
    for item in [MEDAL, item::HAMMER] {
        let fields = fields(&drops(&[(dm, item)]), ALL);
        let entry = sells(&SCRUBS[dm], item);
        for h in SCRUBS[dm].hashes() {
            assert!(fields.contains(&format!("{h}.Dynamic.{ATTACKED}={entry}")));
        }
    }
}

#[test]
fn a_plain_item_at_a_shop_spot_keeps_the_spot_s_stock_and_runs_its_own_entry() {
    let Some((_, after)) = written(&[(HF_BOMBS, STONE)]) else {
        return;
    };
    let bombs = &SCRUBS[HF_BOMBS];
    let fields = fields(&drops(&[(HF_BOMBS, STONE)]), ALL);
    let h = bombs.hash();
    assert!(fields.contains(&format!("{h}.Dynamic.{ITEM}={RED}")));
    assert!(fields.contains(&format!("{h}.Dynamic.{TALK}={}", sells(bombs, STONE))));
    let main = entry_of(&after, &sells(bombs, STONE)).main.unwrap();
    let call = after.next(main).unwrap();
    assert_eq!(sold_flag(&after, call), bombs.flag());
    let sale = sale(&after, STONE);
    let EventKind::SubFlow { entry_point, .. } = &after.events[sale as usize].kind else {
        panic!("{STONE} doesn't sell")
    };
    assert_eq!(entry_point, PLAIN_ONE_TIME);
}

#[test]
fn hyrule_fields_riddle_scrub_sells_a_plain_item_through_the_plain_sale() {
    let Some((_, after)) = written(&[(HF_HEART, SONG)]) else {
        return;
    };
    let secret = reachable(&after, SECRET).unwrap();
    let sales: Vec<_> = calls(&after, PLAIN_ONE_TIME)
        .into_iter()
        .filter(|e| secret.contains(e))
        .collect();
    let [sale] = sales[..] else {
        panic!("{sales:?}")
    };
    assert_eq!(
        held_at(&after, sale, field::ACTOR_NAME).and_then(Value::as_str),
        Some(SONG.get())
    );
    let hf = SCRUBS[HF_HEART].hash().to_string();
    assert!(after.entry_points.iter().all(|e| !e.name.contains(&hf)));
}

#[test]
fn items_with_a_get_animation_keep_the_vanilla_sale() {
    let Some((_, after)) = written(&[(KOKIRI, item::BOOMERANG)]) else {
        return;
    };
    assert!(after.entry(PLAIN_ONE_TIME).is_none());
    let call = sale(&after, item::BOOMERANG);
    let EventKind::SubFlow { entry_point, .. } = &after.events[call as usize].kind else {
        panic!("no sale")
    };
    assert_eq!(entry_point, ONE_TIME);
}

#[test]
fn songs_medallions_and_stones_are_plain() {
    needs_names!();
    let songs = [
        "ZeldaLullaby",
        field::EPONA_SONG,
        field::SARIA_SONG,
        field::SUN_SONG,
        "TimeSong",
        "StormSong",
        field::FOREST_MINUET,
        field::FIRE_BOLERO,
        field::WATER_SERENADE,
        field::SPIRIT_REQUIEM,
        field::SHADOW_NOCTURNE,
        field::LIGHT_PRELUDE,
        "ScarecrowSong",
    ];
    let medals = ["Forest", "Fire", "Water", "Spirit", "Shadow", "Light"];
    let stones = ["Forest", "Fire", "Water"];
    let items = songs
        .map(|s| format!("Item_Melody_{s}"))
        .into_iter()
        .chain(medals.map(|m| format!("Item_Medal_{m}")))
        .chain(stones.map(|s| format!("Item_Stone_{s}")));
    for item in items {
        assert!(plain(&ItemName::of(&item)), "{item}");
    }
    for item in [
        item::HAMMER,
        "Item_L",
        item::WEAPON_SHIELD_DEKU,
        item::OBJ_HEART_PIECE,
    ] {
        assert!(!plain(&ItemName::of(item)), "{item}");
    }
}

#[test]
fn a_shop_spot_runs_its_own_entry_into_the_pouch_root() {
    let Some((_, after)) = written(&[(HF_BOMBS, item::DIN_FIRE)]) else {
        return;
    };
    assert_eq!(
        branch(&after, item::DIN_FIRE).unwrap(),
        format!("{} {ASKED}", item::DIN_FIRE)
    );
    let price = passed(&after, HF_BOMBS, item::DIN_FIRE);
    assert_eq!(price, Some(Value::Int(vec![PRICE_SET])));
    assert!(branch(&after, RED).is_some());
    let entry = reachable(&after, &sells(&SCRUBS[HF_BOMBS], item::DIN_FIRE)).unwrap();
    assert!(entry.contains(&head(&after)));
}

/// One-Time Only deals the scrubs that sell once in the vanilla game: the
/// bag upgrades and the heart pieces. The repeat sellers stay unedited.
#[test]
fn one_time_only_deals_the_bags_and_heart_pieces() {
    let dealt = |which| -> Vec<&str> {
        let one = SCRUBS.iter().filter(|s| s.dealt(which));
        one.map(|s| s.name).collect()
    };
    assert!(dealt(Scrubs::Off).is_empty());
    assert_eq!(dealt(ALL).len(), SCRUBS.len());
    let once = SCRUBS.iter().filter(|s| s.dealt(Scrubs::OneTime));
    assert!(once.clone().all(|s| s.branch != Branch::Shop));
    assert_eq!(once.count(), 5);
    let edited: Vec<_> = edits(&HashMap::new(), Scrubs::OneTime)
        .map(|(s, _)| s.branch)
        .collect();
    assert!(!edited.contains(&Branch::Shop));
}

/// A spot keeping its own item is edited too, so its talk passes its
/// price: the Kokiri Forest scrub's still sells its pouch through its own
/// entry.
#[test]
fn an_unchanged_seed_edits_every_spot() {
    needs_names!();
    let edited: Vec<_> = edits(&HashMap::new(), ALL).map(|(s, _)| s.hash()).collect();
    assert_eq!(edited, SCRUBS.map(|s| s.hash()));
    let fields = fields(&HashMap::new(), ALL);
    for (spot, item) in [(HF_BOMBS, RED), (KOKIRI, SCRUBS[KOKIRI].item)] {
        let h = SCRUBS[spot].hash();
        let talk = sells(&SCRUBS[spot], item);
        assert!(fields.contains(&format!("{h}.Dynamic.{TALK}={talk}")));
        assert!(fields.contains(&format!("{h}.Dynamic.{ITEM}={item}")));
    }
}

#[test]
fn every_copy_of_a_spot_takes_the_item_its_entry_and_its_sold_flag() {
    let kokiri = &SCRUBS[KOKIRI];
    let drops = drops(&[(KOKIRI, item::BOOMERANG)]);
    let fields = fields(&drops, ALL);
    let gone = gone(&drops, ALL);
    for h in kokiri.hashes() {
        assert!(fields.contains(&format!("{h}.Dynamic.{ITEM}={}", item::BOOMERANG)));
        let talk = sells(kokiri, item::BOOMERANG);
        assert!(fields.contains(&format!("{h}.Dynamic.{TALK}={talk}")));
        assert!(gone.contains(&(h, kokiri.flag())));
    }
}

/// The riddle scrub's flow dealt `item`, or `None` without a dump.
fn riddle(item: &ItemName) -> Option<Flowchart> {
    let romfs = dev_dump()?;
    let data = romfs.read(&flows::rel(FLOW)).unwrap();
    let mut flow = Flowchart::parse(&data).unwrap().unwrap();
    let model = model(&romfs);
    let level = Level {
        model: &model,
        lines: crate::progressive::Lines::climbing(),
    };
    secret(&mut flow, item, Value::Int(vec![PRICE_SET]), level).unwrap();
    Some(flow)
}

/// Each sale the riddle talk reaches: what it sells, what its shop opening
/// shows, and whether that opening shows the hearts.
fn riddle_sales(flow: &Flowchart) -> Vec<(String, Vec<String>, bool)> {
    let talk = reachable(flow, SECRET).unwrap();
    let gauges: Vec<u16> = events(flow, HEART_GAUGE)
        .into_iter()
        .map(|(e, _)| e)
        .collect();
    calls(flow, ONE_TIME)
        .into_iter()
        .filter(|e| talk.contains(e))
        .map(|sale| {
            let opens = run_into(flow, sale);
            let shown = (opens.iter())
                .filter(|e| running_on(flow, SET_STRING, GAME_DATA, SELECTED).contains(e))
                .map(|&e| sold(flow, e, VALUE))
                .collect();
            let hearts = opens.iter().any(|e| gauges.contains(e));
            (sold(flow, sale, field::ACTOR_NAME), shown, hearts)
        })
        .collect()
}

fn sold(flow: &Flowchart, e: u16, key: &str) -> String {
    let kind = &flow.events[e as usize].kind;
    let (EventKind::Action { params, .. } | EventKind::SubFlow { params, .. }) = kind else {
        panic!("event {e} has no params")
    };
    param(params, key).unwrap().to_owned()
}

#[test]
fn the_riddle_scrub_opens_its_shop_naming_what_it_sells() {
    let Some(flow) = riddle(item::HAMMER) else {
        return;
    };
    let sales = riddle_sales(&flow);
    let hammer = item::HAMMER.to_string();
    assert_eq!(sales, [(hammer.clone(), vec![hammer], false)]);
    let fields = fields(&drops(&[(HF_HEART, item::HAMMER)]), ALL);
    let hf = &SCRUBS[HF_HEART];
    assert!(
        fields
            .iter()
            .all(|f| hf.hashes().all(|h| !f.starts_with(&h.to_string())))
    );
}

#[test]
fn the_riddle_scrub_dealt_the_hookshot_opens_a_shop_per_step() {
    let Some(flow) = riddle(item::HOOKSHOT) else {
        return;
    };
    let mut sales = riddle_sales(&flow);
    sales.sort();
    // Link owning either shot gets the Longshot.
    sales.dedup();
    let step = |i: &str| (i.to_string(), vec![i.to_string()], false);
    assert_eq!(sales, [step(item::HOOKSHOT), step(item::LONGSHOT)]);
}

#[test]
fn the_riddle_scrub_dealt_a_heart_still_shows_the_hearts() {
    let Some(flow) = riddle(HEART) else { return };
    let heart = HEART.to_string();
    assert_eq!(riddle_sales(&flow), [(heart.clone(), vec![heart], true)]);
}

#[test]
fn two_scrubs_selling_one_item_share_a_branch() {
    let Some((_, after)) = written(&[(KOKIRI, "Item_L"), (LW_STICKS, "Item_L")]) else {
        return;
    };
    let compares = running_on(&after, IS_STRING, VALUE, "Item_L");
    assert_eq!(compares.len(), 1);
}

#[test]
fn each_item_sold_gets_one_line() {
    needs_names!();
    let at = [
        (KOKIRI, "Item_L"),
        (LW_STICKS, "Item_L"),
        (HF_HEART, item::HAMMER),
    ];
    let drops = drops(&at);
    let lines = lines(&drops, ALL, Default::default());
    let items: Vec<&ItemName> = lines.new.iter().map(|(_, i)| *i).collect();
    let once = |item| items.iter().filter(|i| **i == item).count() == 1;
    assert!(
        ["Item_L", item::HAMMER, RED].into_iter().all(once),
        "{items:?}"
    );
    assert!(items.iter().all(|i| once(i)), "{items:?}");
    let (hammer, _) = lines.new.iter().find(|(_, i)| *i == item::HAMMER).unwrap();
    assert_eq!(format!("{}:{hammer}", *TEXT), seller(item::HAMMER));
    // Every spot keeping its own item sells it at its own price too.
    let none = HashMap::new();
    let own: Vec<&ItemName> = (super::lines(&none, ALL, Default::default()).new)
        .iter()
        .map(|(_, i)| *i)
        .collect();
    assert!(SCRUBS.iter().all(|s| own.contains(&s.item)), "{own:?}");
}

/// Every talk a seed points a scrub at has its event rows, or the game
/// starts nothing when Link talks to it (found live on 2026-11-13).
#[test]
fn every_talk_a_scrub_runs_has_its_event_rows() {
    let Some(romfs) = dev_dump() else { return };
    let drops = drops(&[
        (HF_BOMBS, item::BOOMERANG),
        (LW_STICKS, SONG),
        (HF_HEART, MEDAL),
    ]);
    let talks: Vec<String> = fields(&drops, ALL)
        .iter()
        .filter_map(|f| f.split_once(&format!(".Dynamic.{TALK}=")))
        .map(|(_, t)| t.to_owned())
        .collect();
    assert!(
        talks.contains(&sells(&SCRUBS[HF_BOMBS], item::BOOMERANG)),
        "{talks:?}"
    );
    assert!(
        talks.contains(&sells(&SCRUBS[LW_STICKS], SONG)),
        "{talks:?}"
    );
    let mut tables = crate::rsdb::Events::load(&romfs).unwrap();
    crate::scrubs::events(&drops, ALL, &mut tables).unwrap();
    for t in &talks {
        let setting = crate::actors::row(&tables.setting, t).unwrap();
        let entry = setting
            .get(field::ENTRY_POINT_NAME.get())
            .unwrap()
            .as_string()
            .unwrap();
        assert_eq!(entry.as_str(), t);
        crate::actors::row(&tables.analyzed, t).unwrap();
    }
}

/// Sales are picked by item, so two scrubs selling one item share a sale.
/// It asks the price each spot's talk passes, never the one of whichever
/// spot came first (the Death Mountain heart scrub asked 100, then took 100
/// for a Blue Rupee in a Hyrule Field grotto that said 40).
#[test]
fn every_sale_asks_the_price_its_spot_passes() {
    let at = [(DMC_HEART, item::BOOMERANG), (HF_BOMBS, item::BOOMERANG)];
    let scrubs = Asking::new(Pricing::default().shops, 3);
    let Some((_, after)) = written_at(&at, scrubs.clone()) else {
        return;
    };
    assert_eq!(
        branch(&after, item::BOOMERANG).unwrap(),
        format!("{} {ASKED}", item::BOOMERANG)
    );
    for (spot, item) in at {
        let s = &SCRUBS[spot];
        let own = Value::Int(vec![scrubs.of(s.hash(), s.vanilla)]);
        assert_eq!(passed(&after, spot, item), Some(own), "{}", s.name);
    }
}

/// The Bool a root call `call` sets once Link pays.
fn sold_flag(flow: &Flowchart, call: u16) -> String {
    let ask = flow.next(call).expect("nothing asks whether Link paid");
    let paid = events(flow, IS_BOOL).into_iter().any(|(e, _)| e == ask);
    assert!(paid, "{ask} isn't a Bool check");
    assert_eq!(
        held_at(flow, ask, GAME_DATA).and_then(Value::as_str),
        Some(BOUGHT.get())
    );
    let set = flow.case(ask, EventKind::YES).unwrap();
    assert_eq!(flow.next(set), None);
    let flag = held_at(flow, set, GAME_DATA).and_then(Value::as_str);
    flag.unwrap().to_owned()
}

#[test]
fn every_edited_spot_sets_its_own_bool_once_paid() {
    let at: Vec<_> = (0..SCRUBS.len())
        .filter(|&s| SCRUBS[s].branch != Branch::Secret)
        .map(|s| (s, [item::BOOMERANG, SONG][s % 2]))
        .collect();
    let Some((_, after)) = written(&at) else {
        return;
    };
    let drops = drops(&at);
    let mut flags = flags(&drops, ALL);
    for &(s, item) in &at {
        let spot = &SCRUBS[s];
        let main = entry_of(&after, &sells(spot, item)).main.unwrap();
        let call = match plain(item) {
            true => after.next(main).unwrap(),
            false => main,
        };
        assert_eq!(sold_flag(&after, call), spot.flag(), "{}", spot.name);
    }
    // One per spot, and never the Hyrule Field riddle scrub's.
    let all = flags.len();
    flags.sort();
    flags.dedup();
    assert_eq!(flags.len(), all);
    assert_eq!(all, SCRUBS.len() - 1);
    let placed: usize = at.iter().map(|(s, _)| SCRUBS[*s].hashes().count()).sum();
    assert_eq!(gone(&drops, ALL).len(), placed);
}

#[test]
fn a_scrub_dealt_the_hookshot_offers_and_sells_the_step_link_owns() {
    needs_names!();
    let Some((_, after)) = written(&[(KOKIRI, item::HOOKSHOT)]) else {
        return;
    };
    // Highest first: the Longshot, then the Hookshot.
    let ask = sale(&after, item::HOOKSHOT);
    assert!(asks_for(&after, ask, item::LONGSHOT));
    let asked = flows::reachable_from(&after, Some(ask));
    assert!(asked.iter().any(|&e| asks_for(&after, e, item::HOOKSHOT)));
    let both = [item::HOOKSHOT, item::LONGSHOT].map(|i| (i.to_string(), seller(i)));
    assert_eq!(sales_from(&after, ask), both);
    let dealt = drops(&[(KOKIRI, item::HOOKSHOT)]);
    let lines = lines(&dealt, ALL, Default::default());
    for i in [item::HOOKSHOT, item::LONGSHOT] {
        assert!(lines.new.iter().any(|(_, l)| *l == i.get()), "{i}");
    }
}

#[test]
fn a_scrub_dealt_arrows_offers_a_red_rupee_without_the_bow() {
    needs_names!();
    let arrows = item::T_BOX_ARROW_BUNDLE_SMALL;
    let Some((_, after)) = written(&[(KOKIRI, arrows)]) else {
        return;
    };
    let ask = sale(&after, arrows);
    let sales = sales_from(&after, ask);
    let named = |i: &str| (i.to_string(), seller(i));
    assert!(
        sales.contains(&named(crate::ammo::without(Default::default()))),
        "{sales:?}"
    );
    assert!(sales.contains(&named(arrows)), "{sales:?}");
    let asked = flows::reachable_from(&after, Some(ask));
    let bow = item::WEAPON_RANGE_BOW;
    assert!(asked.iter().any(|&e| asks_for(&after, e, bow)));
}

#[test]
fn every_scrub_spot_takes_the_leaves_it_stands_in() {
    let Some(romfs) = dev_dump() else { return };
    let gone: Vec<_> = SCRUBS
        .iter()
        .flat_map(|s| s.hashes().map(|h| (h, s.flag())))
        .collect();
    let mut leaves = Vec::new();
    for (_, doc) in crate::checks::bancs(&romfs).unwrap() {
        leaves.extend(super::leaves(&doc.unwrap().root, &gone).unwrap());
    }
    for s in &SCRUBS {
        let n = leaves.iter().filter(|(_, f)| *f == s.flag()).count();
        assert!(n >= s.hashes().count(), "{} stands in {n} leaves", s.name);
    }
}

#[test]
fn the_riddle_scrub_as_an_adult_names_what_it_was_dealt() {
    let says = |flow: &Flowchart, label: &str| {
        let id = format!("{}:{label}", *TEXT);
        let talks = flow.events.iter().filter(|e| match &e.kind {
            EventKind::Action { params, .. } => param(params, field::MESSAGE_ID) == Some(&id),
            _ => false,
        });
        talks.count()
    };
    let (Some(hookshot), Some(heart)) = (riddle(item::HOOKSHOT), riddle(HEART)) else {
        return;
    };
    for like in SOLD_OUT {
        let named = super::placements::naming(like, item::HOOKSHOT);
        assert!(
            says(&hookshot, &named) > 0 && says(&hookshot, like) == 0,
            "{like}"
        );
        assert!(says(&heart, like) > 0, "{like}");
    }
}

/// Every spot's seed registers the flag it's sold by, its own item or
/// not, but the riddle scrub's, which keeps its vanilla one.
#[test]
fn a_spot_is_sold_by_the_flag_its_seed_registers() {
    let other = item::OBJ_HEART_PIECE.to_string();
    for (i, s) in SCRUBS.iter().enumerate() {
        for item in [s.item.to_string(), other.clone()] {
            let registered = flags(&drops(&[(i, &item)]), ALL);
            let sold = s.sold().unwrap();
            let own = s.branch != Branch::Secret;
            assert_eq!(registered.contains(&sold), own, "{}", s.name);
        }
    }
    assert_eq!(
        SCRUBS[HF_HEART].sold(),
        Some(flag::HYRULE_FIELD_ENEMY_SCRUB_BUSINESS_HEART_PIECE_01.to_string())
    );
    assert!(
        SCRUBS
            .iter()
            .filter(|s| s.branch == Branch::Shop)
            .all(|s| s.vanilla_sold.is_none())
    );
}
