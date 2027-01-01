//! The Logic panel's choices.

use super::{Forces, NOTHING};
use crate::settings::{At, DoorOfTime, OpenForest, picks};

picks! {
    /// How items are placed.
    Logic for Setting::Logic {
        /// Every check Link can be shown to reach is reachable, without tricks
        #[default]
        Glitchless = "glitchless": "Glitchless";
        /// Items anywhere, so a seed may be unbeatable
        NoLogic = "no-logic": "No logic";
    }
}

picks! {
    /// How old Link is on a new file.
    StartingAge for Setting::StartingAge {
        /// A child in Link's house, as the game starts
        #[default]
        Child = "child": "Child";
        /// An adult in the Temple of Time
        Adult = "adult": "Adult";
        /// Child or adult, rolled from the seed. An adult roll opens the Door of Time and the forest
        Random = "random": "Random";
    }
}

/// What an adult start forces ([`StartingAge::forces`]).
const ADULT: [At; 2] = [DoorOfTime::Open.at(), OpenForest::Open.at()];

impl StartingAge {
    /// Adult goes back to child at the pedestal, which only the open door
    /// swaps at once, and a child sent back mustn't be shut in the forest.
    /// Adult Mido stays where the player's own setting leaves him: his
    /// gate is in logic, and a spawn roll keeps no start past him that
    /// Link can't leave (`entrances::spawns::leaves`).
    /// Random forces it only once it rolls adult ([`crate::settings::roll_age`]): a
    /// child roll plays the game's own forest and door.
    pub(in crate::settings) fn forces(self) -> Forces {
        match self {
            Self::Adult => (&ADULT, &[]),
            Self::Child | Self::Random => NOTHING,
        }
    }

    /// `self` with random rolled from `seed`.
    pub fn resolve(self, seed: u64) -> Self {
        match self {
            Self::Random => match crate::rng::Rng::new(seed.rotate_left(17)).below(2) {
                0 => Self::Child,
                _ => Self::Adult,
            },
            age => age,
        }
    }
}
