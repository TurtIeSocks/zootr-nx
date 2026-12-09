//! The songs by the number an ocarina call names them (`MelodyType`), in
//! the game's order (`research/songbook.md:34-48`), each as the ability
//! word that plays it.

/// Each `MelodyType` from 0: its word in `player/abilities.toml`. 13 is
/// none.
pub const WORDS: [&str; 13] = [
    "zeldas-lullaby",
    "eponas-song",
    "sarias-song",
    "suns-song",
    "song-of-time",
    "song-of-storms",
    "minuet-of-forest",
    "bolero-of-fire",
    "serenade-of-water",
    "requiem-of-spirit",
    "nocturne-of-shadow",
    "prelude-of-light",
    "scarecrows-song",
];

/// The word that plays melody `n`, `None` for none.
pub fn word(n: i32) -> Option<&'static str> {
    WORDS.get(usize::try_from(n).ok()?).copied()
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn a_melody_number_is_its_songs_word() {
        assert_eq!(word(0), Some("zeldas-lullaby"));
        assert_eq!(word(4), Some("song-of-time"));
        assert_eq!(word(5), Some("song-of-storms"));
        assert_eq!(word(12), Some("scarecrows-song"));
        assert_eq!(word(13), None);
        assert_eq!(word(-1), None);
    }

    /// Derive writes a melody's word, so each is one of `abilities.toml`.
    #[test]
    fn every_songs_word_is_an_ability() {
        needs_names!();
        let book = crate::rules::Book::load().unwrap();
        for w in super::WORDS {
            assert!(book.ability_origin(w).is_some(), "{w}");
        }
    }
}
