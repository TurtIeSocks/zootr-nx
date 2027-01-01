//! The Shops panel's choices.

use crate::settings::picks;

picks! {
    /// How many slots of each shop sell a check, with shopsanity on.
    ShopSlots for Setting::ShopSlots {
        One = "1": "1";
        Two = "2": "2";
        Three = "3": "3";
        #[default]
        Four = "4": "4";
        Five = "5": "5";
        Six = "6": "6";
        Seven = "7": "7";
        Eight = "8": "8 (every slot)";
        /// Each shop rolls its own count, 1 to 8, from the seed.
        Random = "random": "Random (1-8 each shop)";
    }
}

/// The shops whose slots can be checks.
pub const SHOPS: usize = 8;

impl ShopSlots {
    /// How many check slots shop number `shop` has on seed `seed`.
    pub fn count(self, shop: usize, seed: u64) -> usize {
        match self {
            Self::Random => {
                let roll = crate::rng::Rng::new(seed.rotate_left(23) ^ shop as u64).below(8);
                1 + roll as usize
            }
            n => n as usize + 1,
        }
    }
}

picks! {
    /// Which Business Scrubs sell a check, once.
    Scrubs for Setting::Scrubs {
        /// Every scrub sells what it always did.
        #[default]
        Off = "off": "Off";
        /// The scrubs that sell once in the vanilla game: the bag upgrades and
        /// the heart pieces. The rest sell their ammo on repeat.
        OneTime = "one-time": "One-Time Only";
        /// Every scrub outside the Dream World.
        All = "all": "All";
    }
}

picks! {
    /// Whether the bean seller's first sale is a check.
    Beans for Setting::Beans {
        /// He sells beans one at a time, as in the game.
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// His first sale is a check, and a pack of ten beans is in the pool.
        Shuffled = "shuffled": "Shuffled";
    }
}
