//! What each check's card says it takes, over every check logic knows. How a
//! card is put together is tested beside it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use oot_api::Check;
use ounce_romfs::Romfs;
use zootr_game::game::dev_dump;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ItemName, item, map};
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{
    DoorOfTime, DungeonEntrances, DungeonRewards, OpenForest, Setting, Settings, favorites,
};
use zootr_logic::entrances::{SpawnPool, Spawns, Table};
use zootr_logic::holders::roster;
use zootr_logic::impossible::{every_kind, listed};
use zootr_logic::logic::World;
use zootr_logic::rules::rooms::BEAN;
use zootr_logic::rules::{Book, Have, Need};
use zootr_seed::generate::{Extras, Held, known_game};
use zootr_seed::standing::{Age, CheckStatus, Details, Standing};

use crate::written::Shared;

/// Link holds nine of `item`.
fn held(item: &ItemName) -> Held {
    Held {
        item: item.to_string(),
        name: String::new(),
        count: 9,
        from: vec![],
        via: None,
    }
}

/// The standing of seed 1 with `settings`, as the app reads one, its doors
/// `doors` and its starts `spawns`.
fn known(romfs: &Romfs, settings: Settings, doors: &[(&str, &str)], spawns: &Spawns) -> Standing {
    let (settings, extras) = (favorites::randomizer_and(settings), Extras::default());
    let gd = GameData::load(romfs).unwrap();
    Standing::known(
        romfs,
        1,
        &settings,
        &extras,
        doors,
        spawns,
        &Default::default(),
        &[],
        &gd,
    )
    .unwrap()
}

/// A game with every kind of check dealt, and the card of each.
struct Cards {
    world: World,
    /// Each check's name, and its ages by the places Link ever reaches.
    checks: BTreeMap<u64, (String, BTreeSet<Era>)>,
    /// Link holding nothing: where each check stands, and its card.
    bare: BTreeMap<u64, (CheckStatus, Details)>,
    /// Link holding everything but the Lens of Truth: the same.
    blind: BTreeMap<u64, (CheckStatus, Details)>,
}

/// Child Link starts in the Desert Colossus and adult Link in Zora's
/// Fountain, far from most doors. Swimming, jumping and lifting are dealt.
fn cards() -> Option<&'static Cards> {
    static CARDS: Shared<Cards> = Shared::new();
    CARDS.get(|| Some(Cards::read(&dev_dump()?)))
}

impl Cards {
    fn read(romfs: &Romfs) -> Self {
        let book = Book::built_in().unwrap();
        let mut on = every_kind();
        for toggle in [
            Setting::AdultDekuTree,
            Setting::ShuffleSwim,
            Setting::ShuffleJump,
            Setting::ShuffleLift,
        ] {
            on.set(toggle, true);
        }
        let pool = SpawnPool::read(romfs, &Table::read(romfs).unwrap(), book).unwrap();
        let start = |era: Era, map: &str| {
            let found = (pool.starts().iter()).find(|(e, s)| *e == era && s.map == map);
            found.expect("a start on the map").1.clone()
        };
        let spawns = Spawns {
            child: start(Era::Child, map::DESERT_COLOSSUS_CHILD.get()),
            adult: start(Era::Adult, map::ZORA_FOUNTAIN_ADULT.get()),
        };
        let mut standing = known(romfs, on.clone(), &[], &spawns);
        let settings = favorites::randomizer_and(on);
        let dogs = Default::default();
        let game =
            known_game(romfs, 1, &settings, &Extras::default(), &[], &spawns, &dogs).unwrap();
        let dealt = roster::dealt(romfs, &game).unwrap();
        let world = World::build(romfs, book, &game.ctx(), &dealt).unwrap();

        let everything: Vec<ItemName> = (world.items().into_iter())
            .filter(|i| !i.contains(':'))
            .map(ItemName::of)
            .collect();
        let mut all = Have::default();
        for item in world.items() {
            all.items.insert(item.to_owned(), 9);
        }
        let ever = world.seen(&world.play(&all, &HashMap::new()).have);
        let mut checks = BTreeMap::new();
        for l in &world.locations {
            let name = || {
                (
                    Book::name(l.hash).unwrap_or("no name").to_owned(),
                    BTreeSet::new(),
                )
            };
            let (_, eras) = checks.entry(l.hash).or_insert_with(name);
            eras.extend(ever[l.place].then_some(world.places[l.place].1));
        }
        let mut read = |start: &[Held]| {
            standing.update(start, &[], &BTreeSet::new());
            let card = |h: &u64| (*h, (standing.status(*h, false), standing.details(*h)));
            checks.keys().map(card).collect()
        };
        let bare = read(&[]);
        let lens = (everything.iter()).filter(|i| !i.contains("GlassTruth"));
        let blind = read(&lens.map(held).collect::<Vec<_>>());
        Self {
            world,
            checks,
            bare,
            blind,
        }
    }
}

/// Whether `text` holds what a card never shows: a flag or a soil by its id,
/// an actor or a place by its own, a count as a rule writes it (`*2`), or
/// each item of what one name covers (a Bombchu pack, a bottle's contents,
/// an upgrade line).
fn raw(text: &str) -> bool {
    let hash = |rest: &str| rest.chars().take_while(char::is_ascii_hexdigit).count() >= 4;
    let count = |rest: &str| rest.starts_with(|c: char| c.is_ascii_digit());
    text.split('#').skip(1).any(hash)
        || text.split('*').skip(1).any(count)
        || [
            "flag:",
            "water:",
            BEAN,
            "Item_",
            "-adult",
            "-child",
            "Five Bombchus",
            "Empty Bottle or",
            "× Hookshot",
            "× Goron Bracelet",
            "Key Ring",
        ]
        .iter()
        .any(|n| text.contains(n))
}

#[test]
fn every_card_reads_in_words_and_lists_each_age_that_gets_there() {
    let Some(cards) = cards() else { return };
    assert!(raw("Flag #0123abcd or Bow") && !raw("Slingshot or Bow"));
    assert!(raw("Iron Boots or Scale Silver*2"), "a raw count");
    assert!(cards.checks.len() > 1000, "{} checks", cards.checks.len());
    let mut wrong = Vec::new();
    for (hash, (name, eras)) in &cards.checks {
        let (_, card) = &cards.bare[hash];
        let steps =
            (card.steps.iter()).flat_map(|s| [Some(&s.words), s.from.as_ref(), s.to.as_ref()]);
        let items = card
            .ages
            .iter()
            .flat_map(|a| a.items.iter().map(Option::as_ref));
        for text in steps.chain(items).flatten().filter(|t| raw(t)) {
            wrong.push(format!("{name} [{hash}]: \"{text}\""));
        }
        let never = card.steps.iter().any(|s| s.words.contains("never"));
        if never && !listed(*hash) {
            wrong.push(format!("{name} [{hash}] asks what no one can do"));
        }
        if eras.len() != card.ages.len() {
            wrong.push(format!("{name} [{hash}]: {:?}, not {eras:?}", card.ages));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Dodongo's Cavern's checks once asked for an ocarina and a warp song
/// (#1334).
#[test]
fn no_card_steps_through_a_warp() {
    let Some(cards) = cards() else { return };
    let mut warps = Vec::new();
    for (hash, (_, card)) in &cards.bare {
        let ways = card.steps.iter().filter(|s| !s.reach && s.flag.is_none());
        for step in ways.filter(|s| s.from.is_none() && s.to.is_some()) {
            warps.push(format!("{}: {step:?}", cards.checks[hash].0));
        }
    }
    assert!(warps.is_empty(), "{}", warps.join("\n"));
}

#[test]
fn a_check_out_of_reach_names_a_step_link_lacks() {
    let Some(cards) = cards() else { return };
    for at in [&cards.bare, &cards.blind] {
        let out = |s: &CheckStatus| matches!(s, CheckStatus::Needs { .. });
        let lacking: Vec<_> = at.iter().filter(|(_, (status, _))| out(status)).collect();
        assert!(!lacking.is_empty());
        let silent: Vec<&str> = (lacking.iter())
            .filter(|(_, (_, card))| card.steps.iter().all(|s| s.met))
            .map(|(hash, _)| &*cards.checks[hash].0)
            .collect();
        assert!(silent.is_empty(), "{}", silent.join("\n"));
    }
}

/// A check in a zone its overworld map names reads by the zone and by what
/// the step into it asks. A dungeon's room reads by its own name alone.
#[test]
fn a_named_zone_s_card_says_the_zone_and_its_gate() {
    let Some(cards) = cards() else { return };
    let (_, pool) = &cards.bare[&Check::LHGSLabCrate.hash()];
    let room = pool.room.as_deref();
    assert_eq!(room, Some("The Lab's Pool (Iron Boots)"), "{pool:?}");
    let into = pool
        .steps
        .iter()
        .find(|s| s.to.as_deref() == Some("The Lab's Pool"));
    assert_eq!(into.map(|s| &*s.words), Some("Iron Boots"), "{pool:?}");
    let (_, chest) = &cards.bare[&Check::BotWB1BackLeftBombableChest.hash()];
    let room = chest.room.as_deref().unwrap();
    assert!(!room.contains('('), "a dungeon's room alone: {room}");
}

/// No rule file names this chest: its need is what the fake walls before it
/// compile to.
#[test]
fn a_check_without_a_rule_asks_what_stands_in_its_way() {
    let Some(cards) = cards() else { return };
    let (status, card) = &cards.blind[&Check::BotWB1BackLeftBombableChest.hash()];
    let CheckStatus::Needs { items } = status else {
        panic!("{status:?}");
    };
    assert!(items.iter().all(|i| i.contains("GlassTruth")), "{items:?}");
    let shown = card.ages.iter().flat_map(|a| a.items.iter().flatten());
    assert!(
        shown.into_iter().any(|i| i.contains("Lenses of Truth")),
        "{card:?}"
    );
}

/// A bean opens nothing until it's planted: a check or a way asks for its
/// soil's word, never for a bean held.
#[test]
fn no_rule_but_a_soil_s_asks_for_a_bean() {
    let Some(Cards { world, .. }) = cards() else {
        return;
    };
    let asks = |need: &Need| {
        let mut items = BTreeSet::new();
        need.items(&mut items);
        items.contains(item::MAGIC_BEAN.get())
    };
    assert!(!world.locations.iter().any(|l| asks(&l.need)));
    assert!(!world.edges.iter().any(|e| asks(&e.need)));
    assert!(world.sources.iter().any(|s| asks(&s.need)));
}

/// The boulder before Dodongo's Cavern breaks only to its bomb flower
/// (#1433), and the Skulltula behind it takes a bug dropped at its own soil,
/// never the way up past the summit's gap (#1916).
#[test]
fn the_trail_s_soil_skulltula_asks_the_bracelet_and_a_bug() {
    let Some(romfs) = dev_dump() else { return };
    let settings = Settings::from([
        (Setting::OpenForest, OpenForest::Open.into()),
        (Setting::KakarikoGate, true.into()),
        (Setting::GoldSkulltulas, true.into()),
        (Setting::ShuffleJump, true.into()),
        (Setting::DoorOfTime, DoorOfTime::Closed.into()),
    ]);
    let mut standing = known(&romfs, settings, &[], &Spawns::default());
    let soil = Check::DMTGSBeanPatch.hash();
    let (sword, bug) = (held(item::SWORD_KOKIRI), held(item::BOTTLE_BUG));
    let bombs = [sword.clone(), bug.clone(), held(item::BOMB_BAG_SMALL)];
    standing.update(&bombs, &[], &BTreeSet::new());
    let card = standing.details(soil);
    let mut lacks = card.steps.iter().filter(|s| !s.met);
    assert!(
        lacks.any(|s| s.words.contains("Goron Bracelet")),
        "{card:?}"
    );
    let bracelet = [sword, bug, held(item::GAUNTLET_GORON)];
    standing.update(&bracelet, &[], &BTreeSet::new());
    let card = standing.details(soil);
    assert!(card.steps.iter().all(|s| s.met), "{card:?}");
    assert_eq!(standing.status(soil, false), CheckStatus::InLogic);
}

/// An adult walks into Dodongo's Cavern with no door moved, so King
/// Dodongo's gift, a check once rewards are dealt, is his as it is a
/// child's.
#[test]
fn king_dodongo_s_gift_is_an_adult_s_too_with_no_door_moved() {
    let Some(romfs) = dev_dump() else { return };
    let dealt = Settings::from([(Setting::DungeonRewards, DungeonRewards::Anywhere.into())]);
    let standing = known(&romfs, dealt, &[], &Spawns::default());
    let card = standing.details(Check::DodongosCavern1FKingDodongo.hash());
    for age in [Age::Child, Age::Adult] {
        assert!(card.ages.iter().any(|a| a.age == age), "{age:?}: {card:?}");
    }
}

#[test]
fn a_hidden_door_closes_its_dungeon_and_a_known_one_opens_it() {
    let Some(romfs) = dev_dump() else { return };
    let deku = Dungeon::DekuTree.word();
    for (doors, status) in [
        (&[][..], CheckStatus::Unknown),
        (&[(deku, deku)][..], CheckStatus::InLogic),
    ] {
        let doored = (
            Setting::ShuffleDungeonEntrances,
            DungeonEntrances::On.into(),
        );
        let mut standing = known(&romfs, Settings::from([doored]), doors, &Spawns::default());
        let kit = [item::SWORD_KOKIRI, item::T_BOX_SHIELD_DEKU];
        standing.update(&kit.map(held), &[], &BTreeSet::new());
        assert_eq!(
            standing.status(Check::DekuTree2FMapChest.hash(), false),
            status
        );
    }
}
