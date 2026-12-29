//! Which of Ganon's Castle's six trials a seed leaves standing.

use super::Trials;
use crate::rng::Rng;

/// One of the six trials in Ganon's Castle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trial {
    Light,
    Forest,
    Water,
    Shadow,
    Fire,
    Spirit,
}

impl Trial {
    pub const ALL: [Self; 6] = [
        Self::Light,
        Self::Forest,
        Self::Water,
        Self::Shadow,
        Self::Fire,
        Self::Spirit,
    ];

    /// How rules spell it, as in `trial-down:forest`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Forest => "forest",
            Self::Water => "water",
            Self::Shadow => "shadow",
            Self::Fire => "fire",
            Self::Spirit => "spirit",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.word() == word)
    }

    /// Its name where text shows it, and in its barrier's flags.
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Forest => "Forest",
            Self::Water => "Water",
            Self::Shadow => "Shadow",
            Self::Fire => "Fire",
            Self::Spirit => "Spirit",
        }
    }
}

impl Trials {
    /// The trials that start cleared on `seed`, in [`Trial::ALL`]'s order.
    /// `count` is how many stay up with Set Number; Random rolls its own,
    /// from 0 to 6. The seed chooses which, from a stream of its own, so
    /// the shuffle doesn't move.
    pub fn down(self, count: i32, seed: u64) -> Vec<Trial> {
        let mut rng = Rng::named(seed, "ganons-trials");
        let standing = match self {
            Self::AllSix => return Vec::new(),
            Self::Done => return Trial::ALL.to_vec(),
            Self::Number => count.clamp(0, 6) as usize,
            Self::Random => rng.below(7) as usize,
        };
        let mut drawn = Trial::ALL;
        rng.shuffle(&mut drawn);
        let up = &drawn[..standing];
        (Trial::ALL.into_iter())
            .filter(|t| !up.contains(t))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_leaves_that_many_trials_up() {
        for count in 0..=6 {
            for seed in 0..20 {
                let down = Trials::Number.down(count, seed);
                assert_eq!(down.len(), 6 - count as usize, "{count} on {seed}");
                assert_eq!(down, Trials::Number.down(count, seed));
            }
        }
    }

    #[test]
    fn the_seed_chooses_which_trials_stay_up() {
        for trial in Trial::ALL {
            let up = |seed| !Trials::Number.down(1, seed).contains(&trial);
            assert!((0..100).any(up), "{trial:?} never stays up");
        }
    }

    #[test]
    fn random_rolls_every_number_and_ignores_the_set_one() {
        let mut seen = [false; 7];
        for seed in 0..200 {
            let down = Trials::Random.down(0, seed);
            assert_eq!(down, Trials::Random.down(6, seed));
            seen[6 - down.len()] = true;
        }
        assert_eq!(seen, [true; 7]);
    }

    #[test]
    fn all_six_and_done_take_no_roll() {
        assert!(Trials::AllSix.down(0, 7).is_empty());
        assert_eq!(Trials::Done.down(6, 7), Trial::ALL);
    }
}
