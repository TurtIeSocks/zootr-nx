//! Seeds that deal the silver rupees (silver rupees spec): the spots they
//! open, the copies they deal, and where the fill may put them.

use super::*;
use crate::settings::SilverRupees;
use crate::silver::{PER_PUZZLE, PUZZLES, copy_of, spots};

/// Each mode's seed: every spot a check, the copies it deals, five a
/// puzzle or one pouch, and none behind its own puzzle's door.
#[test]
fn silver_rupees_deal_as_their_mode_says_and_never_behind_their_door() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = Scratch::new("silver-gen");
    let spots: HashSet<u64> = spots(&romfs).unwrap().into_iter().map(|s| s.2).collect();
    for (mode, each) in [
        (SilverRupees::Shuffled, PER_PUZZLE),
        (SilverRupees::Pouches, 1),
    ] {
        let new_game = NewGame {
            silver_rupees: mode,
            ..Default::default()
        };
        let checks = checks::dealt(&romfs, &new_game).unwrap();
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
            let Some((nn, pouch)) = copy_of(&spot.item) else {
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
            .any(|s| spots.contains(&s.hash) || copy_of(&s.item).is_some())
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
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let fixed = Fixed::new();
        let deal = crate::shuffle::deal(&checks, &fixed, &new_game).unwrap();
        let count = |f: &dyn Fn(&str) -> bool| deal.items.iter().filter(|i| f(i)).count();
        (
            count(&|i| i == keys::INSTEAD.get()),
            count(&|i| copy_of(i).is_some()),
        )
    };
    let (shuffled_red, rupees) = red(SilverRupees::Shuffled);
    let (pouches_red, pouches) = red(SilverRupees::Pouches);
    assert_eq!((rupees, pouches), (85, 17));
    assert_eq!(pouches_red, shuffled_red + 68);
}
