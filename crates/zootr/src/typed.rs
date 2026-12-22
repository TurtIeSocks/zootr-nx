//! Our own words as enums, so a misspelled one doesn't compile.

/// An enum of our words: each row is a variant, the word files and seeds
/// spell it by, and the game's name behind it. The word is written out:
/// renaming a variant mustn't change what a saved seed says.
macro_rules! words {
    ($(#[$doc:meta])* $Kind:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal: $name:expr;)+
    }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $Kind {
            $($(#[$row])* $Variant,)+
        }

        impl $Kind {
            pub const ALL: &[Self] = &[$(Self::$Variant,)+];

            /// Its word, as a file spells it.
            pub const fn word(self) -> &'static str {
                match self {
                    $(Self::$Variant => $word,)+
                }
            }

            /// The game's name behind it.
            pub const fn name(self) -> &'static $crate::known::Name {
                match self {
                    $(Self::$Variant => $name,)+
                }
            }

            pub fn from_word(word: &str) -> Option<Self> {
                match word {
                    $($word => Some(Self::$Variant),)+
                    _ => None,
                }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|x| **x.name() == *name)
            }
        }

        impl std::fmt::Display for $Kind {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str(self.word())
            }
        }
    };
}
pub(crate) use words;

#[cfg(test)]
mod tests {
    use crate::known::field;

    words! {
        /// Made up for these tests.
        Fake {
            Hill = "fake-hill": field::GOHMA;
            /// Spelled apart from its variant.
            Lake = "the-fake-lake": field::MORPHA;
        }
    }

    #[test]
    fn a_word_goes_to_its_variant_and_back() {
        assert_eq!(Fake::ALL, [Fake::Hill, Fake::Lake]);
        assert_eq!(Fake::Lake.word(), "the-fake-lake");
        assert_eq!(Fake::Lake.to_string(), "the-fake-lake");
        assert_eq!(Fake::from_word("the-fake-lake"), Some(Fake::Lake));
        assert_eq!(Fake::from_word("fake-lake"), None);
    }

    #[test]
    fn a_game_name_goes_to_its_variant_and_back() {
        assert_eq!(Fake::Hill.name(), field::GOHMA);
        assert_eq!(Fake::from_name(field::GOHMA.get()), Some(Fake::Hill));
        assert_eq!(Fake::from_name("no such name"), None);
    }
}
