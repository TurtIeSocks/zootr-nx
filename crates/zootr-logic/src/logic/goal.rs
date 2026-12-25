//! Where a seed is beaten: each exit into Ganondorf's stage with what it
//! needs, the win condition and the tower's keys included.

use anyhow::{Result, ensure};
use oot_api::Ability;

use super::{Scan, eras_of};
use crate::known::{MapName, map};
use crate::rules::{Book, Ctx, Need};
use crate::world::{Era, NO_START_POS};

/// Where the seed is beaten: Ganondorf's stage.
pub const GOAL: &MapName = map::GANONDORF_STAGE;

/// Where `ctx`'s seed is won: with Triforce Hunt, at `start`, once its
/// goal holds, wherever Link stands. Otherwise each exit into [`GOAL`]:
/// the room it leaves from, which `at` finds, and what it needs.
pub(super) fn exits(
    book: &Book,
    ctx: &Ctx,
    scan: &Scan,
    rooms: &super::rooms::RoomPlaces,
    at: &impl Fn(&str, Era) -> Result<usize>,
    start: usize,
) -> Result<Vec<(usize, Need)>> {
    if let Some(win) = &ctx.win {
        let need = crate::goals::Goal::parse(win)?.need(book, ctx)?;
        return Ok(vec![(start, need)]);
    }
    let mut goal = Vec::new();
    for rule in book.exits.iter().filter(|r| r.to == GOAL) {
        // He waits past it once his soul is found.
        let soul = book.resolve(Ability::SoulGanon, ctx)?;
        let need = Need::All(vec![book.need(&rule.expr, ctx)?, soul]);
        for era in eras_of(&scan.places, &rule.from) {
            // The tower's boss key door, as on the exit's own edge.
            let need = match super::worst::boss_door_need(book, rooms, &rule.to, era, ctx)? {
                Some(keys) => Need::All(vec![need.clone(), keys]),
                None => need.clone(),
            };
            for from in rooms.leave(&rule.from, &rule.to, NO_START_POS)? {
                goal.push((at(&from, era)?, need.clone()));
            }
        }
    }
    ensure!(!goal.is_empty(), "no exit into {GOAL}");
    Ok(goal)
}

#[cfg(test)]
mod tests {
    use super::super::World;
    use super::super::tests::{adult_edges, world};
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::keys;
    use crate::known::{ItemName, ours};
    use crate::rules::{Have, holding};
    use crate::settings::{Bombchus, Bridge, NewGame, Setting, Trials, Words};
    use crate::vocab::{Beat, Item};

    /// What the tower's climb asks past the trials, the collapse's
    /// Longshot and bombs included.
    const CLIMB: [Item; 6] = [
        Item::MagicMeter,
        Item::Bow,
        Item::LightArrows,
        Item::MasterSword,
        Item::Longshot,
        Item::BombBag,
    ];
    /// One way through each trial: Forest and Shadow share the Hover
    /// Boots, Shadow, Fire and Light the Golden Gauntlets, Spirit and
    /// Light the Hookshot. The Forest wants Din's Fire or Fire Arrows.
    const TRIALS: [Item; 10] = [
        Item::HoverBoots,
        Item::DinsFire,
        Item::Bottle,
        Item::MegatonHammer,
        Item::GoldenGauntlets,
        Item::LensOfTruth,
        Item::Hookshot,
        Item::MirrorShield,
        Item::BombchusSmall,
        Item::Longshot,
    ];

    #[test]
    fn the_bridge_needs_what_its_setting_says() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut bosses = Have::default();
        bosses.add(&Beat::BongoBongo.id());
        bosses.add(&Beat::Twinrova.id());
        let medallions = holding(&[
            Item::ForestMedallion,
            Item::FireMedallion,
            Item::WaterMedallion,
            Item::ShadowMedallion,
            Item::SpiritMedallion,
            Item::LightMedallion,
        ]);
        let up = |bridge: Bridge, have: &Have| {
            let new_game = NewGame {
                bridge,
                bridge_custom: "1 of medallions".into(),
                ..Default::default()
            };
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let book = Book::built_in().unwrap();
            let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
            let edges = adult_edges(&world, map::MARKET_ADULT, map::GANON_CASTLE);
            assert!(!edges.is_empty());
            edges.iter().any(|e| e.need.met(have, Era::Adult))
        };
        let none = Have::default();
        assert!(up(Bridge::Vanilla, &bosses));
        assert!(!up(Bridge::Vanilla, &medallions) && !up(Bridge::Vanilla, &none));
        assert!(up(Bridge::SixMedallions, &medallions));
        assert!(!up(Bridge::SixMedallions, &bosses) && !up(Bridge::SixMedallions, &none));
        let forest = holding(&[Item::ForestMedallion]);
        assert!(up(Bridge::Custom, &forest) && !up(Bridge::Custom, &none));
        assert!(up(Bridge::Open, &none));
    }

    #[test]
    fn all_six_trials_need_each_trials_items_and_done_only_the_climb() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (climb, trials) = (CLIMB, TRIALS);
        // Bombchus at their default cap, as a new game's settings have it.
        let chus = Bombchus::Free.at();
        // Holding every dungeon key, as keys from the start give: the tower's
        // boss door asks for Ganon's Castle's.
        // The trials' silver rupees, each taken: vanilla rupees are flags
        // logic sets once Link reaches them, never items held.
        let book = crate::rules::Book::built_in().unwrap();
        let taken: Vec<String> = (crate::holders::silver::numbered())
            .filter(|(_, p)| p.map == map::INSIDE_GANON_CASTLE.get())
            .flat_map(|(_, p)| book.rupees_of(&p.slug))
            .collect();
        let tower = |trials: Trials, have: &Have| {
            let mut have = have.clone();
            crate::keys::SINGLES.iter().for_each(|k| have.add(k));
            taken.iter().for_each(|w| have.set(w));
            let have = &have;
            let world = world(&romfs, &[trials.at(), chus]);
            // The castle is live: the trials gate the lobby's way up the tower.
            let room = |n: u32| format!("{}#{n:02}", map::INSIDE_GANON_CASTLE);
            let edges = adult_edges(&world, &room(1), &room(19));
            assert!(!edges.is_empty());
            let goal = world.goal.iter().any(|(_, n)| n.met(have, Era::Adult));
            (edges.iter().any(|e| e.need.met(have, Era::Adult)), goal)
        };
        assert_eq!(tower(Trials::Done, &holding(&climb)), (true, true));
        for drop in [Item::Longshot, Item::BombBag] {
            let short: Vec<Item> = climb.iter().copied().filter(|i| *i != drop).collect();
            assert_eq!(
                tower(Trials::Done, &holding(&short)),
                (true, false),
                "the collapse: {drop}"
            );
        }
        assert_eq!(tower(Trials::AllSix, &holding(&climb)), (false, false));
        let all = [&climb[..], &trials[..]].concat();
        assert_eq!(tower(Trials::AllSix, &holding(&all)), (true, true));
        // The Longshot is a Hookshot too, so the Hookshot goes with it.
        let hooks = [Item::Hookshot, Item::Longshot];
        let drops = (trials.iter().filter(|i| **i != hooks[0])).map(std::slice::from_ref);
        for drop in drops.chain([&hooks[..]]) {
            let less: Vec<Item> = all.iter().copied().filter(|i| !drop.contains(i)).collect();
            assert_eq!(
                tower(Trials::AllSix, &holding(&less)),
                (false, false),
                "{drop:?}"
            );
        }
    }

    /// The exit into his stage stands at the top of the tower, so a win asks
    /// for the way up: each floor's enemies beaten.
    #[test]
    fn a_win_waits_for_the_towers_floors() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[Trials::Done.at(), Bridge::Open.at()]);
        let top = format!("{}#63", map::INSIDE_GANON_CASTLE);
        for (at, _) in &world.goal {
            assert_eq!(world.places[*at].0, top);
        }
        let mut have = Have::default();
        world.items().iter().for_each(|i| have.add(i));
        assert!(!world.beaten(&have), "every item, and no floor cleared");
        assert!(world.beaten(&world.play(&have, &Default::default()).have));
    }

    /// With the silver rupees moved, all six trials want the four trials'
    /// rupees too.
    #[test]
    fn all_six_trials_need_the_four_trials_silver_rupees_when_they_move() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::built_in().unwrap();
        let new_game = crate::settings::NewGame {
            on: Words::of([Trials::AllSix.at(), Bombchus::Free.at()]),
            silver_rupees: crate::settings::SilverRupees::Shuffled,
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let mut have = holding(&[&CLIMB[..], &TRIALS[..]].concat());
        keys::SINGLES.iter().for_each(|k| have.add(k));
        let beaten = |have: &Have| world.goal.iter().any(|(_, n)| n.met(have, Era::Adult));
        assert!(!beaten(&have), "without the trials' rupees");
        let castle = crate::holders::silver::numbered()
            .filter(|(_, p)| p.map == map::INSIDE_GANON_CASTLE.get());
        for (nn, _) in castle {
            (0..crate::holders::silver::PER_PUZZLE)
                .for_each(|_| have.add(&crate::holders::silver::rupee(nn)));
        }
        assert!(beaten(&have));
    }

    /// With Ganon's soul shuffled, the same climb is no win without it.
    #[test]
    fn ganondorf_waits_for_his_soul_only_when_its_shuffled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::built_in().unwrap();
        let mut have = holding(&CLIMB);
        have.add(&crate::keys::boss_copy(Dungeon::GanonsCastle));
        let beaten = |setting: Setting, have: &Have| {
            let settings = crate::settings::Settings::new()
                .with(setting, true)
                .with(Setting::GanonsTrials, Trials::Done);
            let shuffled = crate::settings::NewGame::from_settings(&settings).unwrap();
            assert!(shuffled.on.has(Trials::Done));
            let new_game = crate::settings::NewGame {
                on: shuffled.on,
                ..crate::settings::NewGame::rings()
            };
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
            world.goal.iter().any(|(_, n)| n.met(have, Era::Adult))
        };
        let soul = Setting::ShuffleGanonsSoul;
        assert!(beaten(Setting::ShuffleBossSouls, &have));
        assert!(!beaten(soul, &have), "without his soul");
        have.add(ours::name::SOUL_GANON);
        assert!(beaten(soul, &have));
    }

    #[test]
    fn ganondorf_waits_for_ganons_castle_boss_key() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::built_in().unwrap();
        // The trials done, so the climb is all the rest the goal needs.
        let new_game = crate::settings::NewGame {
            on: Words::of([Trials::Done]),
            ..crate::settings::NewGame::rings()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let climb = || holding(&CLIMB);
        let beaten = |keys: &[ItemName]| {
            let mut have = climb();
            keys.iter().for_each(|k| have.add(k));
            world.goal.iter().any(|(_, n)| n.met(&have, Era::Adult))
        };
        let castle = Dungeon::GanonsCastle;
        let (boss, ring) = (crate::keys::boss_copy(castle), crate::keys::ring(castle));
        assert!(beaten(&[boss, ring]));
        assert!(!beaten(&[ring]), "the tower's boss key door");
        // The castle's one small key opens the Light Trial's door, which
        // the tower doesn't wait on once the trials are done.
        assert!(beaten(&[boss]), "the tower asks no small key");
    }
}
