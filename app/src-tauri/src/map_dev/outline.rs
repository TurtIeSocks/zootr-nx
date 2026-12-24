//! Saving a zone's outline (hand-owned places spec, C4): where the map's
//! data puts each check, switch and exit, for the writer to sort.

use std::collections::HashMap;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_game::known::MapName;
use zootr_game::world::placed_exits;
use zootr_logic::rules::rooms::draw::{self, Outline, Stands, Thing};
use zootr_logic::rules::rooms::spot;
use zootr_services::config::Config;

use super::checkout;
use crate::map::Maps;
use crate::{Res, blocking};

/// What saving an outline moved.
#[derive(Serialize, Type)]
pub(crate) struct DevSorted {
    /// How many entries joined the zone.
    joined: u32,
    /// How many of the zone's went back to the room.
    left: u32,
    /// The entries with no position, left where they were.
    unplaced: Vec<String>,
}

/// Outlines zone `zone` of the room at `leaf` in `map` with `points` on
/// floor `floor`, then sorts the room's entries by where they stand: a
/// check by its pin, a switch by its spot, an exit by where Link lands
/// beside it, else its trigger.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_outline_zone(
    app: AppHandle,
    map: String,
    leaf: String,
    zone: String,
    points: Vec<[f32; 2]>,
    floor: String,
) -> Res<DevSorted> {
    blocking(move || {
        let maps = app.state::<Maps>();
        let floors = maps.heights(&app, &map)?;
        let pins = maps.plando(&app)?;
        let romfs = Config::load()?.romfs()?;
        let lands = zootr_live::dev::spots(&romfs, &MapName::of(&map))?;
        let exits: HashMap<u32, [f32; 3]> = (placed_exits(&romfs)?.into_iter())
            .filter(|(e, _)| e.from == map)
            .map(|(e, at)| {
                let landed = e.name.as_ref().and_then(|n| lands.get(n));
                (spot(&e.to, &e.to_start), landed.copied().unwrap_or(at))
            })
            .collect();
        let standing = |at: [f32; 3]| Stands {
            at: [at[0], at[2]],
            floor: floors.as_ref().map(|f| f.at(at[1])),
        };
        let stands = |t: Thing| match t {
            Thing::Check(h) => (pins.pins.iter())
                .find(|p| p.map == map && (p.hash == h || p.also.contains(&h)))
                .map(|p| Stands {
                    at: [p.at[0], p.at[2]],
                    floor: p.floor.clone(),
                }),
            Thing::Switch(_, at) => at.map(standing),
            Thing::Exit(h) => exits.get(&h).copied().map(standing),
        };
        let outline = Outline {
            ground: floors.as_ref().and_then(|f| f.ground(&floor)),
            points,
            floor,
        };
        let sorted = draw::outline_zone(&checkout()?, &leaf, zone.parse()?, &outline, stands)?;
        Ok(DevSorted {
            joined: sorted.joined as u32,
            left: sorted.left as u32,
            unplaced: sorted.unplaced,
        })
    })
    .await
}
