//! Where a seed is beaten: each exit into Ganondorf's stage with what it
//! needs, the win condition and the tower's keys included, and whether
//! Link gets there.

use anyhow::{Result, ensure};

use super::{Scan, World, eras_of};
use crate::known::{Name, map};
use crate::rules::{Book, Ctx, Have, Need, parse};
use crate::world::Era;

/// Where the seed is beaten: Ganondorf's stage.
pub const GOAL: &Name = map::GANONDORF_STAGE;

/// Where `ctx`'s seed is won: with Triforce Hunt, at `start`, once its
/// goal holds, wherever Link stands. Otherwise each exit into [`GOAL`]:
/// its place, which `at` finds, and what it needs.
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
        let soul = book.need(&parse("soul-ganon")?, ctx)?;
        let need = Need::All(vec![book.need(&rule.expr, ctx)?, soul]);
        for era in eras_of(&scan.places, &rule.from) {
            // The tower's boss key door, as on the exit's own edge.
            let need = match super::worst::boss_door_need(book, rooms, &rule.to, era, ctx)? {
                Some(keys) => Need::All(vec![need.clone(), keys]),
                None => need.clone(),
            };
            goal.push((at(&rule.from, era)?, need));
        }
    }
    ensure!(!goal.is_empty(), "no exit into {GOAL}");
    Ok(goal)
}

impl World {
    /// Each exit into `GOAL`: its place and what it needs.
    pub fn goal(&self) -> &[(usize, Need)] {
        &self.goal
    }

    /// Whether Link reaches Ganondorf with `have`.
    pub fn beaten(&self, have: &Have) -> bool {
        self.beaten_at(&self.seen(have), have)
    }

    /// Whether Link reaches Ganondorf with `have` from the places `seen`.
    pub fn beaten_at(&self, seen: &[bool], have: &Have) -> bool {
        let era = |p: usize| self.places[p].1;
        self.goal
            .iter()
            .any(|(p, need)| seen[*p] && need.met(have, era(*p)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{adult_edges, world};
    use super::*;
    use crate::known::flag;
    use crate::rules::vocab::Beat;
    use crate::settings::{Bridge, NewGame};
    use crate::{checks, keys};

    /// What the tower's climb asks past the trials, the collapse's
    /// Longshot and bombs included.
    const CLIMB: [&str; 6] = [
        "item:magic-meter",
        "item:bow",
        "item:light-arrows",
        "item:master-sword",
        "item:longshot",
        "item:bomb-bag",
    ];
    /// One way through each trial: Forest and Shadow share the Hover
    /// Boots, Shadow, Fire and Light the Golden Gauntlets, Spirit and
    /// Light the Hookshot. The Forest wants Din's Fire or Fire Arrows.
    const TRIALS: [&str; 10] = [
        "item:hover-boots",
        "item:dins-fire",
        "item:bottle",
        "item:megaton-hammer",
        "item:golden-gauntlets",
        "item:lens-of-truth",
        "item:hookshot",
        "item:mirror-shield",
        "item:bombchus-small",
        "item:longshot",
    ];

    /// `words` held, by their rule words.
    fn holding(words: &[&str]) -> Have {
        let mut have = Have::default();
        for word in words {
            have.add(&crate::rules::vocab::id(word).unwrap());
        }
        have
    }

    #[test]
    fn the_bridge_needs_what_its_setting_says() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut bosses = Have::default();
        bosses.add(&Beat::BongoBongo.id());
        bosses.add(&Beat::Twinrova.id());
        let medallions = holding(&[
            "item:forest-medallion",
            "item:fire-medallion",
            "item:water-medallion",
            "item:shadow-medallion",
            "item:spirit-medallion",
            "item:light-medallion",
        ]);
        let up = |bridge: Bridge, have: &Have| {
            let new_game = NewGame {
                bridge,
                bridge_custom: "1 of medallions".into(),
                ..Default::default()
            };
            let checks = checks::dealt(&romfs, &new_game).unwrap();
            let book = Book::load().unwrap();
            let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
            let edges = adult_edges(&world, map::MARKET_ADULT, map::GANON_CASTLE);
            assert!(!edges.is_empty());
            edges.iter().any(|e| e.need.met(have, Era::Adult))
        };
        let none = Have::default();
        assert!(up(Bridge::Vanilla, &bosses));
        assert!(!up(Bridge::Vanilla, &medallions) && !up(Bridge::Vanilla, &none));
        assert!(up(Bridge::SixMedallions, &medallions));
        assert!(!up(Bridge::SixMedallions, &bosses) && !up(Bridge::SixMedallions, &none));
        let forest = holding(&["item:forest-medallion"]);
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
        let chus = crate::settings::value_word(crate::settings::BOMBCHUS, "free");
        // Holding every dungeon key, as keys from the start give: the tower's
        // boss door asks for Ganon's Castle's.
        // The trials' silver rupees, each taken: vanilla rupees are flags
        // logic sets once Link reaches them, never items held.
        let book = crate::rules::Book::load().unwrap();
        let taken: Vec<String> = (crate::silver::numbered())
            .filter(|(_, p)| p.map == map::INSIDE_GANON_CASTLE.get())
            .flat_map(|(_, p)| book.rupees_of(&p.slug))
            .collect();
        let tower = |trials: &str, have: &Have| {
            let mut have = have.clone();
            crate::keys::SINGLES.iter().for_each(|k| have.add(k));
            taken.iter().for_each(|w| have.set(w));
            let have = &have;
            let on = crate::settings::value_word(crate::settings::TRIALS, trials);
            let world = world(&romfs, &[&on, &chus]);
            // The castle is live: the trials gate the lobby's way up the tower.
            let room = |n: u32| format!("{}#{n:02}", map::INSIDE_GANON_CASTLE);
            let edges = adult_edges(&world, &room(1), &room(19));
            assert!(!edges.is_empty());
            let goal = world.goal().iter().any(|(_, n)| n.met(have, Era::Adult));
            (edges.iter().any(|e| e.need.met(have, Era::Adult)), goal)
        };
        assert_eq!(tower("done", &holding(&climb)), (true, true));
        for drop in ["item:longshot", "item:bomb-bag"] {
            let short: Vec<&str> = climb.iter().copied().filter(|i| *i != drop).collect();
            assert_eq!(
                tower("done", &holding(&short)),
                (true, false),
                "the collapse: {drop}"
            );
        }
        assert_eq!(tower("all-six", &holding(&climb)), (false, false));
        let all = [&climb[..], &trials[..]].concat();
        assert_eq!(tower("all-six", &holding(&all)), (true, true));
        // The Longshot is a Hookshot too, so the Hookshot goes with it.
        let hooks = ["item:hookshot", "item:longshot"];
        let drops = (trials.iter().filter(|i| **i != hooks[0])).map(std::slice::from_ref);
        for drop in drops.chain([&hooks[..]]) {
            let less: Vec<&str> = all.iter().copied().filter(|i| !drop.contains(i)).collect();
            assert_eq!(
                tower("all-six", &holding(&less)),
                (false, false),
                "{drop:?}"
            );
        }
    }

    /// With the silver rupees moved, all six trials want the four trials'
    /// rupees too.
    #[test]
    fn all_six_trials_need_the_four_trials_silver_rupees_when_they_move() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        let word = crate::settings::value_word;
        let on = [
            word(crate::settings::TRIALS, "all-six"),
            word(crate::settings::BOMBCHUS, "free"),
        ];
        let new_game = crate::settings::NewGame {
            on: on.into(),
            silver_rupees: crate::settings::SilverRupees::Shuffled,
            ..Default::default()
        };
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let mut have = holding(&[&CLIMB[..], &TRIALS[..]].concat());
        keys::SINGLES.iter().for_each(|k| have.add(k));
        let beaten = |have: &Have| world.goal().iter().any(|(_, n)| n.met(have, Era::Adult));
        assert!(!beaten(&have), "without the trials' rupees");
        let castle =
            crate::silver::numbered().filter(|(_, p)| p.map == map::INSIDE_GANON_CASTLE.get());
        for (nn, _) in castle {
            (0..crate::silver::PER_PUZZLE).for_each(|_| have.add(&crate::silver::rupee(nn)));
        }
        assert!(beaten(&have));
    }

    /// With Ganon's soul shuffled, the same climb is no win without it.
    #[test]
    fn ganondorf_waits_for_his_soul_only_when_its_shuffled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        let done = crate::settings::value_word(crate::settings::TRIALS, "done");
        let mut have = holding(&CLIMB);
        let n = keys::dungeon_in(flag::INSIDE_GANON_CASTLE).unwrap();
        have.add(&crate::key_tints::boss(n));
        let beaten = |setting: &str, have: &Have| {
            let mut settings = crate::settings::Settings::from([(setting.into(), true.into())]);
            settings.insert(crate::settings::TRIALS.into(), "done".into());
            let shuffled = crate::settings::NewGame::from_settings(&settings, &[]).unwrap();
            assert!(shuffled.on.contains(&done));
            let new_game = crate::settings::NewGame {
                on: shuffled.on,
                ..crate::settings::NewGame::rings()
            };
            let checks = checks::dealt(&romfs, &new_game).unwrap();
            let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
            world.goal().iter().any(|(_, n)| n.met(have, Era::Adult))
        };
        let soul = crate::settings::SHUFFLE_GANONS_SOUL;
        assert!(beaten(crate::settings::SHUFFLE_BOSS_SOULS, &have));
        assert!(!beaten(soul, &have), "without his soul");
        have.add(crate::souls::GANON);
        assert!(beaten(soul, &have));
    }

    #[test]
    fn ganondorf_waits_for_ganons_castle_boss_key() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        // The trials done, so the climb is all the rest the goal needs.
        let done = crate::settings::value_word(crate::settings::TRIALS, "done");
        let new_game = crate::settings::NewGame {
            on: [done].into(),
            ..crate::settings::NewGame::rings()
        };
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let n = keys::dungeon_in(flag::INSIDE_GANON_CASTLE).unwrap();
        let climb = || holding(&CLIMB);
        let beaten = |keys: &[String]| {
            let mut have = climb();
            keys.iter().for_each(|k| have.add(k));
            world.goal().iter().any(|(_, n)| n.met(&have, Era::Adult))
        };
        let (boss, ring) = (crate::key_tints::boss(n), crate::key_tints::ring(n));
        assert!(beaten(&[boss.clone(), ring.clone()]));
        assert!(!beaten(&[ring]), "the tower's boss key door");
        // The castle's one small key opens the Light Trial's door, which
        // the tower doesn't wait on once the trials are done.
        assert!(beaten(&[boss]), "the tower asks no small key");
    }
}
