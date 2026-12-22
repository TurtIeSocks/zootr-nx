//! The Resource Pool's filler rows: what each source's checks bring, and how
//! many rupees turn into ammo ([`crate::filler`]).

use super::{StandInRupee, picks};
use crate::checks::Filler;
use crate::known::{Name, actor};

picks! {
    /// What a source's checks bring to the pool.
    Brings {
        #[default]
        Green = "green": "Green Rupee";
        Blue = "blue": "Blue Rupee";
        Red = "red": "Red Rupee";
        Purple = "purple": "Purple Rupee";
        Gold = "gold": "Gold Rupee";
        RecoveryHeart = "recovery-heart": "Recovery Heart";
        /// A pack of any ammo.
        Ammo = "ammo": "Ammo";
    }
}

impl Brings {
    /// The item, or `None` for ammo, which is rolled for each check.
    pub(crate) fn item(self) -> Option<&'static Name> {
        let rupee = match self {
            Self::Green => StandInRupee::Green,
            Self::Blue => StandInRupee::Blue,
            Self::Red => StandInRupee::Red,
            Self::Purple => StandInRupee::Purple,
            Self::Gold => StandInRupee::Gold,
            Self::RecoveryHeart => return Some(actor::OBJ_HEART),
            Self::Ammo => return None,
        };
        Some(rupee.actor())
    }
}

/// What a seed's filler is.
#[derive(Clone, Debug, PartialEq)]
pub struct Fillers {
    /// By [`Filler`].
    pub picks: [Brings; Filler::SOURCES],
    /// The share of the pool's Green, Blue and Red Rupees that become ammo,
    /// in percent.
    pub traded: usize,
}

impl Fillers {
    /// What every source brings when nothing picks another, by [`Filler`].
    pub(crate) const USUAL: [Brings; Filler::SOURCES] = [
        Brings::Blue,
        Brings::Green,
        Brings::Green,
        Brings::Green,
        Brings::RecoveryHeart,
        Brings::Purple,
        Brings::Red,
        Brings::Red,
        Brings::Blue,
    ];
}

impl Default for Fillers {
    fn default() -> Self {
        Self {
            picks: Self::USUAL,
            traded: 0,
        }
    }
}
