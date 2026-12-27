use std::collections::{BTreeSet, HashMap};

use serde_json::json;
use zootr_game::known::item;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::prices::{Mode, Part, Pricing, Seller};
use zootr_ids::settings::{self, DungeonKeys, NewGame, Setting, Settings, favorites};
use zootr_logic::holders::{gifts, shops};
use zootr_logic::logic::{Gives, Source};
use zootr_logic::rules::Need;
use zootr_seed::bare::Bare;
use zootr_seed::summed::Checks;

use super::*;

/// A seed whose Great Fairies each ask 600 rupees, past the Adult's
/// Wallet, with NPC Gifts `gifts`.
fn dear(gifts: bool) -> NewGame {
    let settings: Settings = [
        (Seller::Fairy.id(Part::Mode).to_owned(), Mode::Fixed.into()),
        (Seller::Fairy.id(Part::Fixed).to_owned(), json!(600)),
    ]
    .into_iter()
    .collect();
    NewGame {
        prices: Pricing::read(settings::schema(), &settings),
        on: gifts
            .then(|| Setting::NpcGifts.word().to_owned())
            .into_iter()
            .collect(),
        ..Default::default()
    }
}

/// Din's Great Fairy asks her price for her gift's check with NPC Gifts
/// on, and for Din's Fire itself with it off.
#[test]
fn a_great_fairy_asks_her_price_whatever_her_gift_is() {
    if no_names() {
        return;
    }
    let din = gifts::OFFERINGS[1].hash();
    for gifts in [true, false] {
        let new_game = dear(gifts);
        let ctx = Ctx::unrolled(&new_game);
        let giant = ctx.wallet(600).unwrap();
        let checks = dealt(&new_game);
        let world = built(&ctx, &checks);
        let needs: Vec<&Need> = match gifts {
            true => (world.locations.iter())
                .filter(|l| l.hash == din)
                .map(|l| &l.need)
                .collect(),
            false => (world.sources.iter())
                .filter(|s| s.item == item::DIN_FIRE.get())
                .map(|s| &s.need)
                .collect(),
        };
        assert!(!needs.is_empty(), "gifts {gifts}");
        for need in needs {
            let Need::All(parts) = need else {
                panic!("gifts {gifts}: {need}");
            };
            assert!(parts.contains(&giant), "gifts {gifts}: {need}");
        }
    }
}

/// What logic ends with from every item `new_game` deals, each check
/// left unopened: only its sources add to it.
fn ends_with(new_game: &NewGame) -> Have {
    let have = all_of(new_game, &dealt(new_game));
    world_of(new_game).play(&have, &HashMap::new()).have
}

/// With NPC Gifts off the House of Skulltula hands its wallets over for
/// 10 and 30 tokens as the game does, so a Great Fairy's price past the
/// Kokiri Wallet can be paid: with the tokens in the pool, and with each
/// Gold Skulltula dropping its own.
#[test]
fn the_house_of_skulltula_pays_for_a_dear_fairy() {
    if no_names() {
        return;
    }
    for shuffled in [true, false] {
        let mut new_game = dear(false);
        if shuffled {
            new_game.on.insert(Setting::GoldSkulltulas);
        }
        let have = ends_with(&new_game);
        for got in [item::WALLET_MEDIUM, item::WALLET_LARGE, item::DIN_FIRE] {
            assert_eq!(have.items.get(got.get()), Some(&1), "{shuffled} {got}");
        }
        // Every one of the 100 can be reached and killed.
        if !shuffled {
            assert_eq!(have.items.get(item::TOKEN_GOLD.get()), Some(&100));
        }
    }
}

/// A Gold Skulltula that isn't shuffled drops its token once, however many
/// places its check stands in, and none is a source once they're shuffled.
#[test]
fn an_unshuffled_gold_skulltula_drops_one_token() {
    if no_names() {
        return;
    }
    let tokens = |world: &World| {
        let token = |s: &&Source| s.gives == Gives::Item && s.item == item::TOKEN_GOLD.get();
        let names: BTreeSet<&str> = (world.sources.iter().filter(token))
            .map(|s| s.name.as_str())
            .collect();
        names.len()
    };
    assert_eq!(tokens(&world(&[])), 100);
    assert_eq!(tokens(&world(&[At::On(Setting::GoldSkulltulas)])), 0);
}

/// Only a fountain's source asks a fairy's price: the Requiem of
/// Spirit, in the Colossus beside her fountain, asks none.
#[test]
fn only_a_fountain_asks_her_price() {
    if no_names() {
        return;
    }
    let new_game = dear(false);
    let ctx = Ctx::unrolled(&new_game);
    let checks = dealt(&new_game);
    let world = built(&ctx, &checks);
    let requiem = (world.sources.iter())
        .find(|s| s.item == item::MELODY_SPIRIT_REQUIEM.get())
        .unwrap();
    assert!(requiem.words.is_some(), "{}", requiem.need);
}

/// At her own price, which the Kokiri Wallet holds, a fountain's rule
/// stays as its file writes it.
#[test]
fn a_fountain_at_her_own_price_keeps_its_rule() {
    if no_names() {
        return;
    }
    let new_game = NewGame::default();
    let ctx = Ctx::unrolled(&new_game);
    let checks = dealt(&new_game);
    let world = built(&ctx, &checks);
    let fire = (world.sources.iter())
        .find(|s| s.item == item::DIN_FIRE.get())
        .unwrap();
    assert!(fire.words.is_some(), "{}", fire.need);
}

/// The world the dev card and `logic why` read a check's places from.
fn bare() -> &'static Bare {
    static BARE: Shared<Bare> = Shared::new();
    BARE.get(|| Bare::build(dump(), Book::built_in().ok()?).ok())
        .unwrap()
}

/// A check the vanilla game doesn't deal still has a card, and the card
/// still lists what the code adds to it.
#[test]
fn a_check_the_game_doesnt_deal_still_lists_what_the_code_adds() {
    if no_names() {
        return;
    }
    let game = Checks::read(dump()).unwrap();
    let book = Book::built_in().unwrap();
    // The vanilla game deals nothing: no shuffle is on.
    let vanilla = NewGame::default();
    let dealt: BTreeSet<u64> = dealt(&vanilla).iter().map(|c| c.hash).collect();
    let ctx = Ctx::unrolled(&vanilla);
    let undealt = game.checks.iter().filter(|c| !dealt.contains(&c.hash));
    let added: usize = undealt
        .map(|c| {
            let lines = game.added(bare(), book, &ctx, c.hash);
            lines.unwrap_or_else(|e| panic!("{}: {e:#}", c.hash)).len()
        })
        .sum();
    assert!(added > 0, "an undealt check has pieces the code adds");
}

/// The code behind each small keys line the dev card and `logic why`
/// show for the checks of the dungeons with keys, in a game that deals
/// its keys as `keys`: the check's name and dungeon beside it.
fn key_lines(keys: DungeonKeys) -> Vec<(Dungeon, String, &'static str)> {
    let (book, bare) = (Book::built_in().unwrap(), bare());
    let slots = shops::slots(dump()).unwrap();
    let settings = Settings::from([(Setting::Keys, keys.into())]);
    let new_game = NewGame::from_settings(&favorites::randomizer_and(settings)).unwrap();
    let ctx = Ctx::unrolled(&new_game);
    let mut out = Vec::new();
    for c in &bare.checks {
        let Some(dungeon) = keys::dungeon_in(&c.area) else {
            continue;
        };
        let lines = bare.added(book, &ctx, c, &slots).unwrap();
        let small = lines.into_iter().filter(|a| a.what == "small keys");
        out.extend(small.map(|a| (dungeon, format!("{} ({})", c.item, c.hash), a.code)));
    }
    out
}

/// The hand table's code, where a small keys line is its count.
const BY_HAND: &str = "keys::dungeon_need";

/// The dev card and `logic why` show a check the small keys logic asks
/// at each place it has the check. With the keys dealt that is its part's
/// rule from the dungeon's keys file, in every dungeon: none reads the
/// hand table, whose count logic doesn't ask.
#[test]
fn a_check_shows_the_keys_its_part_asks() {
    if no_names() {
        return;
    }
    let lines = key_lines(DungeonKeys::Anywhere);
    let by_hand: Vec<_> = lines.iter().filter(|l| l.2 == BY_HAND).collect();
    assert_eq!(by_hand, Vec::<&(Dungeon, String, &str)>::new());
    assert!(lines.len() > 100, "{} small keys lines", lines.len());
}

/// With the keys in their own chests the Water Temple keeps its hand
/// counts (`keys::by_hand`), and a check there shows them. No other
/// dungeon does.
#[test]
fn a_water_temple_check_shows_its_hand_count_with_vanilla_keys() {
    if no_names() {
        return;
    }
    let lines = key_lines(DungeonKeys::Vanilla);
    let water = |l: &&(Dungeon, String, &str)| l.0 == Dungeon::WaterTemple;
    assert!(lines.iter().any(|l| water(&l)), "no Water Temple line");
    let odd: Vec<_> = (lines.iter())
        .filter(|l| water(l) != (l.2 == BY_HAND))
        .collect();
    assert_eq!(odd, Vec::<&(Dungeon, String, &str)>::new());
}
