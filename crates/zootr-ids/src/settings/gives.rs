//! What a setting's value gives outside the start inventory, and what a
//! seed leaves unshuffled.

use super::{At, GerudoFortress, Given, Kind, Setting, SettingDef, Words, value_word, words};
use crate::known::ItemName;
use crate::vocab::{Item, MASKS};

/// The items a setting's value starts Link with by its own path, not the
/// start inventory: the value, the items, and the toggle that shuffles them
/// instead. Met Zelda's letter, Gerudo Fortress Freed's membership card
/// while NPC Gifts is off, and the masks of a finished mask quest.
const GIVES: [(At, &[Item], Option<Setting>); 3] = [
    (At::On(Setting::MetZelda), &[Item::ZeldasLetter], None),
    (
        GerudoFortress::Freed.at(),
        &[Item::GerudoCard],
        Some(Setting::NpcGifts),
    ),
    (At::On(Setting::MaskQuestDone), &MASKS, None),
];

/// The abilities a seed can shuffle, each with its item. Off, a
/// randomizer's new game holds the item, so the inventory panes show it
/// held, the tiers above it free. A Vanilla+ game has no such item, or its
/// menus would show what the game doesn't have: Link lifts, swims and jumps
/// there by the setting alone.
pub const ABILITIES: [(Setting, Item); 3] = [
    (Setting::ShuffleLift, Item::PowerBracelet),
    (Setting::ShuffleSwim, Item::BronzeScale),
    (Setting::ShuffleJump, Item::KokirisFeather),
];

/// The items of the abilities a seed whose setting words are `on`
/// ([`crate::settings::words_on`]) leaves unshuffled, which a randomizer's new game holds.
pub fn unshuffled(on: &Words) -> Vec<&'static ItemName> {
    (ABILITIES.iter())
        .filter(|(id, _)| on.has(At::Off(*id)))
        .filter_map(|(_, item)| item.slot())
        .collect()
}

/// `def`'s [`SettingDef::gives`], from [`GIVES`] and [`ABILITIES`].
pub(super) fn gives(def: &SettingDef) -> Vec<Given> {
    let values: Vec<String> = match &def.kind {
        Kind::Toggle { .. } => vec![words::ON.into(), words::OFF.into()],
        Kind::Choice { options, .. } => options.iter().map(|o| o.id.clone()).collect(),
        Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => vec![],
    };
    let word = |value: &str| match def.kind {
        Kind::Toggle { .. } if value == words::ON => def.id.word().to_owned(),
        _ => value_word(def.id, value),
    };
    let off = |&(id, item): &(Setting, Item)| (At::Off(id), vec![item], None, true);
    let all: Vec<_> = (GIVES.iter())
        .map(|&(at, items, unless)| (at, items.to_vec(), unless, false))
        .chain(ABILITIES.iter().map(off))
        .collect();
    (values.into_iter())
        .filter_map(|value| {
            let (_, words, unless, randomizer) =
                all.iter().find(|(at, ..)| at.word() == word(&value))?;
            Some(Given {
                value,
                words: words.clone(),
                unless: *unless,
                randomizer: *randomizer,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{def, schema};
    use crate::starting;

    #[test]
    fn settings_give_their_items_locked() {
        let gives = |id: Setting| def(id).gives.clone();
        let given = |value: &str, item, unless, randomizer| {
            vec![Given {
                value: value.to_owned(),
                words: vec![item],
                unless,
                randomizer,
            }]
        };
        let met = given(words::ON, Item::ZeldasLetter, None, false);
        assert_eq!(gives(Setting::MetZelda), met);
        let freed = given(
            GerudoFortress::Freed.word(),
            Item::GerudoCard,
            Some(Setting::NpcGifts),
            false,
        );
        assert_eq!(gives(Setting::GerudoFortress), freed);
        let lift = given(words::OFF, Item::PowerBracelet, None, true);
        assert_eq!(gives(Setting::ShuffleLift), lift);
        let total: usize = schema().iter().map(|d| d.gives.len()).sum();
        assert_eq!(total, GIVES.len() + ABILITIES.len());
        let items = GIVES.iter().flat_map(|(_, items, _)| items.iter());
        for item in items.chain(ABILITIES.iter().map(|(_, item)| item)) {
            assert!(starting::startable(item.word()).is_ok(), "{item}");
        }
    }
}
