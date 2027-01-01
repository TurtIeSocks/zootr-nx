//! The Enhancements panel's choices.

use crate::settings::picks;

picks! {
    /// How big each chest is.
    ChestSize for Setting::ChestSize {
        /// As the game has them
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Every big chest becomes a small one
        Small = "small": "All small";
        /// Big for an item the seed needs, the boss key chest for a boss key,
        /// small otherwise
        Matches = "matches": "Matches contents";
        /// Every small chest becomes a big one: for the sweep that checks each
        /// spot fits a big chest. Not offered as a setting
        Big = "big": "All big", hidden;
    }
}
