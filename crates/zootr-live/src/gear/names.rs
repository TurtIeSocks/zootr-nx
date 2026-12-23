//! The names an item call takes: what a word a player writes means on the
//! menu, and why one is refused before anything is pressed.

use std::fmt;

use serde::Serialize;

use super::named;
use super::worn::{KOKIRI_BOOTS, PAIRS};
use crate::dev::aim::{self, Weapon};
use zootr_game::known::ItemName;

/// How many of the closest names a word that names no item is offered.
const CLOSEST: usize = 5;

/// Why an item call pressed nothing.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    /// `item` names no item `find` knows. `closest` are the nearest that do.
    Unnamed { item: String, closest: Vec<String> },
    /// `item` names an item, but none the menu puts on: a song, a wallet,
    /// a bag, a key and the like, which Link holds without wielding.
    OffMenu { item: String },
    /// Link doesn't hold `item`. `held` is what he holds that the menu
    /// puts on, and `above` the one of it that took the menu's cell from
    /// `item`, a tier under it.
    Unheld {
        item: String,
        held: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        above: Option<String>,
    },
    /// `item` doesn't fire at a target. `aimed` are those that do.
    Unaimed { item: String, aimed: Vec<String> },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Unnamed { item, closest } if closest.is_empty() => {
                write!(f, "{item} names no item, and none is close")
            }
            Self::Unnamed { item, closest } => {
                write!(f, "{item} names no item. Closest: {}", closest.join(", "))
            }
            Self::OffMenu { item } => write!(
                f,
                "{item} isn't put on from the menu: item takes what goes on ZR, \
                 a mask, a trade item, a sword, a shield, a tunic or boots"
            ),
            Self::Unheld {
                item,
                above: Some(above),
                ..
            } => write!(
                f,
                "the menu puts on {above}, not {item}: they share a cell, which shows the \
                 higher tier Link holds. Only a count of 0 takes {above} away, not its IsGet"
            ),
            Self::Unheld { item, held, .. } if held.is_empty() => {
                write!(
                    f,
                    "Link doesn't hold {item}. He holds nothing the menu puts on"
                )
            }
            Self::Unheld { item, held, .. } => {
                write!(f, "Link doesn't hold {item}. He holds {}", held.join(", "))
            }
            Self::Unaimed { item, aimed } => {
                write!(f, "{item} can't be aimed. These can: {}", aimed.join(", "))
            }
        }
    }
}

impl std::error::Error for Refused {}

/// The menu's names `typed` may mean, any of which Link may hold: what a
/// name `give` takes, a `--start` word, a progressive line's word or id
/// (each of its levels), or [`KOKIRI_BOOTS`] (either pair, to take off)
/// names. A word that names none as typed is read as [`spelled`]. Refused
/// with the closest of `items` (what `find` lists) when it names none, and
/// as off the menu when what it names isn't put on from there.
fn names_of(typed: &str, items: &[String]) -> Result<Vec<String>, Refused> {
    let spelled = spelled(typed);
    let word = match knows(typed, items) {
        true => typed,
        false => &spelled,
    };
    let named: Vec<&str> = match line(word) {
        Some(line) => (line.levels.iter())
            .flat_map(|&(drop, pouch)| [drop.get(), pouch.get()])
            .collect(),
        None if word == KOKIRI_BOOTS => PAIRS.iter().map(|p| p.get()).collect(),
        None if knows(word, items) => vec![named(word)],
        None => vec![],
    };
    if !named.is_empty() {
        let menu = zootr_edits::inventory::menu().concat();
        let on: Vec<String> = (named.into_iter())
            .filter(|n| menu.iter().any(|m| m.get() == *n))
            .map(str::to_owned)
            .collect();
        return match on.is_empty() {
            true => Err(Refused::OffMenu { item: typed.into() }),
            false => Ok(on),
        };
    }
    let closest = crate::find::ranked(typed, items.iter().map(String::as_str));
    Err(Refused::Unnamed {
        item: typed.into(),
        closest: (closest.into_iter().take(CLOSEST))
            .map(str::to_owned)
            .collect(),
    })
}

/// The progressive line `word` (its word or id) names.
fn line(word: &str) -> Option<&'static zootr_ids::progressive::Line> {
    zootr_ids::progressive::by_word(word).or_else(|| zootr_ids::progressive::by_id(word))
}

/// Whether `word` names an item as [`names_of`] reads it.
fn knows(word: &str, items: &[String]) -> bool {
    line(word).is_some()
        || word == KOKIRI_BOOTS
        || named(word) != word
        || items.iter().any(|i| i == word)
}

/// `typed` as the words spell items: lower case, a hyphen for each space
/// or underscore, no apostrophe (`Iron Boots`, `zelda's lullaby`).
pub(super) fn spelled(typed: &str) -> String {
    (typed.trim().to_lowercase().chars())
        .filter(|&c| c != '\'')
        .map(|c| match c {
            ' ' | '_' => '-',
            c => c,
        })
        .collect()
}

/// The one of `names` (what `typed` names) that Link holds, refused with
/// what he holds otherwise, naming it as typed.
pub(super) fn check_held(
    typed: &str,
    names: &[String],
    held: &[&'static ItemName],
) -> Result<&'static ItemName, Refused> {
    let meant = |i: &ItemName| names.iter().any(|n| n == i.get());
    let found = held.iter().find(|h| meant(h));
    found.copied().ok_or_else(|| {
        let menu = zootr_edits::inventory::menu();
        let above = (menu.iter())
            .filter(|cell| cell.iter().any(|i| meant(i)))
            .find_map(|cell| held.iter().find(|h| cell.contains(h)));
        Refused::Unheld {
            item: typed.into(),
            held: held.iter().map(|h| h.get().to_owned()).collect(),
            above: above.map(|h| h.get().to_owned()),
        }
    })
}

/// The weapons among `names`.
pub(super) fn weapons(names: &[String]) -> impl Iterator<Item = Weapon> + '_ {
    names.iter().filter_map(|n| aim::weapon(n))
}

/// The weapon of `names` that ZR, holding `ring`, holds already. Known for
/// a weapon alone: the menu's names of the other ZR items aren't.
pub(super) fn already_on(names: &[String], ring: Option<Weapon>) -> Option<Weapon> {
    ring.filter(|&r| weapons(names).any(|w| w == r))
}

/// The weapon of `names` (what `typed` names), refused with those there
/// are.
fn aimable(typed: &str, names: &[String]) -> Result<Weapon, Refused> {
    weapons(names).next().ok_or_else(|| Refused::Unaimed {
        item: typed.into(),
        aimed: (Weapon::ALL.iter())
            .map(|w| w.item().get().to_owned())
            .collect(),
    })
}

/// The menu's names `name` may mean, as [`item`](super::item()) reads it from `items`
/// (what `find` lists) before the game is read: refused as it refuses
/// them, and when `aimed` unless one is a weapon.
pub fn wieldable(name: &str, items: &[String], aimed: bool) -> Result<Vec<String>, Refused> {
    let names = names_of(name, items)?;
    if aimed {
        aimable(name, &names)?;
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::item;
    use zootr_ids::vocab::Item;

    /// What `word` names, `find` listing it.
    fn names(word: &str) -> Vec<String> {
        names_of(word, &[word.to_owned()]).unwrap()
    }

    #[test]
    fn an_item_he_doesnt_hold_is_refused_with_what_he_does() {
        let held = [item::WEAPON_RANGE_BOW, item::BOOMERANG];
        let boomerang = names(item::BOOMERANG.get());
        assert_eq!(
            check_held("boomerang", &boomerang, &held),
            Ok(item::BOOMERANG)
        );
        let refused = check_held("hookshot", &names("hookshot"), &held).unwrap_err();
        assert_eq!(
            refused,
            Refused::Unheld {
                item: "hookshot".into(),
                held: vec![
                    item::WEAPON_RANGE_BOW.get().into(),
                    item::BOOMERANG.get().into()
                ],
                above: None,
            }
        );
        assert_eq!(
            refused.to_string(),
            format!(
                "Link doesn't hold hookshot. He holds {}, {}",
                item::WEAPON_RANGE_BOW.get(),
                item::BOOMERANG.get()
            )
        );
        let none = check_held("hookshot", &names("hookshot"), &[]).unwrap_err();
        assert!(
            none.to_string()
                .ends_with("He holds nothing the menu puts on")
        );
        let json = serde_json::to_value(&none).unwrap();
        assert_eq!(json["refused"], "unheld");
    }

    /// A run took the Longshot's `IsGet` away and was told Link didn't
    /// hold the Hookshot he had: the menu goes by the count (2026-12-23).
    #[test]
    fn a_lower_tier_is_refused_by_the_one_that_took_its_cell() {
        let held = [item::BOOMERANG, item::LONGSHOT];
        let refused = check_held("hookshot", &names("hookshot"), &held).unwrap_err();
        let Refused::Unheld { above, .. } = &refused else {
            panic!("{refused:?}");
        };
        assert_eq!(above.as_deref(), Some(item::LONGSHOT.get()));
        let said = refused.to_string();
        assert!(
            said.starts_with(&format!(
                "the menu puts on {}, not hookshot",
                item::LONGSHOT.get()
            )),
            "{said}"
        );
    }

    #[test]
    fn a_progressive_word_is_held_by_whichever_level_he_holds() {
        let line = zootr_ids::progressive::named(item::LONGSHOT).unwrap();
        for word in [line.word(), line.id()] {
            let names = names(&word);
            let held = [item::BOOMERANG, item::LONGSHOT];
            assert_eq!(check_held(&word, &names, &held), Ok(item::LONGSHOT));
        }
    }

    #[test]
    fn a_word_that_names_no_item_is_refused_with_the_closest() {
        let items = ["Item_FakeBomb", "Item_FakeBombBag", "Item_FakeHook"].map(String::from);
        let refused = names_of("bomb", &items).unwrap_err();
        let Refused::Unnamed { item, closest } = &refused else {
            panic!("{refused:?}");
        };
        assert_eq!(item, "bomb");
        assert_eq!(closest, &["Item_FakeBomb", "Item_FakeBombBag"]);
        assert!(
            refused
                .to_string()
                .starts_with("bomb names no item. Closest: ")
        );
        assert_eq!(
            serde_json::to_value(&refused).unwrap()["refused"],
            "unnamed"
        );
        let none = names_of("Fake", &[]).unwrap_err();
        assert_eq!(none.to_string(), "Fake names no item, and none is close");
    }

    /// Checks what each of `items` (what `find` lists) resolves to against
    /// what the menu puts on: never unnamed, only menu names when taken,
    /// and taken whenever the start word, line or name itself is one the
    /// menu puts on. The words refused as off the menu.
    fn taken_as_the_menu_has_it(items: &[String]) -> Vec<String> {
        let menu: Vec<&str> = (zootr_edits::inventory::menu().concat().into_iter())
            .map(|n| n.get())
            .collect();
        let line = |w: &str| {
            zootr_ids::progressive::by_word(w).or_else(|| zootr_ids::progressive::by_id(w))
        };
        let mut off = vec![];
        for word in items {
            let own: Vec<&str> = match line(word) {
                Some(l) => (l.levels.iter())
                    .flat_map(|&(d, p)| [d.get(), p.get()])
                    .collect(),
                None => (Item::from_word(word).and_then(Item::slot))
                    .map_or(vec![word.as_str()], |a| vec![a.get()]),
            };
            let on: Vec<&str> = own.into_iter().filter(|n| menu.contains(n)).collect();
            match names_of(word, items) {
                Ok(names) => {
                    assert!(!names.is_empty(), "{word}");
                    for n in &names {
                        assert!(menu.contains(&n.as_str()), "{word} gave {n}, off the menu");
                    }
                    for n in &on {
                        assert!(names.iter().any(|x| x == n), "{word} lost {n}: {names:?}");
                    }
                }
                Err(Refused::OffMenu { .. }) => {
                    assert!(on.is_empty(), "{word} names {on:?}, on the menu");
                    off.push(word.clone());
                }
                Err(other) => panic!("{word}: {other}"),
            }
        }
        off
    }

    #[test]
    fn every_word_and_id_find_offers_is_taken_as_the_menu_has_it() {
        let menu = zootr_edits::inventory::menu().concat();
        let offered = (zootr_ids::starting::word_list().into_iter())
            .chain(zootr_ids::progressive::ids())
            .chain(menu.iter().map(|n| n.get().to_owned()));
        let items: Vec<String> = offered.collect();
        let off = taken_as_the_menu_has_it(&items);
        // Every cell of the menu is reached by its own name.
        for n in &menu {
            assert!(!off.contains(&n.get().to_owned()), "{n}");
        }
        for word in ["deku-sticks", "slingshot", "deku-shield"] {
            assert!(!off.contains(&word.to_owned()), "{word}");
        }
        for word in ["bomb-bag", "nut-bag"] {
            assert!(off.contains(&word.to_owned()), "{word}: {off:?}");
        }
    }

    #[test]
    fn every_name_finds_item_list_holds_is_taken_as_the_menu_has_it() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let items = crate::find::items(&romfs).unwrap();
        assert!(items.len() > 100, "{}", items.len());
        let off = taken_as_the_menu_has_it(&items);
        assert!(off.len() < items.len(), "{off:?}");
    }

    /// The words a player writes for the boots: `find`'s, or plain names in
    /// any case (a run's `iron boots` and `kokiri-boots` read unnamed).
    #[test]
    fn the_boots_answer_to_the_words_a_player_writes() {
        let iron = vec![item::ARMOR_ADULT_HEAVY_BOOT.get().to_owned()];
        for word in ["iron-boots", "iron boots", "Iron Boots", "iron_boots"] {
            assert_eq!(names_of(word, &[]), Ok(iron.clone()), "{word}");
        }
        let hover = vec![item::ARMOR_ADULT_HOVER_BOOT.get().to_owned()];
        assert_eq!(names_of("Hover Boots", &[]), Ok(hover));
        let pairs: Vec<String> = PAIRS.iter().map(|p| p.get().to_owned()).collect();
        for word in ["kokiri-boots", "Kokiri Boots"] {
            assert_eq!(names_of(word, &[]), Ok(pairs.clone()), "{word}");
        }
        assert_eq!(
            names_of("Zelda's Lullaby", &[]),
            Err(Refused::OffMenu {
                item: "Zelda's Lullaby".into()
            }),
            "named as typed"
        );
        assert_eq!(
            names(item::ARMOR_ADULT_HEAVY_BOOT.get()),
            [item::ARMOR_ADULT_HEAVY_BOOT.get()],
            "find's own name, as it was"
        );
    }

    #[test]
    fn a_word_off_the_menu_is_refused_saying_why() {
        let refused = names_of("bomb-bag", &[]).unwrap_err();
        assert_eq!(
            refused,
            Refused::OffMenu {
                item: "bomb-bag".into()
            }
        );
        assert!(
            refused
                .to_string()
                .starts_with("bomb-bag isn't put on from the menu: ")
        );
        assert_eq!(
            serde_json::to_value(&refused).unwrap()["refused"],
            "off_menu"
        );
    }

    #[test]
    fn a_refusal_names_the_item_as_it_was_typed() {
        let held = [item::WEAPON_RANGE_SLING_SHOT];
        let sling = names("slingshot");
        assert_eq!(
            check_held("slingshot", &sling, &held),
            Ok(item::WEAPON_RANGE_SLING_SHOT),
            "a start word"
        );
        let typed = |word: &str| match check_held(word, &names(word), &held).unwrap_err() {
            Refused::Unheld { item, .. } => item,
            other => panic!("{other:?}"),
        };
        assert_eq!(typed("hookshot"), "hookshot");
        assert_eq!(typed("deku-sticks"), "deku-sticks");
        assert_eq!(typed(item::HOOKSHOT.get()), item::HOOKSHOT.get());
    }

    #[test]
    fn zr_holds_a_weapon_already_by_its_ring_name() {
        let on = |word: &str, ring: &str| already_on(&names(word), Weapon::on_ring(ring));
        assert_eq!(on("slingshot", "SlingShot"), Some(Weapon::Slingshot));
        assert_eq!(on(item::LONGSHOT.get(), "Longshot"), Some(Weapon::Longshot));
        assert_eq!(on("bow", "SlingShot"), None);
        assert_eq!(on("deku-sticks", "Empty"), None, "no ring name known");
    }

    #[test]
    fn an_item_that_cant_be_aimed_is_refused_with_those_that_can() {
        assert_eq!(
            aimable("slingshot", &names("slingshot")),
            Ok(Weapon::Slingshot)
        );
        let refused = aimable("deku-shield", &names("deku-shield")).unwrap_err();
        let Refused::Unaimed { item, aimed } = &refused else {
            panic!("{refused:?}");
        };
        assert_eq!(item, "deku-shield");
        assert_eq!(aimed.len(), 6);
        assert!(aimed.contains(&self::item::LONGSHOT.get().to_owned()));
        assert!(
            refused
                .to_string()
                .starts_with("deku-shield can't be aimed. These can: ")
        );
        assert_eq!(
            serde_json::to_value(&refused).unwrap()["refused"],
            "unaimed"
        );
    }
}
