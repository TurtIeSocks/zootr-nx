//! A bench seed: one shuffled in memory and never written, so a map can
//! show what Generate would deal without installing it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::deal::{Dealt, deal};
use super::seed::{Spotted, prepare, spotted, walked};
use super::{Extras, RoundEvent, Spot};
use crate::checks::ItemCheck;
use crate::fill::Filled;
use crate::logic::World;
use crate::logic::opened::{Opened, opened};
use crate::progress::Run;
use crate::rules::{Book, Have};
use crate::settings::Settings;

/// A seed dealt and played, with no mod written.
pub struct Bench {
    pub seed: u64,
    /// Each check with its item, its round and the Way of the Hero, as
    /// the seed's report would have them.
    pub spots: Vec<Spot>,
    /// The sources each round collects.
    pub events: Vec<RoundEvent>,
    /// How many rounds the playthrough numbers.
    pub rounds: u16,
    /// Every check the playthrough reaches.
    pub reached: HashSet<u64>,
    /// What opened each check reached.
    pub opened: Vec<Opened>,
    /// The game as dealt, its doors and starts rolled: what a card's way
    /// in is read from (`Standing::dealt`).
    pub new_game: super::Rolled,
}

/// Seed `seed` with `settings` and `extras` dealt as [`super::generate`]
/// deals it, logic read from `book`, and played: no mod written.
pub fn bench(
    romfs: &Romfs,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    book: &Arc<Book>,
) -> Result<Bench> {
    let _held = crate::per_seed::hold(romfs);
    let prepared = prepare(romfs, seed, settings, extras, None)?;
    let new_game = &prepared.new_game;
    let checks = crate::holders::roster::dealt(romfs, new_game)?;
    let fixed = prepared.place(extras);
    let run = Run::silent();
    let mut dealt = deal(romfs, &checks, seed, fixed, new_game, None, book, &run)?;
    let Spotted {
        mut spots, have, ..
    } = spotted(romfs, &mut dealt)?;
    let unfilled;
    let (world, filled) = match &dealt.filled {
        Some((world, filled)) => (world, filled),
        None => {
            unfilled = played(romfs, book, &checks, &dealt, &have)?;
            (&unfilled.0, &unfilled.1)
        }
    };
    let events = walked(world, &have, filled, &mut spots);
    super::need::worded(romfs, world, new_game, &mut spots, book)?;
    let rounds = (spots.iter().filter_map(|s| s.round))
        .chain(events.iter().map(|e| e.round))
        .max()
        .unwrap_or(0);
    Ok(Bench {
        seed,
        spots,
        events,
        rounds,
        reached: filled.play.reached.clone(),
        opened: opened(world, &have, &filled.at, &filled.play),
        new_game: dealt.new_game.clone(),
    })
}

/// A seed with no fill played as dealt: every check its placement's item,
/// else its own, for the spheres a filled seed's fill plays.
fn played<'a>(
    romfs: &Romfs,
    book: &Book,
    checks: &'a [ItemCheck],
    dealt: &Dealt<'a>,
    have: &Have,
) -> Result<(World, Filled<'a>)> {
    let world = World::build(romfs, book, &dealt.new_game.ctx(), checks)?;
    let mut at: HashMap<u64, &str> = (checks.iter())
        .map(|c| (c.hash, crate::keys::held(c)))
        .collect();
    at.extend(
        dealt
            .placements
            .iter()
            .map(|p| (p.check.hash, p.item.get())),
    );
    let filled = Filled {
        placements: dealt.placements.clone(),
        unprovable: vec![],
        excluded: vec![],
        play: world.play(have, &at),
        at,
        stuck: vec![],
    };
    Ok((world, filled))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use oot_api::{Ability, Check};

    use super::*;
    use crate::rules::data::BUILT_IN;

    fn placed(spots: &[Spot]) -> Vec<(u64, &str, Option<u16>, bool)> {
        let placed = spots
            .iter()
            .map(|s| (s.hash, s.item.as_str(), s.round, s.hero));
        placed.collect()
    }

    /// A Dev map card reads the whole way, as a playthrough's card does:
    /// the trail's chest behind the cracked wall asks for the wall on the
    /// way in, though at the chest it takes nothing.
    #[test]
    fn a_bench_card_reads_the_way_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        const WALLED_CHEST: u64 = Check::DMTChest.hash();
        let settings = crate::settings::favorites::randomizer();
        let book = Arc::new(Book::load().unwrap());
        let bench = bench(&romfs, 7, &settings, &Extras::default(), &book).unwrap();
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        let standing =
            crate::standing::Standing::dealt(&romfs, &book, &bench.new_game, &bench.spots, &gd);
        let steps = standing.unwrap().details(WALLED_CHEST).steps;
        let words: Vec<&str> = steps.iter().map(|s| s.words.as_str()).collect();
        assert!(
            words.iter().any(|w| w.contains(Ability::Explosives.word())),
            "{words:?}"
        );
    }

    /// The built-in book with Cuccos added to what `explosives` takes, as
    /// an edit to a rule file in the Dev app would have it.
    fn edited_book() -> Arc<Book> {
        let edited = (BUILT_IN.iter()).map(|&(path, text)| {
            let text = text.replace(
                r#"needs = "bombs or bombchus""#,
                r#"needs = "bombs or bombchus or item:cucco""#,
            );
            (path, text)
        });
        let tree: Vec<(&str, String)> = edited.collect();
        let tree: Vec<(&str, &str)> = tree.iter().map(|(p, t)| (*p, t.as_str())).collect();
        Arc::new(Book::from_tree(&tree).unwrap())
    }

    /// Whether `words` name the Cuccos beside the word that now holds them:
    /// the built-in book's reading of the edited rule.
    fn reads_built_in(words: &str) -> bool {
        let words = words.to_lowercase();
        words.contains("explosives or wake-up cucco")
    }

    /// The check cards' rules are read with the book the seed was played
    /// with.
    #[test]
    fn a_bench_words_its_checks_from_the_caller_s_book() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = crate::settings::favorites::randomizer();
        let bench = bench(&romfs, 7, &settings, &Extras::default(), &edited_book()).unwrap();
        let said: Vec<&str> = bench.spots.iter().map(|s| s.need_words.as_str()).collect();
        assert!(said.iter().any(|w| w.contains("Explosives")), "{said:?}");
        let built_in: Vec<_> = said.iter().filter(|w| reads_built_in(w)).collect();
        assert!(built_in.is_empty(), "{built_in:?}");
    }

    /// So are the ways in a card's details walk.
    #[test]
    fn a_bench_card_words_its_steps_from_the_caller_s_book() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = crate::settings::favorites::randomizer();
        let book = edited_book();
        let bench = bench(&romfs, 7, &settings, &Extras::default(), &book).unwrap();
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        let standing =
            crate::standing::Standing::dealt(&romfs, &book, &bench.new_game, &bench.spots, &gd);
        let standing = standing.unwrap();
        let said: Vec<String> = (bench.spots.iter())
            .flat_map(|s| standing.details(s.hash).steps)
            .map(|s| s.words)
            .collect();
        let built_in: Vec<_> = said.iter().filter(|w| reads_built_in(w)).collect();
        assert!(built_in.is_empty(), "{built_in:?}");
    }

    #[test]
    fn a_bench_deals_what_generate_installs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = crate::settings::favorites::randomizer();
        let extras = Extras::default();
        let book = Arc::new(Book::load().unwrap());
        let bench = bench(&romfs, 7, &settings, &extras, &book).unwrap();
        let dir = scratch::dir("bench-generate");
        let report = super::super::generate(&romfs, &dir, 7, &settings, &extras, &Run::silent());
        let report = report.unwrap();
        assert_eq!(placed(&bench.spots), placed(&report.spots));
        // Each check's card reads its rule: the bench words it as a seed does.
        let worded = |spots: &[Spot]| {
            spots
                .iter()
                .map(|s| (s.hash, s.need_words.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(worded(&bench.spots), worded(&report.spots));
        assert!(bench.spots.iter().all(|s| !s.need_words.is_empty()));
        assert_eq!(bench.events, report.events);
        assert!(bench.rounds > 1 && bench.spots.iter().any(|s| s.hero));
        assert_eq!(bench.opened.len(), bench.reached.len());
    }

    /// A vanilla seed has no fill, but its spheres still run.
    #[test]
    fn a_vanilla_bench_still_plays() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let extras = Extras {
            vanilla: true,
            ..Extras::default()
        };
        let book = Arc::new(Book::load().unwrap());
        let bench = bench(&romfs, 7, &Settings::new(), &extras, &book).unwrap();
        assert!(bench.spots.iter().all(|s| s.item == s.vanilla));
        assert!(bench.rounds > 1 && !bench.reached.is_empty());
    }

    /// Prints how long a bench takes on the default settings and on the
    /// randomizer's: the dev map wants it under a second.
    #[test]
    fn a_bench_times_itself() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Arc::new(Book::load().unwrap());
        let settings = [
            ("defaults", Settings::new()),
            ("randomizer", crate::settings::favorites::randomizer()),
        ];
        for (name, settings) in settings {
            let began = Instant::now();
            bench(&romfs, 7, &settings, &Extras::default(), &book).unwrap();
            eprintln!("bench on {name}: {} ms", began.elapsed().as_millis());
        }
    }
}
