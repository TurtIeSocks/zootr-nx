//! A type for each kind of game name that meets the others, so one handed
//! over for another doesn't compile. A name's list gives it its kind: what is
//! in [`map`](super::map) is a [`MapName`].

use std::cmp::Ordering;
use std::fmt;
use std::ops::Deref;

use ounce_romfs::{Romfs, pack_file};

use super::{Name, made};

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
                f.pad(self.get())
            }
        }

        /// Its text, or its hash while no dump is open to read that from.
        impl fmt::Debug for $Kind {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                match self.unread() {
                    Some(hash) => f.write_str(&hash),
                    None => f.write_str(self.get()),
                }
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

        impl PartialEq<&str> for $Kind {
            fn eq(&self, other: &&str) -> bool {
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
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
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

        /// `held == item::X`, a name kept against a constant.
        impl PartialEq<&$Kind> for $Kind {
            fn eq(&self, other: &&$Kind) -> bool {
                self == *other
            }
        }

        text! { $Kind }
    )*};
}

text! { Name }

kinds! {
    /// An actor that isn't an item: a person, an enemy, a chest, a door.
    ActorName;
    /// An area: the name the maps of one place share. Most are filed in a
    /// folder by it, but not all: `placed::area_of` asks which.
    AreaName;
    /// What a flow holds: an entry point, or what one of its events does.
    EntryName;
    /// A GameData entry: a flag, a count, a value or a struct of them.
    FlagName;
    /// What the game starts by name: a flow, a cutscene, or an event it has a
    /// row for.
    FlowName;
    /// An item: a row of the game's own item table.
    ItemName;
    /// A map.
    MapName;
    /// A logic module: a graph the game runs for a map, a room or an actor.
    ModuleName;
}

/// Makes `of` for the kinds read from the game's files or made up as a seed is
/// built, and sorts them by their text, as what a seed walks, deals and writes
/// has always been sorted: by hash it would come out another way.
macro_rules! from_text {
    ($($(#[$doc:meta])* $Kind:ident;)*) => {$(
        impl $Kind {
            $(#[$doc])*
            pub fn of(text: &str) -> Self {
                Self(made::name(text))
            }
        }

        impl Ord for $Kind {
            fn cmp(&self, other: &Self) -> Ordering {
                self.get().cmp(other.get())
            }
        }

        impl PartialOrd for $Kind {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }
    )*};
}

from_text! {
    /// The area called `text`, one read from the game's files. It doesn't ask
    /// whether the game has it.
    AreaName;
    /// The item called `text`: one read from the game's files, or one made up
    /// as the seed is built. It doesn't ask whether the game has it.
    ItemName;
    /// The map called `text`, one read from the game's files. It doesn't ask
    /// whether the game has it.
    MapName;
}

impl ActorName {
    /// The name, or `None` when `romfs` is of a build without the actor: an
    /// update brought it.
    pub fn within(&self, romfs: &Romfs) -> Option<&'static str> {
        self.0.find().filter(|name| romfs.has(&pack_file(name)))
    }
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
    use crate::known::{
        ActorName, AreaName, ItemName, MapName, Name, area, hash, is_dump_name, item, map, ours,
    };

    const HILL: &MapName = &MapName(Name(hash("FakeHill")));

    #[test]
    fn a_kind_of_name_reads_as_a_name_and_as_text() {
        let any = |name: &Name| name.0;
        let text = |text: &str| hash(text);
        assert_eq!(any(HILL), hash("FakeHill"));
        assert_eq!(any(HILL), HILL.name().0);
        // One of ours, which reads the same with or without a dump.
        assert_eq!(text(ours::name::MAGIC_BEANS), hash(ours::MAGIC_BEANS));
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
        let field = map::HYRULE_FIELD_CHILD;
        assert!(*field == *field.get() && **field == field.to_string());
        assert!(*field != *map::HYRULE_FIELD_ADULT.get());
    }

    #[test]
    fn a_name_fills_the_column_its_text_would() {
        let (field, text) = (map::HYRULE_FIELD_CHILD, map::HYRULE_FIELD_CHILD.get());
        assert_eq!(format!("{field:<30}|"), format!("{text:<30}|"));
        assert_eq!(format!("{:>30}", field.name()), format!("{text:>30}"));
    }

    #[test]
    fn an_item_made_from_text_reads_back() {
        let made = ItemName::of("FakeMade_7");
        assert_eq!(made.get(), "FakeMade_7");
        assert_eq!(made, ItemName::of(made.as_ref()));
        assert_eq!(ItemName::of("").get(), "");
        assert!(!is_dump_name("FakeMade_7") && made.find().is_none());
    }

    #[test]
    fn an_item_of_text_is_the_constant_with_that_name() {
        const SWORD: &ItemName = &ItemName(Name(hash("FakeSword")));
        assert!(ItemName::of("FakeSword") == SWORD);
        // One of ours, and one of the game's, which has no text without a dump.
        for item in [ours::name::MAGIC_BEANS, item::BOMB] {
            assert_eq!(ItemName::of(item), *item);
        }
    }

    /// Fails unless names made from text sort as the text does.
    fn sorts_as_text<T: Ord + Copy + std::ops::Deref<Target = Name>>(of: fn(&str) -> T) {
        let mut text = [
            "b",
            "FakeMade_7",
            "a",
            "Z",
            ours::MAGIC_BEANS,
            "FakeMade_10",
        ];
        let mut names = text.map(of);
        text.sort();
        names.sort();
        assert_eq!(names.map(|n| n.get()), text);
    }

    // A seed's order is its items' text order, so theirs can't be another.
    #[test]
    fn items_sort_as_their_text_does() {
        sorts_as_text(ItemName::of);
    }

    // The maps a seed walks, plans and writes out are in text order too.
    #[test]
    fn maps_sort_as_their_text_does() {
        sorts_as_text(MapName::of);
    }

    // The areas a report counts and the app lists are in text order too.
    #[test]
    fn areas_sort_as_their_text_does() {
        sorts_as_text(AreaName::of);
    }

    #[test]
    fn an_area_made_from_text_is_the_constant_with_that_name() {
        const DALE: &AreaName = &AreaName(Name(hash("FakeDaleArea")));
        assert!(AreaName::of("FakeDaleArea") == DALE);
        assert_eq!(AreaName::of("FakeDaleArea").get(), "FakeDaleArea");
    }

    // A dungeon is one map and one area, and the game has one name for both.
    #[test]
    fn a_dungeon_s_area_and_map_have_one_name() {
        assert_eq!(area::FIRE_TEMPLE.0, map::FIRE_TEMPLE.0);
    }

    #[test]
    fn a_map_made_from_text_is_the_constant_with_that_name() {
        // Not `HILL`: once made, a name reads as its text in every test.
        const VALE: &MapName = &MapName(Name(hash("FakeVale")));
        assert!(MapName::of("FakeVale") == VALE);
        assert_eq!(MapName::of("FakeVale").get(), "FakeVale");
    }
}
