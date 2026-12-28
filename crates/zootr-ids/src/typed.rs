//! Our own words as enums, so a misspelled one doesn't compile.

/// An enum of our words: each row is a variant, the word files and seeds
/// spell it by, and the game's name behind it, whose kind the enum's own
/// line says (`Dungeon: MapName {`). The word is written out: renaming a
/// variant mustn't change what a saved seed says.
///
/// An item has up to two names, each said by its part: `held` is what Link
/// holds and the rules ask for, `slot` its place on the inventory screen,
/// and `both` one name that is the two.
///
/// Rows with only a word are fine too, and `and { Price(Price); }` after them
/// adds the words of another such type.
macro_rules! words {
    (@held both $name:expr) => { Some($name) };
    (@held held $name:expr $(, slot $slot:expr)?) => { Some($name) };
    (@held slot $name:expr) => { None };
    (@slot both $name:expr) => { Some($name) };
    (@slot held $name:expr) => { None };
    (@slot $(held $held:expr,)? slot $name:expr) => { Some($name) };

    (@all $Kind:ident { $($Variant:ident)+ }) => {
        impl $Kind {
            pub const ALL: &[Self] = &[$(Self::$Variant,)+];
        }

        impl zootr_game::worded::Worded for $Kind {
            const ALL: &'static [Self] = Self::ALL;

            fn word(self) -> &'static str {
                Self::word(self)
            }
        }
    };

    (@kind $(#[$doc:meta])* $Kind:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal;)+
    } $(and {
        $($(#[$more:meta])* $More:ident($Inner:ty);)+
    })?) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $Kind {
            $($(#[$row])* $Variant,)+
            $($($(#[$more])* $More($Inner),)+)?
        }

        impl $Kind {
            /// Its word, as a file spells it.
            pub const fn word(self) -> &'static str {
                match self {
                    $(Self::$Variant => $word,)+
                    $($(Self::$More(inner) => inner.word(),)+)?
                }
            }

            pub fn from_word(word: &str) -> Option<Self> {
                match word {
                    $($word => Some(Self::$Variant),)+
                    _ => None$($(.or_else(|| <$Inner>::from_word(word).map(Self::$More)))+)?,
                }
            }
        }

        impl std::fmt::Display for $Kind {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str(self.word())
            }
        }

        /// As its word.
        impl serde::Serialize for $Kind {
            fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                to.serialize_str(self.word())
            }
        }
    };

    ($(#[$doc:meta])* $Kind:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal;)+
    }) => {
        $crate::typed::words! { @kind $(#[$doc])* $Kind {
            $($(#[$row])* $Variant = $word;)+
        } }
        $crate::typed::words! { @all $Kind { $($Variant)+ } }
    };

    ($(#[$doc:meta])* $Kind:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal;)+
    } and {
        $($(#[$more:meta])* $More:ident($Inner:ty);)+
    }) => {
        $crate::typed::words! { @kind $(#[$doc])* $Kind {
            $($(#[$row])* $Variant = $word;)+
        } and {
            $($(#[$more])* $More($Inner);)+
        } }

        impl $Kind {
            /// Each one, those of the types it takes in last.
            pub fn all() -> impl Iterator<Item = Self> {
                [$(Self::$Variant,)+].into_iter()
                    $(.chain(<$Inner>::ALL.iter().copied().map(Self::$More)))+
            }
        }
    };

    ($(#[$doc:meta])* $Kind:ident: $Name:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal: $name:expr;)+
    }) => {
        $crate::typed::words! { @kind $(#[$doc])* $Kind {
            $($(#[$row])* $Variant = $word;)+
        } }
        $crate::typed::words! { @all $Kind { $($Variant)+ } }

        impl $Kind {
            /// The game's name behind it.
            pub const fn name(self) -> &'static $crate::known::$Name {
                match self {
                    $(Self::$Variant => $name,)+
                }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|x| x.name().get() == name)
            }
        }
    };

    ($(#[$doc:meta])* $Kind:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal: $($part:ident $name:expr),+;)+
    }) => {
        $crate::typed::words! { @kind $(#[$doc])* $Kind {
            $($(#[$row])* $Variant = $word;)+
        } }
        $crate::typed::words! { @all $Kind { $($Variant)+ } }

        impl $Kind {
            /// What Link holds, as the rules ask for it.
            pub const fn held(self) -> Option<&'static $crate::known::ItemName> {
                match self {
                    $(Self::$Variant => $crate::typed::words!(@held $($part $name),+),)+
                }
            }

            /// Its place on the inventory screen.
            pub const fn slot(self) -> Option<&'static $crate::known::ItemName> {
                match self {
                    $(Self::$Variant => $crate::typed::words!(@slot $($part $name),+),)+
                }
            }

            /// The item Link holds as `name`.
            pub fn from_held(name: &str) -> Option<Self> {
                let held = |x: &Self| x.held().is_some_and(|n| **n == *name);
                Self::ALL.iter().copied().find(held)
            }

            /// The item in the slot `name`. By name, never its text, which
            /// can't be read until a dump is open.
            pub fn from_slot(name: &$crate::known::ItemName) -> Option<Self> {
                Self::ALL.iter().copied().find(|x| x.slot() == Some(name))
            }

            /// Each item the rules know, with what Link holds.
            pub fn all_held() -> impl Iterator<Item = (Self, &'static $crate::known::ItemName)> {
                Self::ALL.iter().filter_map(|&x| Some((x, x.held()?)))
            }

            /// Each item with a slot, and its slot.
            pub fn all_slots() -> impl Iterator<Item = (Self, &'static $crate::known::ItemName)> {
                Self::ALL.iter().filter_map(|&x| Some((x, x.slot()?)))
            }
        }
    };
}
pub(crate) use words;

#[cfg(test)]
mod tests {
    use crate::known::{field, item};

    words! {
        /// Made up for these tests.
        Fake: Name {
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
    fn a_word_is_saved_as_its_text() {
        let saved = serde_json::to_value([Fake::Hill, Fake::Lake]).unwrap();
        assert_eq!(saved, serde_json::json!(["fake-hill", "the-fake-lake"]));
    }

    #[test]
    fn a_game_name_goes_to_its_variant_and_back() {
        assert_eq!(Fake::Hill.name(), field::GOHMA);
        assert_eq!(Fake::from_name(field::GOHMA.get()), Some(Fake::Hill));
        assert_eq!(Fake::from_name("no such name"), None);
    }

    words! {
        /// Words with nothing behind them.
        FakeWay {
            Up = "fake-up";
            Down = "fake-down";
        }
    }

    words! {
        /// Words of its own, and another type's.
        FakeMove {
            Stay = "fake-stay";
        } and {
            Go(FakeWay);
        }
    }

    #[test]
    fn a_kind_takes_in_the_words_of_another() {
        assert_eq!(FakeWay::ALL, [FakeWay::Up, FakeWay::Down]);
        assert_eq!(FakeMove::Go(FakeWay::Up).word(), "fake-up");
        let read = FakeMove::from_word;
        assert_eq!(read("fake-stay"), Some(FakeMove::Stay));
        assert_eq!(read("fake-down"), Some(FakeMove::Go(FakeWay::Down)));
        assert_eq!(read("fake-left"), None);
        let ways = [FakeMove::Go(FakeWay::Up), FakeMove::Go(FakeWay::Down)];
        assert!(FakeMove::all().eq([FakeMove::Stay].into_iter().chain(ways)));
    }

    words! {
        /// Items made up for these tests.
        FakeItem {
            Same = "fake-same": both item::STONE_FOREST;
            Two = "fake-two": held item::MEDAL_WATER, slot item::MEDAL_FIRE;
            Asked = "fake-asked": held item::STONE_WATER;
            Begun = "fake-begun": slot item::MEDAL_SPIRIT;
        }
    }

    #[test]
    fn an_item_says_what_link_holds_and_what_its_slot_is() {
        let names = |i: FakeItem| (i.held(), i.slot());
        let same = Some(item::STONE_FOREST);
        assert_eq!(names(FakeItem::Same), (same, same));
        let two = (Some(item::MEDAL_WATER), Some(item::MEDAL_FIRE));
        assert_eq!(names(FakeItem::Two), two);
        assert_eq!(names(FakeItem::Asked), (Some(item::STONE_WATER), None));
        assert_eq!(names(FakeItem::Begun), (None, Some(item::MEDAL_SPIRIT)));
        assert_eq!(FakeItem::from_word("fake-two"), Some(FakeItem::Two));
        assert_eq!(FakeItem::Two.to_string(), "fake-two");
    }

    #[test]
    fn an_item_is_found_by_what_link_holds_or_by_its_slot() {
        let (held, slot) = (FakeItem::from_held, FakeItem::from_slot);
        assert_eq!(held(item::MEDAL_WATER.get()), Some(FakeItem::Two));
        assert_eq!(slot(item::MEDAL_WATER), None);
        assert_eq!(slot(item::MEDAL_FIRE), Some(FakeItem::Two));
        assert_eq!(held(item::MEDAL_SPIRIT.get()), None);
        let held = FakeItem::all_held().map(|(i, _)| i);
        assert!(held.eq([FakeItem::Same, FakeItem::Two, FakeItem::Asked]));
        let slots = FakeItem::all_slots().map(|(i, _)| i);
        assert!(slots.eq([FakeItem::Same, FakeItem::Two, FakeItem::Begun]));
    }
}
