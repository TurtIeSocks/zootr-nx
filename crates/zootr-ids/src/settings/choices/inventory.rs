//! The Inventory panel's choices.

use crate::settings::picks;

picks! {
    /// What Link finds in his pocket as a new game starts.
    LinksPocket for Setting::LinksPocket {
        /// Nothing: it's no check.
        #[default]
        Off = "off": "Off";
        /// One of the nine rewards.
        StoneOrMedallion = "stone-or-medallion": "Stone or Medallion";
        /// One of the three Spiritual Stones.
        Stone = "stone": "Stone";
        /// One of the six medallions.
        Medallion = "medallion": "Medallion";
        /// Any item of the pool.
        Anything = "anything": "Anything";
    }
}

impl LinksPocket {
    /// Whether the pick is of the nine rewards, so it waits on them moving.
    pub(in crate::settings) fn is_reward(self) -> bool {
        matches!(self, Self::StoneOrMedallion | Self::Stone | Self::Medallion)
    }
}
