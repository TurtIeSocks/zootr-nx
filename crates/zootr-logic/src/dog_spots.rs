//! Where a moved dog can stand (dogs spec, Placement): dry, flat floor
//! clear of doors, hazards and other objects, in a part of the logic that
//! is beyond doubt. `zootr logic derive --dog-spots` finds them in
//! `zootr-derive`, which holds the navmesh, and writes [`FILE`]. A seed
//! draws from it.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Context, Result};
use oot_api::Check;
use ounce_formats::murmur3;
use serde::Deserialize;
use zootr_game::rng::Rng;
use zootr_ids::dogs::{Dog, Spot, Spots, Stand};

use crate::dungeon::Dungeon;
use crate::known::MapName;
use crate::logic::RoomPlaces;
use crate::rules::rooms::{Key, read_room_part, room_part};
use crate::rules::{Ctx, Need};
use crate::settings::{Dogs, NewGame};
use crate::vocab::{self, place_word};

/// Where derive writes the spots: this checkout's copy.
pub const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/dog_spots.derived.toml");
const TEXT: &str = include_str!("dog_spots.derived.toml");

/// The spots built in.
static SPOTS: LazyLock<Vec<Spot>> =
    LazyLock::new(|| read(TEXT).expect("dog_spots.derived.toml reads"));

/// Every spot a dog can be moved to.
pub fn all() -> &'static [Spot] {
    &SPOTS
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    spot: Vec<Spot>,
}

fn read(text: &str) -> Result<Vec<Spot>> {
    Ok(toml::from_str::<File>(text)?.spot)
}

/// The spots of `spots` as the file a seed draws from.
pub fn file(spots: &[Spot]) -> String {
    let head = "# Written by `zootr logic derive --dog-spots`: never edited by hand.\n";
    let each = spots.iter().map(|s| format!("\n{}", text(s)));
    std::iter::once(head.to_owned()).chain(each).collect()
}

/// One spot as [`file`] writes it.
fn text(spot: &Spot) -> String {
    let stands: String = (spot.stands.iter())
        .map(|Stand { map, part, at }| {
            let [x, y, z] = at;
            format!(
                "    {{ map = \"{map}\", part = \"{part}\", at = [{x:.2}, {y:.2}, {z:.2}] }},\n"
            )
        })
        .collect();
    let street = if spot.street { "street = true\n" } else { "" };
    format!(
        "[[spot]]\narea = \"{}\"\nloops = {:.1}\n{street}stands = [\n{stands}]\n",
        spot.area, spot.loops
    )
}

/// A dog standing at `at` on `map`, in the room and part `(room, part)`.
pub fn stand(map: &MapName, (room, part): (u32, Key), at: [f32; 3]) -> Stand {
    Stand {
        map: place_word(map).to_owned(),
        part: room_part(room, part),
        at,
    }
}

/// The map `stand` is on, and the room and part.
pub fn place(stand: &Stand) -> Result<(MapName, (u32, Key))> {
    let part = read_room_part(&stand.part);
    let part = part.with_context(|| format!("`{}` is no room and part", stand.part))?;
    Ok((MapName::of(&vocab::node(&stand.map)?), part))
}

/// The logic places `stand` is at: its part's, at each level its map's water
/// has.
pub fn nodes(rooms: &RoomPlaces, stand: &Stand) -> Result<Vec<String>> {
    let (map, part) = place(stand)?;
    let levels = rooms.levels(&map).into_iter();
    Ok(levels.map(|l| rooms.node_at(&map, part, l)).collect())
}

fn in_dungeon(spot: &Spot) -> bool {
    let dungeon = |s| place(s).is_ok_and(|(map, _)| Dungeon::from_name(&map).is_some());
    spot.stands.iter().any(dungeon)
}

/// Where each dog of `new_game` is: what its report keeps, or drawn from the
/// seed. Doors play no part, so logic can lead them elsewhere without
/// moving a dog.
pub fn drawn(new_game: &NewGame) -> Spots {
    if new_game.dogs == Dogs::Vanilla || !new_game.kept_dogs.is_empty() {
        return new_game.kept_dogs.clone();
    }
    let open = |s: &&Spot| match new_game.dogs {
        Dogs::Market => s.street,
        _ => new_game.dogs_in_dungeons() || !in_dungeon(s),
    };
    draw(SPOTS.iter().filter(open), new_game.seed)
}

/// What rules name a found dog by, as they do a room's flag.
pub fn found(dog: Dog) -> String {
    format!("#{:08x}", murmur3(dog.found()))
}

/// What `check` needs from a dog: Richard, moved anywhere, comes home once
/// Link has found him.
pub fn check_need(ctx: &Ctx, check: u64) -> Option<Need> {
    let roams = ctx.dogs.contains_key(&Dog::Richard) && check == Check::MarketLostDog.hash();
    roams.then(|| Need::Flag(found(Dog::Richard)))
}

/// [`drawn`] for logic, which asks for a dog only once it can be anywhere:
/// in the Market, the check's own place is the dogs' too.
pub fn roaming(new_game: &NewGame) -> Spots {
    match new_game.dogs {
        Dogs::Anywhere => drawn(new_game),
        Dogs::Vanilla | Dogs::Market => Spots::new(),
    }
}

/// Gives each dog one of `spots`: first an area, any as likely as another, so
/// a big one doesn't fill up with dogs, then a spot there.
fn draw<'a>(spots: impl Iterator<Item = &'a Spot>, seed: u64) -> Spots {
    let mut areas: BTreeMap<&str, Vec<&Spot>> = BTreeMap::new();
    for spot in spots {
        areas.entry(&spot.area).or_default().push(spot);
    }
    let mut rng = Rng::named(seed, "dogs");
    let one = |&dog: &Dog| {
        let open: Vec<&str> = areas.keys().copied().collect();
        if open.is_empty() {
            return None;
        }
        let area = *rng.pick(&open);
        let left = areas.get_mut(area)?;
        let spot = left.swap_remove(rng.below(left.len() as u64) as usize);
        if left.is_empty() {
            areas.remove(area);
        }
        Some((dog, spot.clone()))
    };
    Dog::ALL.iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// `n` spots in each of `areas`.
    fn made(areas: &[&str], n: usize) -> Vec<Spot> {
        let spot = |area: &str, i: usize| Spot {
            area: area.into(),
            loops: 0.8,
            street: false,
            stands: vec![Stand {
                map: "market-child".into(),
                part: "0b".into(),
                at: [i as f32, 0.0, 1.5],
            }],
        };
        let each = |a: &&str| (0..n).map(|i| spot(a, i)).collect::<Vec<_>>();
        areas.iter().flat_map(each).collect()
    }

    #[test]
    fn a_seed_draws_each_dog_a_spot_of_its_own() {
        let spots = made(&["a", "b"], 6);
        let one = draw(spots.iter(), 7);
        assert_eq!(one.len(), Dog::ALL.len());
        let taken: BTreeSet<String> = one.values().map(text).collect();
        assert_eq!(taken.len(), Dog::ALL.len());
        assert_eq!(one, draw(spots.iter(), 7));
        assert_ne!(one, draw(spots.iter(), 8));
    }

    #[test]
    fn a_big_area_draws_no_more_dogs_than_a_small_one() {
        let spots = [made(&["big"], 500), made(&["small"], 12)].concat();
        let big = |seed| {
            let drawn = draw(spots.iter(), seed);
            drawn.values().filter(|s| s.area == "big").count()
        };
        let share = (0..200).map(big).sum::<usize>() as f32 / (200 * Dog::ALL.len()) as f32;
        assert!((0.45..0.55).contains(&share), "{share}");
    }

    #[test]
    fn a_written_spot_reads_back() {
        let mut spots = made(&["market"], 2);
        spots[0].street = true;
        assert_eq!(read(&file(&spots)).unwrap(), spots);
    }

    /// The seed `7` of `dogs`, with the dungeons open or not.
    fn game(dogs: Dogs, dungeons: bool) -> NewGame {
        let mut game = NewGame {
            dogs,
            seed: 7,
            ..NewGame::default()
        };
        if dungeons {
            game.on = crate::settings::Words::of([crate::settings::Setting::DogsInDungeons]);
        }
        game
    }

    #[test]
    fn each_choice_draws_from_its_own_spots() {
        assert!(drawn(&game(Dogs::Vanilla, true)).is_empty());
        let streets = drawn(&game(Dogs::Market, false));
        assert_eq!(streets.len(), Dog::ALL.len());
        assert!(streets.values().all(|s| s.street));
        let out = drawn(&game(Dogs::Anywhere, false));
        assert_eq!(out.len(), Dog::ALL.len());
        assert!(!out.values().any(in_dungeon));
        let dungeons = |seed| {
            let game = NewGame {
                seed,
                ..game(Dogs::Anywhere, true)
            };
            drawn(&game).values().any(in_dungeon)
        };
        assert!((0..20).any(dungeons));
    }

    #[test]
    fn a_report_keeps_its_dogs_where_they_were() {
        let kept = draw(made(&["a"], 12).iter(), 1);
        let new_game = NewGame {
            kept_dogs: kept.clone(),
            ..game(Dogs::Anywhere, false)
        };
        assert_eq!(drawn(&new_game), kept);
    }

    /// Every spot names a map and a part, and a dog in it is out for each age
    /// its map is.
    #[test]
    fn every_spot_built_in_is_in_a_place() {
        for spot in SPOTS.iter() {
            assert!(!spot.stands.is_empty(), "{}", spot.area);
            for s in &spot.stands {
                place(s).unwrap();
            }
        }
    }
}
