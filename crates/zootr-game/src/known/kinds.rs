//! A type for each kind of game name that meets the others, so one handed
//! over for another doesn't compile. A name's list gives it its kind: an
//! area is in [`map`](super::map), which makes it a [`MapName`].

use std::fmt;
use std::ops::Deref;

use super::Name;

/// What every name does, whatever its kind: it reads as its text, and
/// compares with text by hash, which needs no dump.
// `==` with strings goes both ways. std's `&A == &B` covers the references,
// and `String == &Name` reads a field against a constant.
macro_rules! text {
    ($Kind:ident) => {
        /// As the bytes `murmur3` hashes.
        impl AsRef<[u8]> for $Kind {
            fn as_ref(&self) -> &[u8] {
                self.get().as_bytes()
            }
        }

        impl AsRef<str> for $Kind {
            fn as_ref(&self) -> &str {
                self.get()
            }
        }

        impl fmt::Display for $Kind {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str(self.get())
            }
        }

        impl fmt::Debug for $Kind {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str(self.get())
            }
        }

        impl PartialEq<str> for $Kind {
            fn eq(&self, other: &str) -> bool {
                self.is(other)
            }
        }

        impl PartialEq<String> for $Kind {
            fn eq(&self, other: &String) -> bool {
                self.is(other)
            }
        }

        impl PartialEq<$Kind> for str {
            fn eq(&self, other: &$Kind) -> bool {
                other.is(self)
            }
        }

        impl PartialEq<$Kind> for String {
            fn eq(&self, other: &$Kind) -> bool {
                other.is(self)
            }
        }

        impl PartialEq<&$Kind> for String {
            fn eq(&self, other: &&$Kind) -> bool {
                other.is(self)
            }
        }

        impl PartialEq<$Kind> for &str {
            fn eq(&self, other: &$Kind) -> bool {
                other.is(self)
            }
        }

        impl PartialEq<&$Kind> for str {
            fn eq(&self, other: &&$Kind) -> bool {
                other.is(self)
            }
        }
    };
}

/// Makes each kind: a [`Name`] that says what it names. It's read as a
/// `Name` where one is asked for, and never as another kind.
macro_rules! kinds {
    ($($(#[$doc:meta])* $Kind:ident;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $Kind(pub Name);

        impl $Kind {
            /// The name without its kind, for a constant that holds any: only
            /// there does it not come by itself.
            pub const fn name(&self) -> &Name {
                &self.0
            }
        }

        impl Deref for $Kind {
            type Target = Name;
            fn deref(&self) -> &Name {
                &self.0
            }
        }

        text! { $Kind }
    )*};
}

text! { Name }

kinds! {
    /// A GameData entry: a flag, a count, a value or a struct of them.
    FlagName;
    /// An area, one of its maps, or a part of a map with logic of its own.
    MapName;
}

impl MapName {
    /// The flow named for the map: the game has one for a few.
    pub const fn flow(&self) -> &Name {
        self.name()
    }
}

#[cfg(test)]
mod tests {
    use crate::known::{MapName, Name, hash};

    const HILL: &MapName = &MapName(Name(hash("FakeHill")));

    #[test]
    fn a_kind_of_name_reads_as_a_name_and_as_text() {
        let any = |name: &Name| name.0;
        let text = |text: &str| hash(text);
        assert_eq!(any(HILL), hash("FakeHill"));
        assert_eq!(any(HILL), HILL.name().0);
        // No dump has the name, so it reads as its hash.
        assert_eq!(text(HILL), hash(&format!("#{:016x}", HILL.0.0)));
    }

    #[test]
    fn a_kind_of_name_compares_with_text_both_ways() {
        let owned = "FakeHill".to_owned();
        assert!(HILL == "FakeHill" && *HILL == owned && owned == HILL && owned == *HILL);
        assert!("FakeHill" == *HILL && *"FakeHill" == *HILL && *HILL != *"FakeDale");
    }
}
