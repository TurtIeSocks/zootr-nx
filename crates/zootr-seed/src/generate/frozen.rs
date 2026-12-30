//! A seed built again from its report with every placement pinned, the
//! way an Archipelago seed is built from its file: what a run's reinstall
//! builds, so a change to fill never moves an item under its save.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use ounce_romfs::Romfs;

use super::{Extras, Report, Rolled, Spot, StoneHint};
use crate::checks::ItemCheck;
use crate::entrances::{Entrances, Shuffle, Table};
use crate::fill::Filled;
use crate::hints::{Hint, Kind, Place};
use crate::known::ItemName;
use crate::logic::spend::Sim;
use crate::logic::{Data, World, held};
use crate::pickups::variants::excluded;
use crate::rules::{Book, Have};
use crate::settings::{NewGame, Settings};
use crate::shuffle::{self, Placement};
use crate::{ice_traps, keys, layouts, packs, prices};
use zootr_ids::dogs::Dog;
use zootr_ids::foes::FOES;
use zootr_ids::living::Soul;

/// Pin `new_game`'s doors, starts, dogs, stone hints and started souls to `report`'s. Prices
/// roll from the seed as they always did: reports don't keep them.
pub(super) fn pin(romfs: &Romfs, new_game: &mut Rolled, report: &Report) -> Result<()> {
    let shuffle = Shuffle::of(new_game);
    if shuffle.any() {
        let table = Table::read(romfs)?;
        let known: Vec<(&str, &str)> = (report.entrances.iter())
            .map(|d| (d.id.as_str(), d.dungeon.as_str()))
            .collect();
        let doors = Entrances::known(&table, &shuffle, &known)?;
        let laid = Shuffle::laid(new_game, &doors);
        let hidden: Vec<&str> = (laid.shuffled(&table)?.into_iter())
            .map(|e| table.exit(e).id.as_str())
            .filter(|id| doors.hidden(id))
            .collect();
        ensure!(
            hidden.is_empty(),
            "the seed's report doesn't say where {} leads",
            hidden.join(", ")
        );
        let pins = doors.pins(&table, shuffle)?;
        Entrances::all_pinned(&table, shuffle, &pins)
            .context("the seed's report doesn't pin every door")?;
        new_game.door_pins = pins;
    }
    if shuffle.spawns {
        new_game.spawn_pins = Some(report.spawns.pins());
    }
    if shuffle.warps() {
        new_game.warp_pins = Some(report.warps.pins());
    }
    new_game.kept_dogs = report.dogs.clone();
    if new_game.stone_hints.on() {
        match report.stones.is_empty() {
            true => log::info!(
                "Seed {}: its report keeps no stone hints, so they're chosen again",
                report.seed
            ),
            false => new_game.given_hints = Some(hints(&report.stones)),
        }
    }
    start_souls(new_game, report);
    let rolled = (prices::Seller::ALL.iter()).any(|s| new_game.prices.of(*s).mode.rolls());
    if rolled {
        log::info!(
            "Seed {}: its report keeps no prices, so they roll from the seed as before",
            report.seed
        );
    }
    Ok(())
}

/// Start Link with the souls a short pool started him with when `report`'s
/// seed was made (`shuffle::make_room`).
fn start_souls(new_game: &mut NewGame, report: &Report) {
    let held = |s: &Soul| (report.start.items.iter()).any(|h| s.actor == h.item.as_str());
    let souls = FOES.iter().map(|f| &f.soul);
    let started: Vec<_> = (souls.filter(|s| s.shuffled(new_game) && held(s))).collect();
    (started.iter()).for_each(|s| new_game.start.at_least(s.item, 1));
}

/// The hint each of `stones` reads, in their order.
fn hints(stones: &[StoneHint]) -> Vec<Hint> {
    (stones.iter())
        .map(|s| Hint {
            kind: s.kind,
            place: match (&s.way, s.place.as_str()) {
                (Some(said), _) => Place::Way(said.way.clone()),
                (None, _) if s.kind == Kind::Dog => match Dog::from_word(&s.item) {
                    Some(dog) => Place::Dog {
                        dog,
                        area: s.area.clone(),
                    },
                    None => Place::Area(s.area.clone()),
                },
                (None, "") if is_words(s) => Place::Words(s.area.clone()),
                (None, "") => Place::Area(s.area.clone()),
                (None, name) => Place::Check {
                    area: s.area.clone(),
                    name: name.to_owned(),
                },
            },
            item: (s.kind.is_item() && !s.item.is_empty()).then(|| ItemName::of(&s.item)),
            hash: s.hash,
        })
        .collect()
}

/// Whether `s` reads another slot's check, which a report keeps as its words
/// twice, for the area and its name, and with no spot of this seed's
/// ([`crate::hints::on_stones`]).
fn is_words(s: &StoneHint) -> bool {
    s.kind.is_item() && s.hash.is_none() && s.area == s.area_name
}

/// What a frozen seed places: each of `report`'s spots holding its item,
/// a disguised trap as the trap the disguise is drawn for again, then each
/// check the seed shuffles that the report lacks (it went live after the
/// seed was made) holding its own. With the spots kept and impossible on
/// the seed, by hash. A check that has since become none ([`retired`])
/// is left as the game has it, and any other report check `checks`
/// doesn't have refuses the seed. `junk` says what is ([`ice_traps::is_junk`]).
#[allow(clippy::type_complexity)]
pub(super) fn placements<'a>(
    checks: &'a [ItemCheck],
    report: &'a Report,
    new_game: &NewGame,
    junk: impl Fn(&ItemName) -> Result<bool>,
) -> Result<(Vec<Placement<'a>>, Vec<u64>, HashSet<u64>)> {
    let mut placements = Vec::new();
    let mut gone = Vec::new();
    retired(report, junk)?;
    let spots = || report.spots.iter().filter(|s| !excluded(s.hash));
    for s in spots() {
        let Some(check) = checks.iter().find(|c| c.hash == s.hash) else {
            gone.push(holding(s));
            continue;
        };
        let held = ItemName::of(&s.item);
        let item = match ice_traps::is_trap(&held) {
            true => ice_traps::pooled(),
            false => held,
        };
        placements.push(Placement { check, item });
    }
    if !gone.is_empty() {
        bail!(
            "this version doesn't know the seed's check {}",
            gone.join(", ")
        );
    }
    let mut kept: Vec<u64> = spots().filter(|s| s.kept).map(|s| s.hash).collect();
    let placed: HashSet<u64> = spots().map(|s| s.hash).collect();
    for p in shuffle::unshuffled(checks, new_game)? {
        if !placed.contains(&p.check.hash) {
            kept.push(p.check.hash);
            placements.push(p);
        }
    }
    let impossible = spots().filter(|s| s.impossible).map(|s| s.hash).collect();
    Ok((placements, kept, impossible))
}

/// Refuses `report` where a check that has since become none ([`excluded`])
/// held an item the seed would miss: anything but a trap or `junk`, or the
/// last ammo pack of its kind, which a check can need.
fn retired(report: &Report, junk: impl Fn(&ItemName) -> Result<bool>) -> Result<()> {
    let (gone, stay): (Vec<&Spot>, Vec<&Spot>) =
        (report.spots.iter()).partition(|s| excluded(s.hash));
    let mut missed = Vec::new();
    for s in gone.into_iter().filter(|s| !s.kept) {
        let held = ItemName::of(&s.item);
        let spare = || !packs::is_ammo(&held) || stay.iter().any(|o| o.item == s.item);
        match ice_traps::is_trap(&held) || (spare() && junk(&held)?) {
            true => log::info!(
                "Seed {}: left out {}, no check any more",
                report.seed,
                holding(s)
            ),
            false => missed.push(holding(s)),
        }
    }
    ensure!(
        missed.is_empty(),
        "this version no longer has a check where the seed put an item Link may need. The version \
         that made the seed still plays it: {}",
        missed.join(", ")
    );
    Ok(())
}

/// Where `s` is and what it holds, for a message.
fn holding(s: &Spot) -> String {
    format!("{}: {} holding {}", s.area_name, s.name(), s.item_name)
}

/// The logic world `new_game` makes from `book`, the seed's own copy of
/// the book where it lays keys ([`layouts::book`]), and the seed
/// `placements` hold played through it, Link starting with `have`: what
/// the report's rounds, Way of the Hero and rules read, with no fill run.
pub(super) fn played<'a>(
    romfs: &Romfs,
    book: &Book,
    checks: &'a [ItemCheck],
    placements: &[Placement<'a>],
    new_game: &Rolled,
    have: &Have,
) -> Result<(World, Option<Arc<Book>>, Filled<'a>)> {
    let mut at: HashMap<u64, &str> = checks.iter().map(|c| (c.hash, keys::held(c))).collect();
    at.extend(placements.iter().map(|p| (p.check.hash, p.item.get())));
    let (data, ctx) = (&mut Data::read(romfs, checks)?, new_game.ctx());
    let laid = layouts::book(data, book, &ctx, checks, new_game, &at)?;
    let world = World::from_data(data, laid.as_deref().unwrap_or(book), &ctx, checks)?;
    let play = world.play(have, &at);
    let filled = Filled {
        placements: placements.to_vec(),
        unprovable: vec![],
        excluded: vec![],
        play,
        at,
        stuck: vec![],
    };
    Ok((world, laid, filled))
}

/// The spend sim's verdict on a seed ([`crate::logic::spend`]), replayed
/// from its report and the settings and extras it was made with: why the
/// worst player keeps Link from Ganondorf, or `None`.
pub fn spend_sim(
    romfs: &Romfs,
    settings: &Settings,
    extras: &Extras,
    report: &Report,
) -> Result<Option<String>> {
    ensure!(
        extras.ap.is_none(),
        "an Archipelago seed's items are its world's to place"
    );
    let mut new_game = super::seed::settled(romfs, settings, extras, report.seed)?;
    pin(romfs, &mut new_game, report)?;
    let checks = crate::holders::roster::dealt(romfs, &new_game)?;
    let (placements, ..) =
        placements(&checks, report, &new_game, |i| ice_traps::is_junk(romfs, i))?;
    let start = held::start(&new_game);
    let book = Book::built_in()?;
    let (world, laid, filled) = played(romfs, book, &checks, &placements, &new_game, &start)?;
    ensure!(
        world.beaten(&filled.play.have),
        "logic today doesn't beat this seed, so the sim has nothing to check"
    );
    let sim = Sim::new(&world, laid.as_deref().unwrap_or(book), &new_game.ctx())?;
    Ok(sim.stuck(&world, &start, &filled.at, &filled.play))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::chest;
    use crate::generate::Held;
    use crate::settings::{Setting, Words};
    use crate::starting::Start;
    use crate::vocab::Item;

    /// A report of `spots`, each `(hash, item)` in area `FakeArea`.
    fn report(spots: &[(u64, &str)]) -> Report {
        Report {
            spots: (spots.iter())
                .map(|&(hash, item)| Spot {
                    hash,
                    area: "FakeArea".into(),
                    area_name: "Fake Area".into(),
                    chest_name: format!("Fake Chest {hash}"),
                    item: item.into(),
                    item_name: format!("Fake {item}"),
                    ..Default::default()
                })
                .collect(),
            ..crate::generate::fixture::report(7)
        }
    }

    /// Fake junk for [`placements`].
    #[allow(clippy::unnecessary_wraps)]
    fn junk(item: &ItemName) -> Result<bool> {
        Ok(*item == "Item_J" || packs::is_ammo(item))
    }

    #[test]
    fn a_frozen_seed_places_its_reports_items() {
        needs_names!();
        let checks = [
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
        ];
        let report = report(&[(1, "Item_B"), (2, "Item_A")]);
        let (placed, kept, _) = placements(&checks, &report, &NewGame::default(), junk).unwrap();
        let at: Vec<(u64, &str)> = placed
            .iter()
            .map(|p| (p.check.hash, p.item.get()))
            .collect();
        assert_eq!(at, [(1, "Item_B"), (2, "Item_A")]);
        assert!(kept.is_empty());
    }

    /// A check that went live after the seed was made holds its own item,
    /// kept out of the shuffle.
    #[test]
    fn a_check_the_report_lacks_keeps_its_own_item() {
        needs_names!();
        let checks = [
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
            chest(3, &ItemName::of("Item_C")),
        ];
        let report = report(&[(1, "Item_B"), (2, "Item_A")]);
        let (placed, kept, _) = placements(&checks, &report, &NewGame::default(), junk).unwrap();
        let new = placed.iter().find(|p| p.check.hash == 3).unwrap();
        assert_eq!(new.item, "Item_C");
        assert_eq!(kept, [3]);
    }

    /// A check this version dropped stops the build, naming the check and
    /// what it held, rather than leave its item out.
    #[test]
    fn a_report_check_the_code_dropped_refuses_the_build() {
        needs_names!();
        let checks = [chest(1, &ItemName::of("Item_A"))];
        let report = report(&[(1, "Item_A"), (9, "Item_B")]);
        let Err(e) = placements(&checks, &report, &NewGame::default(), junk) else {
            panic!("a dropped check built");
        };
        let e = e.to_string();
        assert!(
            e.contains("Fake Area: Fake Chest 9 holding Fake Item_B"),
            "{e}"
        );
    }

    /// A crate that was a check when the seed was made holds nothing of the
    /// seed's now: junk there is left out, and an item isn't.
    #[test]
    fn a_retired_check_goes_unless_the_seed_would_miss_its_item() {
        needs_names!();
        let checks = [chest(1, &ItemName::of("Item_A"))];
        let crate_ = oot_api::Placement::DMCGSLateCrate.hash();
        let build = |spots: &[(u64, &str)]| {
            let report = report(spots);
            let made = placements(&checks, &report, &NewGame::default(), junk);
            made.map(|(placed, kept, _)| (placed.len(), kept))
                .map_err(|e| e.to_string())
        };
        let ammo = packs::forms().next().unwrap().get();
        let trap = ice_traps::DISGUISED[0].as_str();
        for (stays, goes) in [("Item_A", "Item_J"), ("Item_A", trap), (ammo, ammo)] {
            assert_eq!(build(&[(1, stays), (crate_, goes)]), Ok((1, vec![])));
        }
        for (stays, missed) in [("Item_A", "Item_B"), ("Item_A", ammo)] {
            let e = build(&[(1, stays), (crate_, missed)]).unwrap_err();
            let held = format!("holding Fake {missed}");
            assert!(
                e.contains("no longer has a check") && e.contains(&held),
                "{e}"
            );
        }
    }

    #[test]
    fn a_disguised_trap_is_pinned_as_the_trap() {
        needs_names!();
        let checks = [chest(1, &ItemName::of("Item_A"))];
        let disguised = ice_traps::DISGUISED[0].clone();
        let report = report(&[(1, &disguised)]);
        let (placed, ..) = placements(&checks, &report, &NewGame::default(), junk).unwrap();
        assert_eq!(placed[0].item, ice_traps::POOLED);
    }

    #[test]
    fn a_frozen_seed_starts_with_the_souls_its_report_did() {
        needs_names!();
        let mut report = report(&[]);
        report.start.items = [Item::GuaySoul, Item::MoblinSoul]
            .map(|i| Held {
                item: i.held().unwrap().to_string(),
                name: String::new(),
                count: 1,
                from: vec![],
                via: None,
            })
            .to_vec();
        let small = NewGame {
            on: Words::of([Setting::EnemySoulsSmall]),
            ..NewGame::default()
        };
        let mut game = small.clone();
        start_souls(&mut game, &report);
        // The Moblin's is a Tough one, which this seed doesn't shuffle.
        assert_eq!(game.start, Start::of(&[Item::GuaySoul]));
    }

    #[test]
    fn frozen_keeps_barren_hints() {
        let stone = |name: &str, kind, area: &str, hash| StoneHint {
            kind,
            name: name.into(),
            area: area.into(),
            area_name: String::new(),
            place: String::new(),
            item: if kind == Kind::Item { "Item_A" } else { "" }.into(),
            item_name: String::new(),
            hash,
            way: None,
        };
        let stones = [
            stone("FakeStone1", Kind::Barren, "FakeLake", None),
            stone("FakeStone2", Kind::Item, "FakeLake", Some(1)),
            stone("FakeStone3", Kind::Barren, "FakeHill", None),
        ];
        let got = hints(&stones);
        let kinds: Vec<_> = got.iter().map(|h| h.kind).collect();
        assert_eq!(kinds, [Kind::Barren, Kind::Item, Kind::Barren]);
        assert_eq!(got[0].place, Place::Area("FakeLake".into()));
        assert!(got[0].item.is_none() && got[0].hash.is_none());
    }

    /// `hint` on a stone, through the report on disk and back.
    fn kept(hint: &Hint) -> Vec<StoneHint> {
        let stones = crate::hints::on_stones(
            &["FakeStone1".to_owned()],
            std::slice::from_ref(hint),
            crate::names::pretty,
            |i| i.to_string(),
        );
        serde_json::from_value(serde_json::to_value(&stones).unwrap()).unwrap()
    }

    #[test]
    fn frozen_keeps_another_slot_s_check_as_its_words() {
        let hint = |place, hash| Hint {
            kind: Kind::Item,
            place,
            item: Some(ItemName::of("Item_A")),
            hash,
        };
        let theirs = hint(Place::Words("Fake Pot 3 (Fake Player)".into()), None);
        assert_eq!(hints(&kept(&theirs)), [theirs]);
        // An area whose id reads as its name is still an area.
        let ours = hint(Place::Area("Fakeville".into()), Some(1));
        assert_eq!(hints(&kept(&ours)), [ours]);
        // A report from before hints kept their check names the area by its id.
        let old = hint(Place::Area("FakeHill".into()), None);
        assert_eq!(hints(&kept(&old)), [old]);
    }

    #[test]
    fn frozen_keeps_door_hints() {
        let way = crate::hints::door::Way {
            exit: "fake-hill>fake-lake".into(),
            target: "fake-lake>fake-hill".into(),
            back: None,
            from: "FakeHill".into(),
            vanilla: "FakeLake".into(),
            to: "FakeField".into(),
        };
        let hint = Hint {
            kind: Kind::Door,
            place: Place::Way(way),
            item: None,
            hash: None,
        };
        let stones = kept(&hint);
        assert_eq!(stones[0].kind, Kind::Door);
        assert_eq!(stones[0].area, "FakeHill");
        assert_eq!(stones[0].way.as_ref().unwrap().to_name, "Fake Field");
        assert_eq!(hints(&stones), [hint]);
    }

    #[test]
    fn frozen_keeps_dog_hints() {
        let hint = crate::hints::dog::hint(Dog::Richard, "FakeLake".into());
        let stones = kept(&hint);
        assert_eq!(stones[0].item_name, "Richard");
        assert_eq!(hints(&stones), [hint]);
    }

    #[test]
    fn each_stone_gives_back_what_it_read() {
        let stone = |hash, place: &str| StoneHint {
            kind: Kind::Item,
            name: format!("FakeStone{hash}"),
            area: format!("FakeArea{hash}"),
            area_name: String::new(),
            place: place.into(),
            item: "Item_A".into(),
            item_name: String::new(),
            hash: Some(hash),
            way: None,
        };
        // Repeats come in no fixed turn, so each stone keeps its own.
        let stones = [1, 2, 1, 3, 2].map(|h| stone(h, ""));
        let hashes: Vec<_> = hints(&stones).iter().map(|h| h.hash).collect();
        assert_eq!(hashes, [1, 2, 1, 3, 2].map(Some));
        let name = "Fake Chest".to_owned();
        let area = "FakeArea4".to_owned();
        let got = hints(&[stone(4, &name)]);
        assert_eq!(got[0].place, Place::Check { area, name });
    }
}
