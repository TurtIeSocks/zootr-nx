//! The songs by the number an ocarina call names them (`MelodyType`), in
//! the game's order (`research/songbook.md:34-48`), each as the ability
//! word that plays it.

use oot_api::Ability;

/// Each `MelodyType` from 0. 13 is none.
pub const WORDS: [Ability; 13] = [
    Ability::ZeldasLullaby,
    Ability::EponasSong,
    Ability::SariasSong,
    Ability::SunsSong,
    Ability::SongOfTime,
    Ability::SongOfStorms,
    Ability::MinuetOfForest,
    Ability::BoleroOfFire,
    Ability::SerenadeOfWater,
    Ability::RequiemOfSpirit,
    Ability::NocturneOfShadow,
    Ability::PreludeOfLight,
    Ability::ScarecrowsSong,
];

/// The word that plays melody `n`, `None` for none.
pub fn word(n: i32) -> Option<Ability> {
    WORDS.get(usize::try_from(n).ok()?).copied()
}

#[cfg(test)]
mod tests {
    use oot_api::Ability;

    use super::word;

    #[test]
    fn a_melody_number_is_its_songs_word() {
        assert_eq!(word(0), Some(Ability::ZeldasLullaby));
        assert_eq!(word(4), Some(Ability::SongOfTime));
        assert_eq!(word(5), Some(Ability::SongOfStorms));
        assert_eq!(word(12), Some(Ability::ScarecrowsSong));
        assert_eq!(word(13), None);
        assert_eq!(word(-1), None);
    }
}
