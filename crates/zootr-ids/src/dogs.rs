//! The dogs: Richard, and the Market's strays by the names a seed gives them.

use std::collections::BTreeMap;

use oot_api::{Ability, Placement};
use serde::{Deserialize, Deserializer, Serialize, de};

use crate::known::{ActorName, ItemName, Name, actor, field, flow, ours::name};
use crate::living::{self, Soul};
use crate::paths::model_file;
use crate::settings::Setting;
use crate::typed::words;
use crate::vocab::Item;

words! {
    /// One of the game's dogs.
    Dog {
        Biscuit = "biscuit";
        Mochi = "mochi";
        Pretzel = "pretzel";
        Maple = "maple";
        Pudding = "pudding";
        Croissant = "croissant";
        Beans = "beans";
        Pickle = "pickle";
        Dumpling = "dumpling";
        Noodle = "noodle";
        Waffles = "waffles";
        Richard = "richard";
    }
}

impl<'de> Deserialize<'de> for Dog {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let word = String::deserialize(from)?;
        Self::from_word(&word).ok_or_else(|| de::Error::custom(format!("no dog is `{word}`")))
    }
}

/// A dog standing on one map at its spot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    /// The map, by its place word.
    pub map: String,
    /// The part of the logic Link greets it from, as a room file names it.
    pub part: String,
    pub at: [f32; 3],
}

/// Where a moved dog can be: the same place on each map that shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    /// The pause map's area it lies in, or the dungeon, as the player reads
    /// it: `Lake Hylia`.
    pub area: String,
    /// How far from it a dog's own path can run, in m.
    pub loops: f32,
    /// Whether it's in the Market's streets.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub street: bool,
    pub stands: Vec<Stand>,
}

/// The win of a seed that hunts the dogs, in the goals' words.
pub const HUNTED: &str = "12 of dogs";

/// Each moved dog's spot. Empty with the dogs left where the game has them.
pub type Spots = BTreeMap<Dog, Spot>;

/// A stray as the game has it: several share an actor, told apart by instance.
#[derive(Clone, Copy)]
pub struct Stray {
    pub actor: &'static ActorName,
    pub instance: &'static Name,
    pub placed: Placement,
    /// The node in the Market's dog graph that makes it, named for the place
    /// it stands in.
    pub prefab: &'static Name,
}

/// Richard's two actors: the child's, and the grown Link's.
pub const RICHARD: [&ActorName; 2] = [actor::ANIMAL_DOG_RICHARD_01, actor::ANIMAL_DOG_RICHARD_03];

/// Where the game has Richard in the Market while he's missing: it draws one
/// each night.
pub const RICHARDS_PLACES: [Placement; 3] = [
    Placement::MarketRichardFirst,
    Placement::MarketRichardSecond,
    Placement::MarketRichardThird,
];

const fn soul(
    dog: Dog,
    item: Item,
    actor: &'static ItemName,
    english: &'static str,
    wakes: &'static str,
    word: Ability,
) -> Soul {
    Soul {
        item,
        actor,
        shown: dog.host(),
        english,
        wakes,
        setting: Setting::DogSouls,
        word,
    }
}

/// Each dog's soul, in [`Dog::ALL`]'s order.
#[rustfmt::skip]
pub const SOULS: [Soul; Dog::ALL.len()] = [
    soul(Dog::Biscuit, Item::BiscuitSoul, name::SOUL_BISCUIT, "Biscuit's Soul", "Biscuit", Ability::SoulBiscuit),
    soul(Dog::Mochi, Item::MochiSoul, name::SOUL_MOCHI, "Mochi's Soul", "Mochi", Ability::SoulMochi),
    soul(Dog::Pretzel, Item::PretzelSoul, name::SOUL_PRETZEL, "Pretzel's Soul", "Pretzel", Ability::SoulPretzel),
    soul(Dog::Maple, Item::MapleSoul, name::SOUL_MAPLE, "Maple's Soul", "Maple", Ability::SoulMaple),
    soul(Dog::Pudding, Item::PuddingSoul, name::SOUL_PUDDING, "Pudding's Soul", "Pudding", Ability::SoulPudding),
    soul(Dog::Croissant, Item::CroissantSoul, name::SOUL_CROISSANT, "Croissant's Soul", "Croissant", Ability::SoulCroissant),
    soul(Dog::Beans, Item::BeansSoul, name::SOUL_BEANS, "Beans's Soul", "Beans", Ability::SoulBeans),
    soul(Dog::Pickle, Item::PickleSoul, name::SOUL_PICKLE, "Pickle's Soul", "Pickle", Ability::SoulPickle),
    soul(Dog::Dumpling, Item::DumplingSoul, name::SOUL_DUMPLING, "Dumpling's Soul", "Dumpling", Ability::SoulDumpling),
    soul(Dog::Noodle, Item::NoodleSoul, name::SOUL_NOODLE, "Noodle's Soul", "Noodle", Ability::SoulNoodle),
    soul(Dog::Waffles, Item::WafflesSoul, name::SOUL_WAFFLES, "Waffles's Soul", "Waffles", Ability::SoulWaffles),
    soul(Dog::Richard, Item::RichardSoul, name::SOUL_RICHARD, "Richard's Soul", "Richard", Ability::SoulRichard),
];

/// A dog's letter, and the stray it is.
type Row = (u8, Option<Stray>);

const fn stray(
    mark: u8,
    actor: &'static ActorName,
    instance: &'static Name,
    placed: Placement,
    prefab: &'static Name,
) -> Row {
    let stray = Stray {
        actor,
        instance,
        placed,
        prefab,
    };
    (mark, Some(stray))
}

impl Dog {
    const fn row(self) -> Row {
        match self {
            Dog::Biscuit => stray(
                b'1',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_01,
                Placement::MarketDogBiscuit,
                field::ANIMAL_DOG_BROWN_F406,
            ),
            Dog::Mochi => stray(
                b'2',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_02,
                Placement::MarketDogMochi,
                field::ANIMAL_DOG_BROWN_F7CE,
            ),
            Dog::Pretzel => stray(
                b'3',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_03,
                Placement::MarketDogPretzel,
                field::ANIMAL_DOG_BROWN_E82E,
            ),
            Dog::Maple => stray(
                b'4',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_04,
                Placement::MarketDogMaple,
                field::ANIMAL_DOG_BROWN_4696,
            ),
            Dog::Pudding => stray(
                b'5',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_05,
                Placement::MarketDogPudding,
                field::ANIMAL_DOG_BROWN_34CC,
            ),
            Dog::Croissant => stray(
                b'6',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_06,
                Placement::MarketDogCroissant,
                field::ANIMAL_DOG_BROWN_9B0B,
            ),
            Dog::Beans => stray(
                b'7',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_07,
                Placement::MarketDogBeans,
                field::ANIMAL_DOG_BROWN_A481,
            ),
            Dog::Pickle => stray(
                b'8',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_08,
                Placement::MarketDogPickle,
                field::ANIMAL_DOG_BROWN_CECA,
            ),
            Dog::Dumpling => stray(
                b'A',
                actor::ANIMAL_DOG_WHITE,
                field::STRAY_WHITE_01,
                Placement::MarketDogDumpling,
                field::ANIMAL_DOG_WHITE_FCEC,
            ),
            Dog::Noodle => stray(
                b'B',
                actor::ANIMAL_DOG_WHITE,
                field::STRAY_WHITE_02,
                Placement::MarketDogNoodle,
                field::ANIMAL_DOG_WHITE_12B3,
            ),
            Dog::Waffles => stray(
                b'C',
                actor::ANIMAL_DOG_WHITE,
                field::STRAY_WHITE_03,
                Placement::MarketDogWaffles,
                field::ANIMAL_DOG_WHITE_A624,
            ),
            Dog::Richard => (b'R', None),
        }
    }

    /// Its name, as the player reads it.
    pub fn name(self) -> String {
        let word = self.word();
        word[..1].to_uppercase() + &word[1..]
    }

    /// The Bool a seed that moves the dogs keeps in the save: whether Link
    /// has greeted this one.
    pub fn found(self) -> String {
        format!("Zootr{}Found", self.name())
    }

    /// The letter its own model and coat are marked with.
    pub const fn mark(self) -> u8 {
        self.row().0
    }

    /// The stray it is in the game. Richard is none.
    pub const fn stray(self) -> Option<Stray> {
        self.row().1
    }

    /// The game's actor it is while it's in the Market.
    pub const fn host(self) -> &'static ActorName {
        match self.stray() {
            Some(stray) => stray.actor,
            None => RICHARD[0],
        }
    }

    pub const fn soul(self) -> &'static Soul {
        &living::ALL[living::DOGS_FROM + self as usize]
    }

    /// The actor a stray's own copy is.
    pub fn copy(self) -> String {
        format!("{}_Rando_{}", flow::ANIMAL_DOG, self.mark() as char)
    }

    /// The model project of its own, as long as the game's, as a rename
    /// needs.
    pub fn project(self) -> String {
        let dogs = flow::ANIMAL_DOG.get();
        format!("{}{}", &dogs[..dogs.len() - 1], self.mark() as char)
    }

    /// The file of its own model.
    pub fn model(self) -> String {
        model_file(&self.project(), flow::ANIMAL_DOG)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn each_dog_has_a_mark_and_a_spot_of_its_own() {
        let marks: BTreeSet<_> = Dog::ALL.iter().map(|d| d.mark()).collect();
        assert_eq!(marks.len(), Dog::ALL.len());
        let strays = Dog::ALL.iter().filter_map(|d| d.stray());
        let spots: BTreeSet<_> = strays.map(|s| s.placed.hash()).collect();
        assert_eq!(spots.len(), Dog::ALL.len() - 1);
    }

    #[test]
    fn the_hunt_wants_every_dog() {
        assert_eq!(HUNTED, format!("{} of dogs", Dog::ALL.len()));
    }

    #[test]
    fn a_dogs_project_is_as_long_as_the_games() {
        for dog in Dog::ALL {
            assert_eq!(dog.project().len(), flow::ANIMAL_DOG.len(), "{dog}");
        }
    }
}
