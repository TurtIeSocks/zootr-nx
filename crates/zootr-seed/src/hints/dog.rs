//! Dog hints: in a hunt whose dogs can be anywhere, a stone names the area
//! one is in. See `docs/superpowers/specs/2026-12-28-dogs-design.md`.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};

use super::{Hint, Kind, Place};
use crate::dog_spots;
use crate::known::area;
use crate::rng::Rng;
use crate::settings::{self, NewGame};
use zootr_ids::areas;
use zootr_ids::dogs::Dog;

/// The stream the dogs are mixed with the items from.
const MIX: u64 = u64::from_le_bytes(*b"doghints");

/// The dogs a hunt asks for, as the stones know them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hunted {
    /// Each dog's area, when a stone may tell it.
    pub told: BTreeMap<Dog, String>,
    /// The areas a dog is in: Link needs something in each.
    pub areas: BTreeSet<String>,
}

/// The dogs of `new_game`'s hunt. None without one. Left in the Market or
/// moved within it, they need no telling.
pub fn hunted(new_game: &NewGame) -> Result<Hunted> {
    if !new_game.dog_hunt {
        return Ok(Hunted::default());
    }
    if new_game.dogs != settings::Dogs::Anywhere {
        let areas = [area::MARKET.to_string()].into();
        let told = BTreeMap::new();
        return Ok(Hunted { told, areas });
    }
    let told = (dog_spots::drawn(new_game).into_iter())
        .map(|(dog, spot)| {
            let area = areas::on_the_pause_map_by_name(&spot.area);
            let area = area.with_context(|| format!("no area is called {}", spot.area))?;
            Ok((dog, area.to_owned()))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let areas = told.values().cloned().collect();
    Ok(Hunted { told, areas })
}

impl Hunted {
    /// The hints of the dogs that get a stone when `items` item hints and
    /// theirs are drawn alike for `room` stones.
    pub(super) fn drawn(&self, items: usize, room: usize, seed: u64) -> Vec<Hint> {
        let dogs = self.told.iter().map(Some);
        let mut mix: Vec<_> = dogs.chain((0..items).map(|_| None)).collect();
        Rng::new(seed ^ MIX).shuffle(&mut mix);
        let told = mix.into_iter().take(room).flatten();
        told.map(|(&dog, area)| hint(dog, area.clone())).collect()
    }
}

/// The hint that `dog` is in `area`.
pub fn hint(dog: Dog, area: String) -> Hint {
    Hint {
        kind: Kind::Dog,
        place: Place::Dog { dog, area },
        item: None,
        hash: None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::messages;
    use roead::sarc::Sarc;

    use super::*;
    use crate::progressive::Lines;

    #[test]
    fn stones_tell_the_dogs_of_a_hunt_that_can_be_anywhere() {
        let hunt = |dog_hunt, dogs| {
            let game = NewGame {
                dog_hunt,
                dogs,
                seed: 7,
                ..NewGame::default()
            };
            hunted(&game).unwrap()
        };
        let out = hunt(true, settings::Dogs::Anywhere);
        assert_eq!(out.told.len(), Dog::ALL.len());
        for dogs in [settings::Dogs::Vanilla, settings::Dogs::Market] {
            let near = hunt(true, dogs);
            assert!(near.told.is_empty(), "{dogs:?}");
            assert_eq!(near.areas, [area::MARKET.to_string()].into());
        }
        assert_eq!(hunt(false, settings::Dogs::Anywhere), Hunted::default());
    }

    #[test]
    fn a_stone_says_where_a_dog_is_in_every_language() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let hints = [hint(Dog::Richard, "LakeHylia".into())];
        for rel in crate::text::archives(&romfs).unwrap() {
            let was = romfs.read(&rel).unwrap();
            let lines = Lines::default();
            let data = super::super::language(&was, &rel, &hints, &HashMap::new(), lines).unwrap();
            let sarc = Sarc::new(&data).unwrap();
            let read = |path: &str| messages(sarc.get_data(path).unwrap()).unwrap();
            let says = read(&format!("{}.msbt", super::super::FILE));
            let lake = &read(crate::names::AREAS)["LakeHylia"];
            let line = match crate::text::is_english(&rel) {
                true => "They say that Lake Hylia\nhides Richard.".to_owned(),
                false => format!("{lake}:\nRichard"),
            };
            assert!(super::super::stones(&says).iter().all(|s| says[*s] == line));
        }
    }

    /// Every area a spot is in has a word on the pause map.
    #[test]
    fn a_dog_is_told_wherever_it_can_be() {
        for spot in dog_spots::all() {
            let area = areas::on_the_pause_map_by_name(&spot.area).unwrap();
            assert_eq!(areas::on_the_pause_map(area).unwrap(), spot.area);
        }
    }
}
