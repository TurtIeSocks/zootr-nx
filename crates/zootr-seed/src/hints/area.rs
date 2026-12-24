//! The pause-map areas a stone speaks of: the area the game's own
//! `LocationArea` volumes name at a check's position, or a stone's, not
//! its Banc folder. Lake Hylia and Lon Lon Ranch stand apart from Hyrule
//! Field, and the Temple of Time from the Market.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::area_volumes::Regions;
use crate::generate::Spot;
use crate::known::{MapName, actor, area::DREAM_WORLD};
use crate::per_dump::PerDump;

/// The pause-map areas of each stone in `names`, the stones' order: where
/// it stands in each map placing it. None for a stone no map places.
pub fn of_stones(romfs: &Romfs, names: &[String]) -> Result<Vec<BTreeSet<String>>> {
    let placed = stone_areas(romfs)?;
    Ok((names.iter())
        .map(|name| placed.get(name).cloned().unwrap_or_default())
        .collect())
}

/// Each placed stone's areas, by its name. Read once a dump.
fn stone_areas(romfs: &Romfs) -> Result<Arc<HashMap<String, BTreeSet<String>>>> {
    static KEPT: PerDump<Arc<HashMap<String, BTreeSet<String>>>> = PerDump::new();
    KEPT.get(romfs, || {
        let regions = every(romfs)?;
        let mut out: HashMap<String, BTreeSet<String>> = HashMap::new();
        for pin in crate::map::pins::stones(romfs, &HashMap::new())? {
            let at = stands(pin.room.as_deref(), pin.at);
            let area = area_at(&regions, &MapName::of(&pin.map), at, &pin.area);
            out.entry(pin.name).or_default().insert(area);
        }
        Ok(Arc::new(out))
    })
}

/// The pause-map area of each of `spots`, by hash: the area the game's
/// volumes name at the spot's place on its map ([`Regions::at`]), else the
/// map's widest, else the Banc folder. A spot no map places keeps its folder,
/// and so does one in the Dream World, which pins at the beds leading there.
pub fn of_spots(romfs: &Romfs, spots: &[Spot]) -> Result<HashMap<u64, String>> {
    let regions = every(romfs)?;
    let folders: HashMap<u64, &str> = spots.iter().map(|s| (s.hash, s.area.as_str())).collect();
    let mut out: HashMap<u64, String> = HashMap::new();
    for pin in crate::map::pins::pins_on(romfs, &HashMap::new(), spots)? {
        let folder = folders.get(&pin.hash).copied().unwrap_or_default();
        let at = stands(pin.room.as_deref(), pin.at);
        let area = area_at(&regions, &MapName::of(&pin.map), at, folder);
        for hash in std::iter::once(pin.hash).chain(pin.also) {
            out.entry(hash).or_insert_with(|| area.clone());
        }
    }
    for s in spots {
        let area = out.entry(s.hash).or_insert_with(|| s.area.clone());
        if *DREAM_WORLD == *s.area {
            area.clone_from(&s.area);
        }
    }
    Ok(out)
}

/// The Banc folder pause-map area `area`'s checks are placed in, which the
/// Checks tab lists them under: the area itself, but for the three that
/// share another's maps.
pub fn folder(area: &str) -> &str {
    match area {
        "LakeHylia" | "LonLonRanch" => "HyruleField",
        "TimeTemple" => "Market",
        own => own,
    }
}

/// Where each arrival point stands, by its map and its name.
type Points = Arc<HashMap<(MapName, String), [f32; 3]>>;

/// The pause-map area each arrival point stands in.
#[derive(Clone)]
pub struct Arrivals {
    regions: Arc<HashMap<MapName, Regions>>,
    at: Points,
}

impl Arrivals {
    /// Every map's arrival points, read once per dump.
    pub fn read(romfs: &Romfs) -> Result<Self> {
        static POINTS: PerDump<Points> = PerDump::new();
        let at = POINTS.get(romfs, || {
            let placed = crate::placed::placed_by_map(romfs, |_| true)?;
            let points = placed.into_iter().flat_map(|(map, placed)| {
                (placed.into_iter())
                    .filter(|p| p.name == **actor::START_POS)
                    .filter_map(move |p| Some(((map, p.label?), p.pose.at)))
            });
            Ok(Arc::new(points.collect()))
        })?;
        Ok(Self {
            regions: every(romfs)?,
            at,
        })
    }

    /// The area of arrival point `spot` on `map`, or the map's widest for a
    /// spot no file places.
    pub fn area(&self, (map, spot): (MapName, &str)) -> String {
        let folder = crate::entrances::folder(&map);
        match self.at.get(&(map, spot.to_owned())) {
            Some(&at) => area_at(&self.regions, &map, at, folder),
            None => (self.regions.get(&map).and_then(Regions::main))
                .unwrap_or(folder)
                .to_owned(),
        }
    }

    /// Whether a file places `spot` on `map`.
    pub fn placed(&self, (map, spot): (MapName, &str)) -> bool {
        (self.at).contains_key(&(map, spot.to_owned()))
    }
}

/// Where something stands for the area it's in: a room plan's checks and
/// stones count at its badge, as the map draws it: a grotto's under the
/// surface at its mouth, a room's past its picture's edge where the walk
/// out of it comes onto the picture.
fn stands(room: Option<&str>, at: [f32; 3]) -> [f32; 3] {
    use crate::map::past;
    let door = room.and_then(|id| {
        let grottos = crate::map::grottos::grottos().ok()?;
        let mouth = (grottos.pins.iter().find(|g| g.id == id)).map(|g| g.at);
        mouth.or_else(|| {
            (past::past().ok()?.iter())
                .find(|p| past::room_id(&p.map, p.room) == id)
                .map(|p| p.at)
        })
    });
    door.unwrap_or(at)
}

/// The area at `at` on `map`, or `folder` for a map with no area volume.
fn area_at(
    regions: &HashMap<MapName, Regions>,
    map: &MapName,
    at: [f32; 3],
    folder: &str,
) -> String {
    (regions.get(map))
        .and_then(|r| r.at(at).or_else(|| r.main()))
        .unwrap_or(folder)
        .to_owned()
}

/// Every map's areas, single-area maps too, read once per dump.
fn every(romfs: &Romfs) -> Result<Arc<HashMap<MapName, Regions>>> {
    static EVERY: PerDump<Arc<HashMap<MapName, Regions>>> = PerDump::new();
    EVERY.get(romfs, || Ok(Arc::new(Regions::every(romfs)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_s_folder_holds_most_of_its_checks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spots = crate::map::pins::every_check(&romfs).unwrap();
        let areas = of_spots(&romfs, &spots).unwrap();
        let mut held: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
        for s in &spots {
            let folders = held.entry(&areas[&s.hash]).or_default();
            *folders.entry(&s.area).or_default() += 1;
        }
        assert!(held.contains_key("LakeHylia"), "{held:?}");
        for (area, folders) in held {
            let most = folders.iter().max_by_key(|(_, n)| **n).unwrap().0;
            assert_eq!(folder(area), *most, "{area}: {folders:?}");
        }
    }

    /// The map has no picture of the Dream World, so its chests pin at the
    /// beds that lead there, the first in the Market.
    #[test]
    fn a_dream_world_chest_is_in_the_dream_world() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spots: Vec<Spot> = (crate::check_names::all().iter())
            .filter(|(_, name)| name.starts_with("Dream World"))
            .map(|(hash, _)| Spot {
                hash: *hash,
                area: DREAM_WORLD.to_string(),
                ..Spot::default()
            })
            .collect();
        assert_eq!(spots.len(), 10);
        let areas = of_spots(&romfs, &spots).unwrap();
        for area in areas.values() {
            assert_eq!(*DREAM_WORLD, **area);
        }
    }

    #[test]
    fn a_check_s_area_is_the_pause_map_s() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spots = crate::map::pins::every_check(&romfs).unwrap();
        let areas = of_spots(&romfs, &spots).unwrap();
        let named = |s: &Spot, prefix: &str| {
            crate::check_names::of(s.hash).is_some_and(|n| n.starts_with(prefix))
        };
        let lake: Vec<&Spot> = spots.iter().filter(|s| named(s, "LH ")).collect();
        let ranch: Vec<&Spot> = spots.iter().filter(|s| named(s, "LLR ")).collect();
        assert!(
            lake.len() > 10 && ranch.len() > 5,
            "{} {}",
            lake.len(),
            ranch.len()
        );
        // The folder holds all three, and the pause map tells them apart.
        assert!(lake.iter().chain(&ranch).all(|s| s.area == "HyruleField"));
        assert!(lake.iter().all(|s| areas[&s.hash] == "LakeHylia"));
        assert!(ranch.iter().all(|s| areas[&s.hash] == "LonLonRanch"));
        let field = spots.iter().filter(|s| named(s, "HF "));
        assert!(field.clone().count() > 10);
        assert!(
            field
                .filter(|s| s.area == "HyruleField")
                .all(|s| areas[&s.hash] != "LakeHylia")
        );
        // Every check has an area, and the game's text names each one.
        let names = crate::names::Names::load(&romfs, []).unwrap();
        for s in &spots {
            let area = areas
                .get(&s.hash)
                .unwrap_or_else(|| panic!("{s:?} has no area"));
            assert!(names.knows_area(area), "{area} has no text name");
        }
    }
}
