//! The Hints panel's choices.

use crate::settings::picks;

picks! {
    /// What a gossip stone will tell Link when he reads it.
    StoneHints for Setting::Hints {
        /// Nothing: the stones read as in the game
        #[default]
        Off = "off": "Off";
        /// Its hint, with no mask and no small talk
        Always = "always": "Always";
        /// Its hint only while Link holds the Echo Gem
        AgonyStone = "agony-stone": "With the Echo Gem";
        /// Its hint only while Link wears the Mask of Truth
        MaskTruth = "mask-truth": "With the Mask of Truth";
    }
}

impl StoneHints {
    /// Whether a stone reads its hint at all.
    pub fn on(self) -> bool {
        self != Self::Off
    }
}

picks! {
    /// Which checks the gossip stones' item hints are drawn from.
    HintDistribution for Setting::HintDistribution {
        /// Every shuffled check, whatever it holds
        Everything = "everything": "Everything";
        /// Every check holding an item some rule asks for
        #[default]
        Needed = "needed": "Needed";
        /// Every check on the Way of the Hero, the earliest first
        TheWay = "the-way": "Way of the Hero";
    }
}

picks! {
    /// How closely a gossip stone says where an item is.
    HintClarity for Setting::HintClarity {
        /// The check itself, and its area
        Place = "place": "Check";
        /// Its area alone
        #[default]
        Area = "area": "Area";
    }
}
