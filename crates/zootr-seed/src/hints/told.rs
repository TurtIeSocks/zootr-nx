//! What each stone and each teller of a dedicated hint says, by name: what
//! the seed's report keeps, and the tracker and the menu show once heard.

use anyhow::Result;
use ounce_romfs::Romfs;

use super::{Dedicated, Hint, Names, Place};
use crate::generate::{SpecialHint, Spot, StoneHint, StoneWay, Told};
use crate::known::ItemName;
use crate::seed_names::SeedNames;

/// The stones' hints and the tellers' of a seed whose stones read `hints` and
/// whose tellers say `dedicated`, naming areas and items by `names`.
pub fn told(
    romfs: &Romfs,
    hints: &[Hint],
    dedicated: &[Dedicated],
    spots: &[Spot],
    names: &SeedNames,
) -> Result<(Vec<StoneHint>, Vec<SpecialHint>)> {
    let area = |a: &str| names.area(a);
    let item = |i: &ItemName| names.dealt(i);
    let stones = match hints.is_empty() {
        true => vec![],
        false => on_stones(&super::names(romfs)?, hints, area, item),
    };
    Ok((stones, special(dedicated, spots, area, item)))
}

/// Each of the stones `names` with the hint it reads, as
/// [`language`](super::language) hands them out: in turn, repeating when
/// there are fewer. `area` and `item` name an area and an item.
pub fn on_stones(
    names: &[String],
    hints: &[Hint],
    area: impl Fn(&str) -> String,
    item: impl Fn(&ItemName) -> String,
) -> Vec<StoneHint> {
    (names.iter().zip(hints.iter().cycle()))
        .map(|(name, hint)| {
            let (id, area_name) = area_of(&hint.place, &area);
            StoneHint {
                kind: hint.kind,
                name: name.clone(),
                area: id,
                area_name,
                place: check_of(&hint.place),
                item: match &hint.place {
                    Place::Dog { dog, .. } => dog.word().to_owned(),
                    _ => hint.item.map_or_else(String::new, |i| i.to_string()),
                },
                item_name: match &hint.place {
                    Place::Dog { dog, .. } => dog.name().to_owned(),
                    _ => hint.item.as_ref().map_or_else(String::new, &item),
                },
                hash: hint.hash,
                way: match &hint.place {
                    Place::Way(way) => Some(StoneWay {
                        vanilla_name: area(&way.vanilla),
                        to_name: area(&way.to),
                        way: way.clone(),
                    }),
                    _ => None,
                },
            }
        })
        .collect()
}

/// Each teller of `hints` once, in their order, with every item it names
/// (the altar's stones), each once (the stone bird's eight hours). One whose
/// line stays the game's is there too: it names what's at its own check, and
/// a teller left out would tell as much. A hint of what a check holds names
/// that check, by `spots`.
pub fn special(
    hints: &[Dedicated],
    spots: &[Spot],
    area: impl Fn(&str) -> String,
    item: impl Fn(&ItemName) -> String,
) -> Vec<SpecialHint> {
    let mut out: Vec<SpecialHint> = Vec::new();
    for hint in hints {
        let (id, area_name) = area_of(&hint.place, &area);
        let told = Told {
            area: id,
            area_name,
            place: match hint.line.names {
                Names::What(_) => (spots.iter().find(|s| Some(s.hash) == hint.hash))
                    .map_or_else(String::new, |s| s.name().to_owned()),
                _ => check_of(&hint.place),
            },
            item: hint.item.to_string(),
            item_name: hint.named.clone().unwrap_or_else(|| item(&hint.item)),
            hash: hint.hash,
        };
        let by = hint.line.by;
        match out.iter_mut().find(|h| h.name == by.name) {
            Some(h) if h.says.contains(&told) => {}
            Some(h) => h.says.push(told),
            None => out.push(SpecialHint {
                name: by.name.to_owned(),
                title: by.title.to_owned(),
                says: vec![told],
            }),
        }
    }
    out
}

/// The area `place` names, by its key and by name, or another world's check
/// in words.
fn area_of(place: &Place, area: impl Fn(&str) -> String) -> (String, String) {
    match (place, place.area()) {
        (_, Some(a)) => (a.to_owned(), area(a)),
        (Place::Words(words), _) => (words.clone(), words.clone()),
        (_, None) => Default::default(),
    }
}

/// The check `place` names, if it does.
fn check_of(place: &Place) -> String {
    match place {
        Place::Check { name, .. } => name.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyModes;
    use crate::known::{area, item};
    use crate::progressive::Lines;
    use crate::settings::{DungeonKeys, Setting, Words};

    fn spot(hash: u64, item: &ItemName, holder: &str) -> Spot {
        Spot {
            hash,
            area: area::KOKIRI_FOREST.to_string(),
            item: item.to_string(),
            holder: holder.to_string(),
            custom: format!("Fake Check {hash}"),
            ..Default::default()
        }
    }

    fn told_of(on: Setting, spots: &[Spot]) -> Vec<SpecialHint> {
        let keys = KeyModes::fixed(DungeonKeys::Vanilla);
        let hints =
            super::super::dedicated(spots, &Words::of([on]), None, &[], Lines::default(), &keys);
        special(
            &hints,
            spots,
            |a| format!("named {a}"),
            |i| format!("named {i}"),
        )
    }

    #[test]
    fn a_teller_lists_every_item_it_names_once() {
        let stones = [item::STONE_FOREST, item::STONE_FIRE, item::STONE_WATER];
        let medals = [item::MEDAL_LIGHT, item::MEDAL_FOREST];
        let spots: Vec<Spot> = (1..)
            .zip(stones.into_iter().chain(medals))
            .map(|(hash, item)| spot(hash, item, ""))
            .collect();
        let said = |hint: &SpecialHint| hint.says.iter().map(|t| t.hash).collect::<Vec<_>>();
        let altar = told_of(Setting::AltarHint, &spots);
        assert_eq!(altar.len(), 2, "one an age");
        assert_eq!(said(&altar[0]), [Some(1), Some(2), Some(3)]);
        assert_eq!(said(&altar[1]), [Some(4), Some(5)]);
        // Both diaries, Zelda and the soldier, and the bird's eight hours.
        for (on, item) in [
            (Setting::DampesDiary, item::HOOKSHOT),
            (Setting::OcarinaOfTimeHint, item::OCARINA_TIME),
            (Setting::StoneBirdHint, item::MELODY_SUN_SONG),
        ] {
            let told = told_of(on, &[spot(9, item, "")]);
            assert_eq!(told.len(), 1, "{on:?}");
            assert_eq!(said(&told[0]), [Some(9)], "{on:?}");
            assert_eq!(told[0].says[0].item_name, format!("named {item}"));
        }
    }

    #[test]
    fn a_hint_of_what_a_check_holds_names_the_check() {
        let held = spot(5, item::HAMMER, "House of Skulltula: 10");
        let told = told_of(Setting::TenTokenHint, std::slice::from_ref(&held));
        assert_eq!(told[0].says[0].place, held.name());
        // A hint of where an item is names its area alone.
        let told = told_of(Setting::DampesDiary, &[spot(5, item::HOOKSHOT, "")]);
        assert_eq!(told[0].says[0].place, "");
        assert_eq!(
            told[0].says[0].area_name,
            format!("named {}", area::KOKIRI_FOREST)
        );
    }

    /// A missing teller would tell where its item is.
    #[test]
    fn an_answer_at_the_tellers_own_check_is_listed() {
        let home = spot(6, item::SWORD_BIGGORON, "Biggoron");
        let told = told_of(Setting::BiggoronHint, &[home]);
        assert_eq!(told[0].title, "Biggoron");
        assert_eq!(told[0].says[0].hash, Some(6));
        assert!(told_of(Setting::BiggoronHint, &[]).is_empty());
    }
}
