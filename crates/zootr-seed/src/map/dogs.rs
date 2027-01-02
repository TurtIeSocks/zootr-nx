//! Where a seed's dogs stand on the map.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use zootr_ids::dogs::{Dog, RICHARDS_PLACES};

use super::art::Area;
use super::pins::{Floors, HintPin, standing_in};
use super::{grottos, past};
use crate::dog_list::listed;
use crate::dog_spots;
use crate::generate::Report;
use crate::known::{MapName, area, map};
use crate::placed::{area_of, poses_in};
use crate::world::plain_map;

/// Each dog of a seed that lists them, by its name, once in each map it
/// stands in. One the seed leaves alone is where the game puts it in the
/// Market: Richard at the first of his places there.
pub fn pins(
    romfs: &Romfs,
    floors: &HashMap<String, Floors>,
    areas: &[Area],
    report: &Report,
) -> Result<Vec<HintPin>> {
    if !listed(report) {
        return Ok(vec![]);
    }
    let market = poses_in(romfs, area::MARKET)?;
    let market = (market.get(map::MARKET_CHILD)).context("the Market places nothing")?;
    let mut out: Vec<HintPin> = Vec::new();
    for &dog in Dog::ALL {
        let stands: Vec<(MapName, [f32; 3])> = match report.dogs.get(&dog) {
            Some(spot) => (spot.stands.iter())
                .map(|s| Ok((dog_spots::place(s)?.0, s.at)))
                .collect::<Result<_>>()?,
            None => {
                let placed = dog.stray().map_or(RICHARDS_PLACES[0], |s| s.placed);
                let pose = market.get(&placed.hash());
                let pose = pose.with_context(|| format!("{dog} isn't in the Market"))?;
                vec![(*map::MARKET_CHILD, pose.at)]
            }
        };
        for (map, at) in stands {
            let map = MapName::of(plain_map(&map));
            let area = area_of(romfs, &map)?;
            if !(out.iter()).any(|p| p.name == dog.name() && p.map == map) {
                let pin = pin(dog, map, at, floors, areas)?;
                let stands_in = standing_in(romfs, map.get(), at, pin.room.as_deref())?;
                out.push(HintPin {
                    area: area.to_string(),
                    stands_in,
                    ..pin
                });
            }
        }
    }
    Ok(out)
}

fn pin(
    dog: Dog,
    map: MapName,
    at: [f32; 3],
    floors: &HashMap<String, Floors>,
    areas: &[Area],
) -> Result<HintPin> {
    let room = grottos::grottos()?.under(&map, at);
    let room = match room {
        None if !drawn(areas, &map, at) => past::nearest(&map, at)?,
        room => room,
    };
    let on = room.as_deref().unwrap_or(map.get());
    Ok(HintPin {
        name: dog.name(),
        map: map.to_string(),
        area: String::new(),
        at,
        floor: floors.get(on).map(|f| f.at(at[1])),
        room,
        stands_in: None,
    })
}

/// Whether a picture of `map` itself, not of a room off it, reaches `at`.
fn drawn(areas: &[Area], map: &MapName, at: [f32; 3]) -> bool {
    let here = |a: &&Area| a.host.is_none() && a.maps.iter().flatten().any(|m| map == m);
    (areas.iter().filter(here)).any(|a| {
        a.dungeon
            || a.frame.is_some_and(|[left, top, width, depth]| {
                (left..=left + width).contains(&at[0]) && (top..=top + depth).contains(&at[2])
            })
    })
}
