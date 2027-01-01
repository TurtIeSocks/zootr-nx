//! The Enemies panel: which enemy stands where, the kinds they draw,
//! and how hard fights are.

use crate::settings::{Place, SettingDef};

mod difficulty;
mod kinds;
mod shuffle;

pub(crate) use difficulty::DIFFICULTY_PLACE;
pub(crate) use kinds::ENEMY_KINDS_PLACE;
pub(crate) use shuffle::ENEMIES_PLACE;
pub use shuffle::ENEMY_KINDS;

/// Who stands where, and how hard they fight.
pub(crate) const ENEMIES_GROUP: &str = "Enemies";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 3] = [ENEMIES_PLACE, ENEMY_KINDS_PLACE, DIFFICULTY_PLACE];

pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = shuffle::defs();
    all.extend(kinds::defs());
    all.extend(difficulty::defs());
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Enemies, Kind};

    /// The enemy randomizer isn't ready for players: each of its settings
    /// shows only with developer tools, and a seed keeps its enemies
    /// unless one is picked.
    #[test]
    fn the_enemies_settings_are_experimental_and_vanilla() {
        let defs: Vec<_> = shuffle::defs().into_iter().chain(kinds::defs()).collect();
        assert_eq!(defs.len(), 2 + ENEMY_KINDS.len());
        assert!(
            defs.iter().all(|d| d.experimental),
            "every one experimental"
        );
        let vanilla = Enemies::Vanilla.word();
        assert!(matches!(&defs[0].kind, Kind::Choice { default, .. } if *default == vanilla));
    }
}
