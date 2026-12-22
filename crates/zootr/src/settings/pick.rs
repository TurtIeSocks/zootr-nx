//! What a setting is at: a toggle on, or a choice at one of its picks.

use std::borrow::Cow;
use std::fmt;

use super::{Setting, Settings, value_word, words::OFF};

/// A choice at one of its picks. Its enum makes one (`DungeonKeys::Rings`
/// is an `Into<Pick>`), so no pick is typed out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick(pub Setting, pub &'static str);

impl Pick {
    /// Whether it's `option` of choice `id`.
    pub fn is(self, id: Setting, option: &str) -> bool {
        (self.0, self.1) == (id, option)
    }

    /// Whether `settings` say it, a default unsaid aside.
    pub fn picked(self, settings: &Settings) -> bool {
        settings.get(self.0).is_some_and(|v| v == self.1)
    }
}

/// What a setting can be at: a toggle on or off, or a choice's pick
/// (`DungeonKeys::Rings.at()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    On(Setting),
    Off(Setting),
    Pick(Pick),
}

impl At {
    /// As a rule names it after `setting:`: a toggle on by its id, the rest as
    /// `id=off` and `id=pick`.
    pub fn word(self) -> Cow<'static, str> {
        match self {
            Self::On(id) => id.word().into(),
            Self::Off(id) => value_word(id, OFF).into(),
            Self::Pick(Pick(id, pick)) => value_word(id, pick).into(),
        }
    }
}

impl fmt::Display for At {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.word())
    }
}

impl From<Setting> for At {
    fn from(id: Setting) -> Self {
        Self::On(id)
    }
}

/// As the app reads it: its word.
impl serde::Serialize for At {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.word())
    }
}

/// The picks of a choice: each row is a variant, the word a seed, a favorite
/// and `--setting` spell it by, and what the app calls it. The word is
/// written out: renaming a variant mustn't change what a saved seed says.
///
/// `for Setting::Keys` names the setting they're picks of: a choice several
/// settings share has none. A choice the app never shows has no names.
macro_rules! picks {
    ($(#[$doc:meta])* $Kind:ident for Setting::$Id:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal: $label:expr;)+
    }) => {
        $crate::settings::picks! { $(#[$doc])* $Kind {
            $($(#[$row])* $Variant = $word: $label;)+
        } }

        impl $Kind {
            /// Its setting at this pick.
            pub const fn at(self) -> $crate::settings::At {
                $crate::settings::At::Pick(self.pick())
            }

            pub const fn pick(self) -> $crate::settings::Pick {
                $crate::settings::Pick($crate::settings::Setting::$Id, self.word())
            }
        }

        impl From<$Kind> for $crate::settings::At {
            fn from(pick: $Kind) -> Self {
                pick.at()
            }
        }

        impl From<$Kind> for $crate::settings::Pick {
            fn from(pick: $Kind) -> Self {
                pick.pick()
            }
        }
    };

    ($(#[$doc:meta])* $Kind:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal: $label:expr;)+
    }) => {
        $crate::settings::picks! { $(#[$doc])* $Kind {
            $($(#[$row])* $Variant = $word;)+
        } }

        impl $Kind {
            /// What the app calls it.
            pub fn label(self) -> &'static str {
                match self {
                    $(Self::$Variant => $label,)+
                }
            }
        }
    };

    ($(#[$doc:meta])* $Kind:ident {
        $($(#[$row:meta])* $Variant:ident = $word:literal;)+
    }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
        pub enum $Kind {
            $($(#[$row])* #[value(name = $word)] $Variant,)+
        }

        impl $Kind {
            /// Its word, as a seed spells it.
            pub const fn word(self) -> &'static str {
                match self {
                    $(Self::$Variant => $word,)+
                }
            }
        }

        /// As a setting's value.
        impl From<$Kind> for serde_json::Value {
            fn from(pick: $Kind) -> Self {
                pick.word().into()
            }
        }
    };
}
pub(crate) use picks;
