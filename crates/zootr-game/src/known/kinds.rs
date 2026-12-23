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
        #[repr(transparent)]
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
    /// An actor that isn't an item: a person, an enemy, a chest, a door.
    ActorName;
    /// What a flow holds: an entry point, or what one of its events does.
    EntryName;
    /// A GameData entry: a flag, a count, a value or a struct of them.
    FlagName;
    /// What the game starts by name: a flow, a cutscene, or an event it has a
    /// row for.
    FlowName;
    /// An item: a row of the game's own item table.
    ItemName;
    /// An area, one of its maps, or a part of a map with logic of its own.
    MapName;
}

/// The names the game uses for two things, each said as the other.
macro_rules! also {
    ($($(#[$doc:meta])* $Kind:ident::$other:ident() -> $Other:ident;)*) => {$(
        impl $Kind {
            $(#[$doc])*
            pub const fn $other(&self) -> &$Other {
                // SAFETY: both are a `Name` and nothing else (`repr(transparent)`).
                unsafe { &*std::ptr::from_ref(self).cast() }
            }
        }
    )*};
}

also! {
    /// The flow named for the actor: the game has one for most people.
    ActorName::flow() -> FlowName;
    /// The entry point with the flag's name: a flow has one for a few.
    FlagName::entry() -> EntryName;
    /// The entry point an event starts at, where it has the event's name.
    FlowName::entry() -> EntryName;
    /// The item as the actor a map places or a chest shows.
    ItemName::actor() -> ActorName;
    /// The flow named for the map: the game has one for a few.
    MapName::flow() -> FlowName;
}

#[cfg(test)]
mod tests {
    use crate::known::{ActorName, ItemName, MapName, Name, hash};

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
    fn an_item_reads_as_an_actor_in_a_constant() {
        const SWORD: &ItemName = &ItemName(Name(hash("FakeSword")));
        const PLACED: [&ActorName; 1] = [SWORD.actor()];
        assert_eq!(PLACED[0].0, SWORD.0);
    }

    #[test]
    fn a_kind_of_name_compares_with_text_both_ways() {
        let owned = "FakeHill".to_owned();
        assert!(HILL == "FakeHill" && *HILL == owned && owned == HILL && owned == *HILL);
        assert!("FakeHill" == *HILL && *"FakeHill" == *HILL && *HILL != *"FakeDale");
    }

    // CI has no dump, so there a name's text is its hash: `*x == *text` has
    // to hold for it as `x.get() == text` does.
    #[test]
    fn a_name_equals_its_own_text_with_or_without_the_dump() {
        assert!(HILL.get().starts_with('#'));
        assert!(*HILL == *HILL.get() && **HILL == HILL.to_string());
        assert!(*HILL != *Name(hash("FakeDale")).get());
    }
}
