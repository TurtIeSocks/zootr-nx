//! How a seed deals each silver rupee puzzle: its five rupees one at a
//! time, or as one pouch.

use zootr_game::worded::Worded;

use super::{NewGame, SilverRupees, picks};
use crate::rng::Rng;

/// The silver rupee puzzles, one for each counter.
pub const SILVER_PUZZLES: usize = 17;

picks! {
    /// How one puzzle's silver rupees come.
    SilverMode {
        /// Five copies, each adding one to the puzzle's count
        #[default]
        Shuffled = "shuffled";
        /// One copy, which fills the count at once
        Pouches = "pouches";
    }
}

/// Each puzzle's [`SilverMode`], as a seed deals its silver rupees. `mixed`
/// rolls one per puzzle from the seed; the other values that move the
/// rupees give all 17 the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SilverModes {
    /// Each puzzle's, in the order that numbers them. `None` while the
    /// rupees stay in their rooms.
    modes: Option<[SilverMode; SILVER_PUZZLES]>,
}

impl SilverModes {
    /// How each puzzle's rupees come in `new_game`: a pure function of its
    /// setting, its carried parts and its seed, as
    /// [`KeyModes::of`](crate::keys::KeyModes::of) is.
    pub fn of(new_game: &NewGame) -> Self {
        let parts = &new_game.silver_parts;
        Self::roll(new_game.silver_rupees, new_game.seed, parts)
    }

    /// Every puzzle dealing as `rupees` says, with Mixed rolled off seed 0:
    /// for what no seed deals.
    pub fn unrolled(rupees: SilverRupees) -> Self {
        Self::roll(rupees, 0, &Default::default())
    }

    /// The modes `rupees` deals by. Mixed draws one for each puzzle off a
    /// rotation of `seed` no other roll uses, and a puzzle `parts` carries
    /// takes that over its draw.
    fn roll(rupees: SilverRupees, seed: u64, parts: &[Option<SilverMode>; SILVER_PUZZLES]) -> Self {
        let mut rng = Rng::new(seed.rotate_left(53));
        let modes = match rupees {
            SilverRupees::Vanilla => None,
            SilverRupees::Shuffled => Some([SilverMode::Shuffled; SILVER_PUZZLES]),
            SilverRupees::Pouches => Some([SilverMode::Pouches; SILVER_PUZZLES]),
            SilverRupees::Mixed => Some(parts.map(|part| {
                let drawn = *rng.pick(SilverMode::ALL);
                part.unwrap_or(drawn)
            })),
        };
        Self { modes }
    }

    /// How puzzle `nn`'s rupees come, by its number from 1. `None` while
    /// they stay in their room.
    pub fn mode(&self, nn: usize) -> Option<SilverMode> {
        self.modes.map(|modes| modes[nn - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every(modes: SilverModes) -> Vec<Option<SilverMode>> {
        (1..=SILVER_PUZZLES).map(|nn| modes.mode(nn)).collect()
    }

    #[test]
    fn a_mixed_seed_rolls_each_puzzle_and_rolls_it_the_same_every_time() {
        let roll = |seed| {
            every(SilverModes::of(&NewGame {
                silver_rupees: SilverRupees::Mixed,
                seed,
                ..NewGame::default()
            }))
        };
        assert_eq!(roll(7), roll(7));
        for at in 0..SILVER_PUZZLES {
            for &mode in SilverMode::ALL {
                let mut seeds = 0..64;
                assert!(seeds.any(|s| roll(s)[at] == Some(mode)), "{at} {mode:?}");
            }
        }
    }

    #[test]
    fn every_other_value_deals_all_puzzles_alike() {
        for (rupees, mode) in [
            (SilverRupees::Vanilla, None),
            (SilverRupees::Shuffled, Some(SilverMode::Shuffled)),
            (SilverRupees::Pouches, Some(SilverMode::Pouches)),
        ] {
            let modes = SilverModes::unrolled(rupees);
            assert_eq!(every(modes), [mode; SILVER_PUZZLES], "{rupees:?}");
        }
    }

    #[test]
    fn a_carried_part_takes_its_puzzle_over_the_roll_only_under_mixed() {
        let mut parts = [None; SILVER_PUZZLES];
        parts[1] = Some(SilverMode::Shuffled);
        parts[2] = Some(SilverMode::Pouches);
        for seed in 0..16 {
            let drawn = SilverModes::roll(SilverRupees::Mixed, seed, &Default::default());
            let carried = SilverModes::roll(SilverRupees::Mixed, seed, &parts);
            assert_eq!(every(carried)[1..3], parts[1..3]);
            // Every puzzle it doesn't carry keeps the seed's draw.
            assert_eq!(every(carried)[3..], every(drawn)[3..]);
        }
        let rupees = SilverModes::roll(SilverRupees::Shuffled, 7, &parts);
        assert_eq!(rupees, SilverModes::unrolled(SilverRupees::Shuffled));
    }
}
