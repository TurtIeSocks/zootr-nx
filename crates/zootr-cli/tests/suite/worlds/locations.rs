use std::collections::{BTreeSet, HashMap};

use oot_api::Check;
use zootr_game::checks::ItemCheck;
use zootr_game::known::{ItemName, item, map};
use zootr_game::world::Era;
use zootr_ids::settings::{NewGame, Setting, ShopSlots, SilverRupees, Words};
use zootr_ids::vocab::Beat;
use zootr_logic::holders::pickups::variants::LINKED;
use zootr_logic::holders::shops;
use zootr_logic::holders::silver::{self, PUZZLES};
use zootr_logic::rules::rooms::tree::DRAWN;
use zootr_logic::rules::{Have, data};

use super::*;

#[test]
fn spirit_lobby_pots_need_only_their_own_age_in_the_lobby() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Setting::Pots]),
        ..Default::default()
    };
    let world = world_of(&new_game);
    for (hash, era) in [
        (Check::SpiritTemple1FLobbyPot1.hash(), Era::Child),
        (Check::SpiritTemple1FLobbyPot2.hash(), Era::Adult),
        (Check::SpiritTemple1FLobbyPot3.hash(), Era::Child),
        (Check::SpiritTemple1FLobbyPot4.hash(), Era::Adult),
        (Check::SpiritTemple1FLobbyPot5.hash(), Era::Child),
        (Check::SpiritTemple1FLobbyPot6.hash(), Era::Adult),
        (Check::SpiritTemple1FLobbyPot7.hash(), Era::Adult),
        (Check::SpiritTemple1FLobbyPot8.hash(), Era::Child),
    ] {
        let spots: Vec<_> = world.locations.iter().filter(|l| l.hash == hash).collect();
        assert_eq!(spots.len(), 1, "{hash}");
        let spot = spots[0];
        assert_eq!(
            world.places[spot.place],
            (map::SPIRIT_TEMPLE.to_string(), era)
        );
        assert!(
            spot.need.met(&Have::default(), era),
            "{} at {hash}",
            spot.need
        );
    }
}

/// Each linked rock opens by either copy, at the copy's own place and by its
/// own rule: the rock circle's adult copies only stand once Phantom Ganon is
/// beaten.
#[test]
fn a_linked_rock_opens_by_either_copy() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Setting::Rocks]),
        ..Default::default()
    };
    let world = world_of(&new_game);
    let mut bombs = Have::default();
    bombs.add(item::BOMB_BAG_SMALL);
    let mut beaten = bombs.clone();
    beaten.add(&Beat::PhantomGanon.id());
    let taken = |check: Check, have: &Have| -> BTreeSet<Era> {
        (world.locations.iter())
            .filter(|l| l.hash == check.hash())
            .map(|l| (l, world.places[l.place].1))
            .filter(|(l, era)| l.need.met(have, *era))
            .map(|(_, era)| era)
            .collect()
    };
    let circle: Vec<Check> = (LINKED.iter().map(|&(_, main)| main))
        .filter(|c| c.name().starts_with("KF Rock Circle"))
        .collect();
    assert_eq!(circle.len(), 8);
    for rock in circle {
        assert_eq!(
            taken(rock, &bombs),
            BTreeSet::from([Era::Child]),
            "{rock:?}"
        );
        assert_eq!(taken(rock, &beaten), BTreeSet::from(Era::BOTH), "{rock:?}");
    }
    let boulder = Check::GCMiddleFloorChildBoulder;
    assert_eq!(taken(boulder, &bombs), BTreeSet::from(Era::BOTH));
}

/// The Gold Skulltula by the Desert Colossus' sand fall stands on a plateau
/// whose rule names no bean. No map draws a check in two parts under two
/// rules any more, so a second row is written here: the same Skulltula from
/// the open sand, off the bean plant's leaf.
#[test]
fn a_check_asks_for_the_rule_of_the_part_it_is_got_from() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Setting::GoldSkulltulas]),
        ..Default::default()
    };
    let hash = Check::ColossusGSSandfall.hash();
    let (own, leaf) = (
        format!("hash = {hash}\n"),
        format!(
            "\n[[check]]\nhash = {hash}\nneeds = \"bean:colossus and kill-gold-skulltula-far\"\n\
             why = \"off the bean plant's leaf\"\nguess = true\n"
        ),
    );
    let files: Vec<(&str, String)> = (data::tree().iter())
        .map(
            |&(path, text)| match path.ends_with(DRAWN) && text.contains(&own) {
                true => (path, format!("{text}{leaf}")),
                false => (path, text.to_owned()),
            },
        )
        .collect();
    let book = Book::from_tree(&data::pairs(&files)).unwrap();
    let ctx = Ctx::new(&new_game, &Entrances::default());
    let world = built_by(&book, &ctx, &dealt(&new_game));
    let adult = map::DESERT_COLOSSUS_ADULT.get();
    let needs: BTreeSet<String> = (world.locations.iter())
        .filter(|l| l.hash == Check::ColossusGSSandfall.hash())
        .filter(|l| world.places[l.place].0.starts_with(adult))
        .map(|l| l.need.to_string())
        .collect();
    let bean = |n: &&String| n.contains("bean");
    assert_eq!(needs.len(), 2, "{needs:?}");
    assert_eq!(needs.iter().filter(bean).count(), 1, "{needs:?}");
}

#[test]
fn the_bombchu_shop_sells_once_king_dodongo_is_beaten() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        shop_slots: Some(ShopSlots::Eight),
        ..Default::default()
    };
    let world = world_of(&new_game);
    let slots = shops::slots(dump()).unwrap();
    let chu = slots.iter().filter(|s| s.shop == "Bombchu Shop");
    // Every wallet, so only the keeper stands in the way.
    let mut rich = Have::default();
    for wallet in [item::WALLET_MEDIUM, item::WALLET_LARGE] {
        rich.add(wallet);
    }
    let mut beaten = rich.clone();
    beaten.add(&Beat::KingDodongo.id());
    for slot in chu {
        let spot = (world.locations.iter())
            .find(|l| l.hash == slot.hash())
            .unwrap_or_else(|| panic!("{}", slot.hash()));
        assert!(!spot.need.met(&rich, Era::Child), "{}", slot.number);
        assert!(spot.need.met(&beaten, Era::Child), "{}", slot.number);
    }
}

/// A derived area's shelf stands in the part its shop is in, in each
/// age's map, so it asks for its price and nothing else: never for
/// every obstacle in its map (the Kokiri Forest's lift and Song of
/// Storms).
#[test]
fn the_kokiri_shop_asks_only_for_its_price() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        shop_slots: Some(ShopSlots::Eight),
        ..Default::default()
    };
    let world = world_of(&new_game);
    let slots = shops::slots(dump()).unwrap();
    let kokiri = slots.iter().filter(|s| s.shop == "Kokiri Shop");
    let mut rich = Have::default();
    for wallet in [item::WALLET_MEDIUM, item::WALLET_LARGE] {
        rich.add(wallet);
    }
    for (slot, era) in kokiri.flat_map(|s| [(s, Era::Child), (s, Era::Adult)]) {
        let spots = (world.locations.iter())
            .filter(|l| l.hash == slot.hash() && world.places[l.place].1 == era)
            .collect::<Vec<_>>();
        assert!(
            !spots.is_empty(),
            "slot {} has no {era:?} place",
            slot.number
        );
        for spot in spots {
            let (place, _) = &world.places[spot.place];
            assert!(
                spot.need.met(&rich, era),
                "slot {} at {place}: {}",
                slot.number,
                spot.need
            );
        }
    }
}

/// A check behind a puzzle's door asks for its rupees once they move,
/// and for nothing more while they lie in their room: Sheik in the Ice
/// Cavern, by hash, and the Shadow Temple's Falling Spikes Room, by
/// room.
#[test]
fn a_check_behind_a_puzzle_asks_for_its_rupees_once_they_move() {
    if no_names() {
        return;
    }
    let asks = |mode: SilverRupees| {
        let new_game = NewGame {
            silver_rupees: mode,
            on: Words::of([Setting::NpcGifts, Setting::Songs]),
            ..Default::default()
        };
        let checks = dealt(&new_game);
        let world = world_of(&new_game);
        let need_of = |hash: u64| {
            let spot = world.locations.iter().find(|l| l.hash == hash);
            let mut items = BTreeSet::new();
            spot.unwrap_or_else(|| panic!("no {hash}"))
                .need
                .items(&mut items);
            items
                .into_iter()
                .map(str::to_owned)
                .collect::<BTreeSet<_>>()
        };
        let in_room = |p: &silver::Puzzle| {
            let behind = |c: &&ItemCheck| p.behind(c) && !p.checks.contains(&c.hash);
            checks.iter().find(behind).unwrap().hash
        };
        let (sheik, spikes) = (&PUZZLES[2], &PUZZLES[4]);
        (need_of(sheik.checks[0]), need_of(in_room(spikes)))
    };
    let (sheik, spikes) = asks(SilverRupees::Shuffled);
    assert!(sheik.contains(silver::rupee(3).get()), "{sheik:?}");
    assert!(spikes.contains(silver::rupee(5).get()), "{spikes:?}");
    let (sheik, spikes) = asks(SilverRupees::Vanilla);
    let any = |s: &BTreeSet<String>| (s.iter()).any(|i| silver::is_copy(&ItemName::of(i)));
    assert!(!any(&sheik) && !any(&spikes));
}

/// With songs vanilla, Sheik's Serenade of Water is a source, not a
/// check, so the table's hash can't gate it: its rule asks for the Block
/// Puzzle's rupees itself.
#[test]
fn the_vanilla_serenade_asks_for_the_block_puzzles_rupees() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        silver_rupees: SilverRupees::Shuffled,
        ..Default::default()
    };
    let world = world_of(&new_game);
    let serenade = (world.sources.iter())
        .find(|s| s.name == "Serenade of Water")
        .expect("the Serenade is a source with songs vanilla");
    let mut items = BTreeSet::new();
    serenade.need.items(&mut items);
    assert!(items.contains(silver::rupee(3).get()), "{items:?}");
}

/// Hyrule Field's fourth north sign stands only once adult Talon is home:
/// woken by the Pocket Cucco, and sent off with Epona won.
#[test]
fn a_sign_put_up_for_talon_s_return_waits_for_it() {
    if no_names() {
        return;
    }
    // Whether Link gets to it holding everything but `without`.
    let reaches = |on: &[Setting], without: &[&ItemName]| {
        let new_game = NewGame {
            on: Words::of(on.iter().copied()),
            ..Default::default()
        };
        let world = world_of(&new_game);
        let mut have = all_of(&new_game, &dealt(&new_game));
        have.items.retain(|i, _| !without.iter().any(|w| *w == i));
        let play = world.play(&have, &HashMap::new());
        let seen = world.seen(&play.have);
        (world.locations.iter()).any(|l| {
            let era = world.places[l.place].1;
            l.hash == Check::HFNorthSign4 && seen[l.place] && l.need.met(&play.have, era)
        })
    };
    let stands = |more: &[Setting], without: &[&ItemName]| {
        let on = [Setting::Signs, Setting::TradeChain, Setting::Songs];
        reaches(&[&on, more].concat(), without)
    };
    let song = item::MELODY_EPONA_SONG;
    assert!(stands(&[], &[]));
    assert!(!stands(&[], &[item::POCKET_EGG, item::POCKET_CUCCO]));
    assert!(!stands(&[], &[song]));
    // The skip starts with Epona won, so Talon asks for no song.
    assert!(stands(&[Setting::SkipEponaRace], &[song]));
    // With the trade chain vanilla, Anju gives him the egg herself.
    let eggs = [item::POCKET_EGG, item::POCKET_CUCCO];
    assert!(reaches(&[Setting::Signs, Setting::Songs], &eggs));
}
