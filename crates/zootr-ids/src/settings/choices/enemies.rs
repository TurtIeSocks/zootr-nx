//! The Enemies panel's choices.

use crate::settings::picks;

picks! {
    /// Which enemy stands at each enemy placement.
    Enemies for Setting::Enemies {
        /// As the game places them
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Each placement draws a kind of its habitat
        Shuffled = "shuffled": "Shuffled";
        /// None, but those a check or a gate needs: for the play harness's
        /// seeds. Not offered in the app
        None = "none": "None", hidden;
    }
}

picks! {
    /// How Shuffled enemies weigh the kinds they draw.
    EnemyOdds for Setting::EnemyOdds {
        /// Each kind as often as the game places it
        #[default]
        Weighted = "weighted": "Weighted";
        /// Every kind left on as often as any other
        Uniform = "uniform": "Uniform";
    }
}
