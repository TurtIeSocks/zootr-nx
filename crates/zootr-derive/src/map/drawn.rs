//! The whole map a dump holds, read once: its areas, floors, doors, links,
//! rooms, and what says where Link is on them.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::sketch::{self, RoomFloor};
use super::with_plans;
use zootr_logic::area_volumes::Regions;
use zootr_seed::map::art::{self, Area, DungeonFloors};
use zootr_seed::map::links::{self, Link};
use zootr_seed::map::pins::{self, Floors, FrontDoor};
// The seed's, not this crate's module of the same name.
use zootr_seed::map::rooms::{self, Rooms};

/// What a dump gives the map.
#[derive(Serialize, Deserialize)]
pub struct Drawn {
    pub areas: Vec<Area>,
    /// Each dungeon's floors that have pictures, by its picture name.
    pub floors: DungeonFloors,
    pub doors: Vec<FrontDoor>,
    /// The ways from each map into another.
    pub links: Vec<Link>,
    /// Each dungeon map's floors by height, for pins and where Link is.
    pub heights: HashMap<String, Floors>,
    /// The areas of each map holding several, for where Link is.
    pub regions: HashMap<String, Regions>,
    /// Each room plan's floor, for where Link is.
    pub rooms: Vec<RoomFloor>,
    /// Each dungeon's rooms as the game's map draws them, by its picture
    /// name, then floor.
    pub game_rooms: Rooms,
}

impl Drawn {
    /// Reads the map of the dump at `game`, whose pictures
    /// ([`with_plans::baked`]) are in the folder `pictures`.
    pub fn read(romfs: &Romfs, game: &Path, pictures: &Path) -> Result<Self> {
        let (areas, floors) = pictured(romfs, game, pictures)?;
        let heights = with_plans::floors(romfs, game)?;
        let regions = Regions::all(romfs)?;
        let links = links::links(romfs, &heights, &regions)?;
        let rooms = sketch::room_floors(romfs, game)?;
        let game_rooms = rooms::rooms(romfs, game, &areas, &floors)?;
        Ok(Self {
            game_rooms,
            areas,
            floors,
            doors: pins::doors(&links),
            links,
            heights,
            regions: (regions.into_iter())
                .map(|(map, r)| (map.to_string(), r))
                .collect(),
            rooms,
        })
    }
}

/// The pause map's areas, then those we sketch.
pub fn areas(romfs: &Romfs, game: &Path) -> Result<Vec<Area>> {
    let mut areas = art::areas(romfs, game)?;
    areas.extend(sketch::areas(romfs, game)?);
    Ok(areas)
}

/// [`areas`] with the pictures in the folder `pictures`, and each
/// dungeon's floors that have one ([`art::drawn_floors`]).
pub fn pictured(romfs: &Romfs, game: &Path, pictures: &Path) -> Result<(Vec<Area>, DungeonFloors)> {
    let names = art::names(pictures)?;
    let mut areas = areas(romfs, game)?;
    let floors = art::drawn_floors(&mut areas, &names);
    Ok((areas, floors))
}
