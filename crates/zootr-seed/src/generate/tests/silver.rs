//! Seeds that deal the silver rupees (silver rupees spec): the spots they
//! open, the copies they deal, and where the fill may put them.

use super::*;
use crate::settings::{DungeonKeys, Setting, SilverRupees};
use crate::silver::{PER_PUZZLE, PUZZLES, copy_of, spots};

/// Each mode's seed: every spot a check, the copies it deals, five a
/// puzzle or one pouch, and none behind its own puzzle's door.
#[test]
fn silver_rupees_deal_as_their_mode_says_and_never_behind_their_door() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("silver-gen");
    let spots: HashSet<u64> = spots(&romfs).unwrap().into_iter().map(|s| s.2).collect();
    for (mode, each) in [
        (SilverRupees::Shuffled, PER_PUZZLE),
        (SilverRupees::Pouches, 1),
    ] {
        let new_game = NewGame {
            silver_rupees: mode,
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let at: HashMap<u64, &checks::ItemCheck> = checks.iter().map(|c| (c.hash, c)).collect();
        let report = shuffle(
            &romfs,
            &dir.join(format!("{mode:?}")),
            7,
            &Fixed::new(),
            &new_game,
            &Run::silent(),
        );
        let report = report.unwrap();
        let opened = report.spots.iter().filter(|s| spots.contains(&s.hash));
        assert_eq!(
            opened.count(),
            spots.len(),
            "{mode:?}: every spot is a check"
        );
        let mut dealt = vec![0; PUZZLES.len()];
        for spot in &report.spots {
            let Some((nn, pouch)) = copy_of(&ItemName::of(&spot.item)) else {
                continue;
            };
            assert_eq!(pouch, mode == SilverRupees::Pouches, "{}", spot.item);
            dealt[nn - 1] += 1;
            let puzzle = &PUZZLES[nn - 1];
            assert!(
                !puzzle.behind(at[&spot.hash]),
                "{} behind its own door",
                spot.item
            );
        }
        assert_eq!(dealt, vec![each; PUZZLES.len()], "{mode:?}");
    }
    let none = shuffle(
        &romfs,
        &dir.join("vanilla"),
        7,
        &Fixed::new(),
        &NewGame::default(),
        &Run::silent(),
    );
    let none = none.unwrap();
    assert!(
        !none
            .spots
            .iter()
            .any(|s| spots.contains(&s.hash) || copy_of(&ItemName::of(&s.item)).is_some())
    );
}

/// A pouches seed keeps the 68 spots its pouches leave as Red Rupees, as
/// a key rings seed keeps its spare key chests.
#[test]
fn a_pouches_pool_holds_68_more_red_rupees_than_a_shuffled_one() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let red = |mode: SilverRupees| {
        let new_game = NewGame {
            silver_rupees: mode,
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let fixed = Fixed::new();
        let deal = crate::shuffle::deal(&checks, &fixed, &new_game).unwrap();
        let count = |f: &dyn Fn(&ItemName) -> bool| deal.items.iter().filter(|i| f(i)).count();
        (
            count(&|i| i == keys::INSTEAD),
            count(&|i| copy_of(i).is_some()),
        )
    };
    let (shuffled_red, rupees) = red(SilverRupees::Shuffled);
    let (pouches_red, pouches) = red(SilverRupees::Pouches);
    assert_eq!((rupees, pouches), (85, 17));
    assert_eq!(pouches_red, shuffled_red + 68);
}

/// Seeds each mode plays through, per setting mix.
const SWEEP_SEEDS: u64 = 20;

/// Fills `seeds` seeds of each mode and of each of three setting mixes
/// (keys vanilla, keys anywhere, and keys anywhere with pots, crates and
/// more checks on), songs, gifts and the frogs'
/// heart pieces on, then plays each one round by round with
/// logic's own sweep, and holds it to the table's word alone: no check
/// that `Puzzle::behind` puts behind puzzle `nn`'s door is collected in a
/// round up to the one that collects the last of `nn`'s rupees (or its
/// pouch), since a round's finds are held only for the next. Each seed is
/// beatable and each copy sits at a check the sweep reaches.
fn rupees_come_before_their_doors(seeds: u64) {
    use crate::fill::{TRIES, fill, sim_failure};
    use crate::logic::{Got, World};
    use crate::rules::{Book, Ctx};

    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let book = Book::load().unwrap();
    let hearts = crate::settings::Frogs::HeartPieces;
    for (mode, id) in [
        (SilverRupees::Shuffled, "shuffled"),
        (SilverRupees::Pouches, "pouches"),
    ] {
        // Pots and the like put checks in rooms the chests leave bare.
        let more = [
            Setting::Pots,
            Setting::Crates,
            Setting::Freestanding,
            Setting::Rocks,
            Setting::GoldSkulltulas,
        ];
        for (keys, extra) in [
            (DungeonKeys::Vanilla, &[][..]),
            (DungeonKeys::Singles, &[][..]),
            (DungeonKeys::Singles, &more[..]),
        ] {
            let mut settings = Settings::new();
            for name in [Setting::NpcGifts, Setting::Songs].iter().chain(extra) {
                settings.set(*name, true);
            }
            settings.set(Setting::Frogs, hearts);
            settings.set(Setting::SilverRupees, id);
            settings.set(Setting::Keys, keys);
            let settings = crate::settings::favorites::randomizer_and(settings);
            let new_game = crate::start_edits::new_game(&settings).unwrap();
            assert_eq!(new_game.silver_rupees, mode);
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let ctx = Ctx::unrolled(&new_game);
            let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
            let sim = crate::logic::spend::Sim::new(&world, &book, &ctx).unwrap();
            let fixed = Fixed::new();
            let gated = std::sync::atomic::AtomicU32::new(0);
            let each = if mode == SilverRupees::Pouches {
                1
            } else {
                PER_PUZZLE
            };
            let one = |&seed: &u64| -> Vec<String> {
                let at = format!("{mode:?} keys {keys:?} +{} seed {seed}", extra.len());
                let deal = crate::shuffle::deal(&checks, &fixed, &new_game).unwrap();
                let run = Run::silent();
                let filled = match fill(
                    &world,
                    Some(&sim),
                    &checks,
                    deal,
                    seed * TRIES,
                    &new_game,
                    &run,
                ) {
                    Ok(filled) => filled,
                    Err(e) => return vec![format!("{at}: {e:#}")],
                };
                let mut bad: Vec<String> = sim_failure(&new_game, &filled)
                    .map(|why| format!("{at}: {why}"))
                    .into_iter()
                    .collect();
                if !world.beaten(&filled.play.have) {
                    bad.push(format!("{at}: not beatable"));
                }
                let round_of: HashMap<u64, usize> = (filled.play.rounds.iter().enumerate())
                    .flat_map(|(r, round)| round.iter().map(move |g| (r, g)))
                    .filter_map(|(r, g)| match g {
                        Got::Check(h) => Some((*h, r)),
                        Got::Source(_) => None,
                    })
                    .collect();
                for (nn, puzzle) in crate::silver::numbered() {
                    let copy = if mode == SilverRupees::Pouches {
                        crate::silver::pouch(nn)
                    } else {
                        crate::silver::rupee(nn)
                    };
                    let homes: Vec<u64> = (filled.at.iter())
                        .filter(|(_, item)| **item == copy)
                        .map(|(h, _)| *h)
                        .collect();
                    if homes.len() != each {
                        bad.push(format!("{at}: puzzle {nn} has {} copies", homes.len()));
                        continue;
                    }
                    let behind: Vec<(&checks::ItemCheck, usize)> = (checks.iter())
                        .filter(|c| puzzle.behind(c))
                        .filter_map(|c| Some((c, *round_of.get(&c.hash)?)))
                        .collect();
                    let rounds: Option<Vec<usize>> =
                        homes.iter().map(|h| round_of.get(h).copied()).collect();
                    // A door no reachable check lies behind needs no
                    // reachable copies: logic never mentions them.
                    let Some(rounds) = rounds else {
                        if !behind.is_empty() {
                            bad.push(format!(
                                "{at}: puzzle {nn} ({}): {} checks behind it are reached \
                                 though a copy never is",
                                puzzle.slug,
                                behind.len()
                            ));
                        }
                        continue;
                    };
                    let held = *rounds.iter().max().unwrap();
                    if !behind.is_empty() {
                        gated.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                    for &(check, r) in behind.iter().filter(|(_, r)| *r <= held) {
                        bad.push(format!(
                            "{at}: puzzle {nn} ({}): check {} ({} {}, room {:?}) in round \
                             {r}, its copies held after round {held}",
                            puzzle.slug, check.hash, check.area, check.holder, check.room
                        ));
                    }
                }
                bad
            };
            let seeds: Vec<u64> = (0..seeds).collect();
            let bad: Vec<String> = ounce_formats::par_map(&seeds, one)
                .into_iter()
                .flatten()
                .collect();
            // Seeds with a reached check behind a door, or the sweep tests
            // nothing.
            let gated = gated.into_inner();
            assert!(gated > 0, "no seed reached a check behind a door");
            assert!(
                bad.is_empty(),
                "{} violations:\n{}",
                bad.len(),
                bad.join("\n")
            );
        }
    }
}

/// 60 seeds of each mode, 20 of each setting mix.
#[test]
fn no_check_behind_a_door_comes_before_its_rupees() {
    rupees_come_before_their_doors(SWEEP_SEEDS);
}
