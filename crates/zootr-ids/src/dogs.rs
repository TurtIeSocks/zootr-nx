//! The dogs: Richard, and the Market's strays by the names a seed gives them.

use oot_api::Placement;

use crate::known::{ActorName, Name, actor, field, flow};
use crate::paths::model_file;
use crate::typed::words;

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

/// A stray as the game has it: several share an actor, told apart by instance.
#[derive(Clone, Copy)]
pub struct Stray {
    pub actor: &'static ActorName,
    pub instance: &'static Name,
    pub placed: Placement,
}

/// Richard's two actors: the child's, and the grown Link's.
pub const RICHARD: [&ActorName; 2] = [actor::ANIMAL_DOG_RICHARD_01, actor::ANIMAL_DOG_RICHARD_03];

/// A dog's letter, and the stray it is.
type Row = (u8, Option<Stray>);

const fn stray(
    mark: u8,
    actor: &'static ActorName,
    instance: &'static Name,
    placed: Placement,
) -> Row {
    let stray = Stray {
        actor,
        instance,
        placed,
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
            ),
            Dog::Mochi => stray(
                b'2',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_02,
                Placement::MarketDogMochi,
            ),
            Dog::Pretzel => stray(
                b'3',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_03,
                Placement::MarketDogPretzel,
            ),
            Dog::Maple => stray(
                b'4',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_04,
                Placement::MarketDogMaple,
            ),
            Dog::Pudding => stray(
                b'5',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_05,
                Placement::MarketDogPudding,
            ),
            Dog::Croissant => stray(
                b'6',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_06,
                Placement::MarketDogCroissant,
            ),
            Dog::Beans => stray(
                b'7',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_07,
                Placement::MarketDogBeans,
            ),
            Dog::Pickle => stray(
                b'8',
                actor::ANIMAL_DOG_BROWN,
                field::STRAY_BROWN_08,
                Placement::MarketDogPickle,
            ),
            Dog::Dumpling => stray(
                b'A',
                actor::ANIMAL_DOG_WHITE,
                field::STRAY_WHITE_01,
                Placement::MarketDogDumpling,
            ),
            Dog::Noodle => stray(
                b'B',
                actor::ANIMAL_DOG_WHITE,
                field::STRAY_WHITE_02,
                Placement::MarketDogNoodle,
            ),
            Dog::Waffles => stray(
                b'C',
                actor::ANIMAL_DOG_WHITE,
                field::STRAY_WHITE_03,
                Placement::MarketDogWaffles,
            ),
            Dog::Richard => (b'R', None),
        }
    }

    /// The letter its own model and coat are marked with.
    pub const fn mark(self) -> u8 {
        self.row().0
    }

    /// The stray it is in the game. Richard is none.
    pub const fn stray(self) -> Option<Stray> {
        self.row().1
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
    fn a_dogs_project_is_as_long_as_the_games() {
        for dog in Dog::ALL {
            assert_eq!(dog.project().len(), flow::ANIMAL_DOG.len(), "{dog}");
        }
    }
}
