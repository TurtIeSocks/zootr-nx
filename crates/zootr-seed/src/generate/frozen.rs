//! A seed built again from its report with every placement pinned, the
//! way an Archipelago seed is built from its file: what a run's reinstall
//! builds, so a change to fill never moves an item under its save.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};
use ounce_romfs::Romfs;

use super::{Extras, Report, Rolled, StoneHint};
use crate::checks::ItemCheck;
use crate::entrances::{Entrances, Shuffle, Table};
use crate::fill::Filled;
use crate::hints::{Hint, Place};
use crate::known::ItemName;
use crate::logic::spend::{self, Sim};
use crate::logic::{Data, World, held};
use crate::rules::Book;
use crate::settings::{NewGame, Settings};
use crate::shuffle::{self, Placement};
use crate::{ice_traps, keys, prices};

/// Pin `new_game`'s doors, starts and stone hints to `report`'s. Prices
/// roll from the seed as they always did: reports don't keep them.
pub(super) fn pin(romfs: &Romfs, new_game: &mut Rolled, report: &Report) -> Result<()> {
    let shuffle = Shuffle::of(new_game);
    if shuffle.any() {
        let table = Table::read(romfs)?;
        let known: Vec<(&str, &str)> = (report.entrances.iter())
            .map(|d| (d.id.as_str(), d.dungeon.as_str()))
            .collect();
        let doors = Entrances::known(&table, &shuffle, &known)?;
        let hidden: Vec<&str> = (shuffle.shuffled(&table)?.into_iter())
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
        new_game.warp_pins = Some(report.warps.clone());
    }
    if new_game.stone_hints.on() {
        match report.stones.is_empty() {
            true => log::info!(
                "Seed {}: its report keeps no stone hints, so they're chosen again",
                report.seed
            ),
            false => new_game.given_hints = Some(hints(&report.stones)),
        }
    }
    let rolled = (prices::Seller::ALL.iter()).any(|s| new_game.prices.of(*s).mode.rolls());
    if rolled {
        log::info!(
            "Seed {}: its report keeps no prices, so they roll from the seed as before",
            report.seed
        );
    }
    Ok(())
}

/// The hint each of `stones` reads, in their order.
fn hints(stones: &[StoneHint]) -> Vec<Hint> {
    (stones.iter())
        .map(|s| Hint {
            kind: s.kind,
            place: match (&s.way, s.place.as_str()) {
                (Some(said), _) => Place::Way(said.way.clone()),
                (None, "") if is_words(s) => Place::Words(s.area.clone()),
                (None, "") => Place::Area(s.area.clone()),
                (None, name) => Place::Check {
                    area: s.area.clone(),
                    name: name.to_owned(),
                },
            },
            item: (!s.item.is_empty()).then(|| ItemName::of(&s.item)),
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
/// the seed, by hash. A report check `checks` doesn't have refuses it.
#[allow(clippy::type_complexity)]
pub(super) fn placements<'a>(
    checks: &'a [ItemCheck],
    report: &'a Report,
    new_game: &NewGame,
) -> Result<(Vec<Placement<'a>>, Vec<u64>, HashSet<u64>)> {
    let mut placements = Vec::new();
    let mut gone = Vec::new();
    for s in &report.spots {
        let Some(check) = checks.iter().find(|c| c.hash == s.hash) else {
            gone.push(format!(
                "{}: {} holding {}",
                s.area_name,
                s.name(),
                s.item_name
            ));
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
    let mut kept: Vec<u64> = (report.spots.iter())
        .filter(|s| s.kept)
        .map(|s| s.hash)
        .collect();
    let placed: HashSet<u64> = report.spots.iter().map(|s| s.hash).collect();
    for p in shuffle::unshuffled(checks, new_game)? {
        if !placed.contains(&p.check.hash) {
            kept.push(p.check.hash);
            placements.push(p);
        }
    }
    let impossible = (report.spots.iter())
        .filter(|s| s.impossible)
        .map(|s| s.hash)
        .collect();
    Ok((placements, kept, impossible))
}

/// The logic world `new_game` makes, and the seed `placements` hold played
/// through it from a new game: what the report's rounds, Way of the Hero
/// and rules read, with no fill run.
pub(super) fn played<'a>(
    romfs: &Romfs,
    checks: &'a [ItemCheck],
    placements: &[Placement<'a>],
    new_game: &Rolled,
) -> Result<(World, Filled<'a>)> {
    let book = Book::built_in()?;
    let mut data = Data::read(romfs, checks)?;
    let world = World::from_data(&mut data, book, &new_game.ctx(), checks)?;
    let mut at: HashMap<u64, &str> = checks.iter().map(|c| (c.hash, keys::held(c))).collect();
    at.extend(placements.iter().map(|p| (p.check.hash, p.item.get())));
    let play = world.play(&held::start(new_game), &at);
    let filled = Filled {
        placements: placements.to_vec(),
        unprovable: vec![],
        excluded: vec![],
        play,
        at,
        stuck: vec![],
    };
    Ok((world, filled))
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
    let (placements, ..) = placements(&checks, report, &new_game)?;
    let (world, filled) = played(romfs, &checks, &placements, &new_game)?;
    ensure!(
        world.beaten(&filled.play.have),
        "logic today doesn't beat this seed, so the sim has nothing to check"
    );
    let sim = Sim::new(&world, Book::built_in()?, &new_game.ctx())?;
    let start = held::start(&new_game);
    let stuck = sim.stuck(&world, &start, &filled.at, &filled.play);
    let warned = !spend::refuses(new_game.keys);
    Ok(stuck.map(|why| match warned {
        true => {
            format!("{why} (Vanilla keys: the game's own placements, which generate only warns of)")
        }
        false => why,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::chest;
    use crate::generate::{Extras, Spot, frozen, generate};
    use crate::hints::Kind;
    use crate::progress::Run;
    use crate::settings::{
        self, DungeonEntrances, IceTraps, OpenForest, Setting, Settings, StoneHints,
    };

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

    #[test]
    fn a_frozen_seed_places_its_reports_items() {
        needs_names!();
        let checks = [
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
        ];
        let report = report(&[(1, "Item_B"), (2, "Item_A")]);
        let (placed, kept, _) = placements(&checks, &report, &NewGame::default()).unwrap();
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
        let (placed, kept, _) = placements(&checks, &report, &NewGame::default()).unwrap();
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
        let Err(e) = placements(&checks, &report, &NewGame::default()) else {
            panic!("a dropped check built");
        };
        let e = e.to_string();
        assert!(
            e.contains("Fake Area: Fake Chest 9 holding Fake Item_B"),
            "{e}"
        );
    }

    #[test]
    fn a_disguised_trap_is_pinned_as_the_trap() {
        needs_names!();
        let checks = [chest(1, &ItemName::of("Item_A"))];
        let disguised = ice_traps::DISGUISED[0].clone();
        let report = report(&[(1, &disguised)]);
        let (placed, ..) = placements(&checks, &report, &NewGame::default()).unwrap();
        assert_eq!(placed[0].item, ice_traps::POOLED);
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

    /// A seed built again from its report under another seed number, whose
    /// fill would draw another seed, places, leads and hints as the report
    /// says.
    #[test]
    fn a_frozen_build_keeps_the_reports_seed_whatever_the_draw() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("frozen");
        let settings = settings::favorites::randomizer_and(Settings::from([
            (Setting::OpenForest, OpenForest::Open.into()),
            (Setting::KakarikoGate, true.into()),
            (
                Setting::ShuffleDungeonEntrances,
                DungeonEntrances::On.into(),
            ),
            (Setting::ShuffleSpawns, true.into()),
            (Setting::Hints, StoneHints::Always.into()),
            (Setting::IceTraps, IceTraps::Lots.into()),
        ]));
        let extras = Extras {
            exclude: crate::check_names::all()
                .values()
                .step_by(40)
                .cloned()
                .collect(),
            ..Extras::default()
        };
        let run = Run::silent();
        let made = generate(&romfs, &dir.join("a"), 1, &settings, &extras, &run).unwrap();
        assert!(made.spots.iter().any(|s| s.excluded));
        assert!(!made.entrances.is_empty() && !made.stones.is_empty());
        assert!(
            made.spots
                .iter()
                .any(|s| ice_traps::is_trap(&ItemName::of(&s.item)))
        );
        let drawn = generate(&romfs, &dir.join("b"), 2, &settings, &extras, &run).unwrap();
        // A trap's disguise is drawn again, from the seed: it stays a trap.
        let items = |r: &Report| -> Vec<(u64, ItemName)> {
            let item = |s: &Spot| match ItemName::of(&s.item) {
                held if ice_traps::is_trap(&held) => ice_traps::pooled(),
                held => held,
            };
            let mut at: Vec<_> = r.spots.iter().map(|s| (s.hash, item(s))).collect();
            at.sort();
            at
        };
        assert_ne!(items(&made), items(&drawn), "the other draw moves items");
        let again = frozen(&romfs, &dir.join("c"), 2, &settings, &extras, &made, &run).unwrap();
        assert_eq!(items(&again), items(&made));
        let excluded = |r: &Report| -> Vec<u64> {
            let listed = r.spots.iter().filter(|s| s.excluded);
            listed.map(|s| s.hash).collect()
        };
        assert_eq!(excluded(&again), excluded(&made));
        assert_eq!(again.entrances, made.entrances);
        assert_eq!(again.spawns, made.spawns);
        assert_eq!(again.stones, made.stones);
        assert_eq!(again.start, made.start);
    }
}
