//! The Shuffles panel's choices, in the order its sections show them.

use crate::settings::picks;

picks! {
    /// Where the three stones and six medallions are.
    DungeonRewards for Setting::DungeonRewards {
        /// With the giver the game has for each.
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Shuffled among the eight bosses and Rauru.
        Bosses = "bosses": "Bosses";
        /// Each at any check.
        Anywhere = "anywhere": "Anywhere";
    }
}

picks! {
    /// Where the silver rupees are: in their rooms, each one in the pool, or
    /// each puzzle's five as one pouch in the pool. How each puzzle's come is
    /// its [`SilverMode`](super::SilverMode).
    SilverRupees for Setting::SilverRupees {
        /// In their rooms, counted as the game counts them
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Each one an item in the pool, its spot a check
        Shuffled = "shuffled": "Shuffled";
        /// Each puzzle's five as one pouch in the pool, every spot a check
        Pouches = "pouches": "Pouches";
        /// Each puzzle rolls its own from the seed: its five rupees, or a pouch
        Mixed = "mixed": "Shuffled or Pouches";
    }
}

impl SilverRupees {
    /// Whether the rupees' spots are checks and their counters count what
    /// Link holds.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }
}

picks! {
    /// Which of the Zora's River frogs' rewards are checks.
    Frogs for Setting::Frogs {
        /// They give what they always did.
        #[default]
        Off = "off": "Off";
        /// The Song of Storms' heart piece and their own game's.
        HeartPieces = "heart-pieces": "Heart Pieces";
        /// Those two, and one for each song they pay rupees for.
        All = "all": "All Seven";
    }
}

picks! {
    /// Where Richard and the Market's strays are.
    Dogs for Setting::Dogs {
        /// Where the game has them
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Each at a spot of the Market's streets
        Market = "market": "Within Market";
        /// Each at a spot anywhere, at both ages, day and night
        Anywhere = "anywhere": "Anywhere";
    }
}
