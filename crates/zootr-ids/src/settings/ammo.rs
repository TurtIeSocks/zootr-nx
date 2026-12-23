//! The Resource Pool's choices: how much ammo a check gives, and what stands in
//! for ammo Link can't use.

use super::picks;
use crate::known::{ItemName, item};

picks! {
    /// How much one of a supply gives, by its kind ([`crate::packs`]).
    Sizes for Setting::PackSizes {
        /// As the game has it.
        Vanilla = "vanilla": "Vanilla";
        Sparse = "sparse": "Sparse";
        #[default]
        Normal = "normal": "Normal";
        Plentiful = "plentiful": "Plentiful";
        /// A number for each kind.
        Custom = "custom": "Custom";
    }
}

picks! {
    /// What a check holding ammo Link can't use yet gives.
    UnusableAmmo for Setting::UnusableAmmo {
        /// The supply he's lowest on ([`crate::low`]).
        #[default]
        AsNeeded = "as-needed": "As Needed";
        /// Always the [`StandInRupee`].
        Rupees = "rupees": "Rupees";
    }
}

picks! {
    /// The rupee a check gives in place of ammo Link can't use yet, when no
    /// supply stands in ([`crate::ammo::without`]).
    StandInRupee for Setting::StandInRupee {
        Green = "green": "Green";
        Blue = "blue": "Blue";
        #[default]
        Red = "red": "Red";
        Purple = "purple": "Purple";
        Gold = "gold": "Gold";
    }
}

impl StandInRupee {
    /// The chest's rupee of this color.
    pub fn actor(self) -> &'static ItemName {
        match self {
            Self::Green => item::T_BOX_RUPEE_GREEN,
            Self::Blue => item::T_BOX_RUPEE_BLUE,
            Self::Red => item::T_BOX_RUPEE_RED,
            Self::Purple => item::T_BOX_RUPEE_PURPLE,
            Self::Gold => item::T_BOX_RUPEE_GOLD,
        }
    }
}
