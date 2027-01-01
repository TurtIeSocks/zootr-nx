//! The Item Pool panel's choices.

use crate::settings::picks;

picks! {
    /// What caps the Bombchus Link can hold.
    Bombchus for Setting::Bombchus {
        /// The bomb bag's cap, as in the game
        #[default]
        BombBag = "bomb-bag": "The bomb bag's";
        /// Their own cap, the Biggest Bomb Bag's
        Free = "free": "Their own, 40";
        /// Three Bombchu Bags in the pool, each a size up
        Bag = "bag": "Bombchu Bags";
    }
}

picks! {
    /// How much of the seed's junk becomes ice traps.
    IceTraps for Setting::IceTraps {
        /// None
        #[default]
        Off = "off": "Off";
        /// One in ten
        Some = "some": "Some (1 in 10)";
        /// Half
        Lots = "lots": "Lots (half)";
        /// All of it
        Mayhem = "mayhem": "Mayhem (all junk)";
    }
}

impl IceTraps {
    /// How many of `junk` pieces become traps: a tenth and a half rounded
    /// up, so a seed with any junk gets at least one.
    pub fn of(self, junk: usize) -> usize {
        let (n, d) = self.share();
        (junk * n).div_ceil(d)
    }

    /// The share of junk that becomes traps, as a fraction.
    pub fn share(self) -> (usize, usize) {
        match self {
            Self::Off => (0, 1),
            Self::Some => (1, 10),
            Self::Lots => (1, 2),
            Self::Mayhem => (1, 1),
        }
    }
}

picks! {
    /// What a disguised ice trap is called on a shelf and in an offer.
    IceTrapNames for Setting::IceTrapNames {
        /// A look-alike of its disguise's name, from the game's own words
        #[default]
        Similar = "similar": "Similar";
        /// Its disguise's name with one vowel changed
        Misspelled = "misspelled": "Misspelled";
        /// Its disguise's name
        Identical = "identical": "Identical";
        /// Ice Trap
        Revealed = "revealed": "Revealed";
    }
}
