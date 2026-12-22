//! The Resource Pool's choices: how much ammo a check gives, and what stands in
//! for ammo Link can't use.

use clap::ValueEnum;

use crate::known::{Name, actor};

/// How much one of a supply gives, by its kind ([`crate::packs`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Sizes {
    /// As the game has it.
    Vanilla,
    Sparse,
    #[default]
    Normal,
    Plentiful,
    /// A number for each kind.
    Custom,
}

impl Sizes {
    pub(super) fn label(self) -> &'static str {
        ["Vanilla", "Sparse", "Normal", "Plentiful", "Custom"][self as usize]
    }
}

/// What a check holding ammo Link can't use yet gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum UnusableAmmo {
    /// The supply he's lowest on ([`crate::low`]).
    #[default]
    AsNeeded,
    /// Always the [`StandInRupee`].
    Rupees,
}

impl UnusableAmmo {
    pub(super) fn label(self) -> &'static str {
        ["As Needed", "Rupees"][self as usize]
    }
}

/// The rupee a check gives in place of ammo Link can't use yet, when no
/// supply stands in ([`crate::ammo::without`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum StandInRupee {
    Green,
    Blue,
    #[default]
    Red,
    Purple,
    Gold,
}

impl StandInRupee {
    pub(super) fn label(self) -> &'static str {
        ["Green", "Blue", "Red", "Purple", "Gold"][self as usize]
    }

    /// The chest's rupee of this color.
    pub fn actor(self) -> &'static Name {
        match self {
            Self::Green => actor::T_BOX_RUPEE_GREEN,
            Self::Blue => actor::T_BOX_RUPEE_BLUE,
            Self::Red => actor::T_BOX_RUPEE_RED,
            Self::Purple => actor::T_BOX_RUPEE_PURPLE,
            Self::Gold => actor::T_BOX_RUPEE_GOLD,
        }
    }
}
