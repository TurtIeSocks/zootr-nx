//! The game's pause-map pictures and the camera each was taken with.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, Romfs, Texture};
use serde::{Deserialize, Serialize};

use crate::game::dump_file;
use crate::standins::float;

/// Where the map pictures live in the dump.
pub const FOLDER: &str = "UI/CustomTex/Map/";
/// The table of cameras the pause maps were captured with, one per map
/// menu entry, in the menu's order.
const CAPTURES: &str = "MapCaptureInfo.game__MapCaptureInfo.";
/// The pause map's menu: each area, its two maps and its pictures.
const MENU: &str = "MapMenuInfo.game__ui__MapMenuInfo.";
/// The archive holding the world map picture, and its name.
const WORLD_ARCHIVE: &str = "UI/Layout2Archive/Common";
pub const WORLD: &str = "MapTexWorldAll_00";
/// The pause map's shadow for its arrow marking Link, in the world map's
/// archive: a mask, opaque, its darkness in the red channel. The app draws
/// the arrow itself, in a colour the player picks.
const LINK_SHADOW: &str = "MapIconPlayerSh_00";
/// What the bake writes the shadow as.
const LINK_SHADOW_FILE: &str = "link_shadow";
/// Minimap pictures: not used.
const MINI: &str = "Mini_";
/// A dungeon floor's room mask, which the map doesn't draw (and whose
/// R8G8 format isn't decoded).
const ALPHA: &str = "_Alpha";
/// What marks a cache folder whose pictures are all written. A new name
/// each time the bake writes more, so an older folder bakes again.
const DONE: &str = "done.5";

/// A pause map's top-down camera: what it looks at on the ground and how
/// much of the world its picture spans top to bottom, in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capture {
    pub at: [f32; 2],
    pub height: f32,
}

/// Every capture camera, by its place in the table. An entry with no
/// camera is `None`.
pub fn captures(romfs: &Romfs, game: &Path) -> Result<Vec<Option<Capture>>> {
    let data = dump_file(romfs, game, CAPTURES)?.context("no map capture table")?;
    let doc = BymlDoc::parse(&data)?;
    let list = doc.root.as_map()?.get("MapCaptureParamArray");
    let list = list.context("no capture list")?.as_array()?;
    Ok(list.iter().map(capture).collect())
}

fn capture(entry: &Byml) -> Option<Capture> {
    let entry = entry.as_map().ok()?;
    let pos = entry.get("CameraPos")?.as_map().ok()?;
    let axis = |k: &str| pos.get(k).and_then(float);
    Some(Capture {
        at: [axis("X")?, axis("Z")?],
        height: entry.get("Height").and_then(float)?,
    })
}

/// The map picture named `name` (`<Area>_Child_00`, `<Dungeon>_1F_Main`),
/// or `None` when the dump has none.
pub fn picture(romfs: &Romfs, game: &Path, name: &str) -> Result<Option<Texture>> {
    let Some(data) = dump_file(romfs, game, &format!("/{name}.bntx"))? else {
        return Ok(None);
    };
    let mut all = ounce_formats::textures_named(&data, |n| n == name)?;
    Ok(all.pop())
}

impl Capture {
    /// The ground its picture spans, `[left, top, width, depth]` in m, x
    /// to the right and z down. `height` spans the picture's long side
    /// (settled by `zootr probe map-fit`: every picture fits that way).
    pub fn frame(self, width: usize, height: usize) -> [f32; 4] {
        let depth = self.height * height as f32 / width as f32;
        [
            self.at[0] - self.height / 2.0,
            self.at[1] - depth / 2.0,
            self.height,
            depth,
        ]
    }
}

/// How an area's pause map draws one of its maps: for which age, in what
/// picture, over what ground.
pub struct Pictured {
    /// `[left, top, width, depth]` in m, as [`Area::frame`].
    pub frame: [f32; 4],
    pub picture: Texture,
}

/// How opaque a picture is where it draws ground, of 255. The glow round
/// the drawn ground is fainter.
const DRAWN: u8 = 128;

impl Pictured {
    /// Whether the picture draws ground at `x`, `z`.
    pub fn draws(&self, x: f32, z: f32) -> bool {
        self.pixel(x, z)
            .is_some_and(|i| self.picture.rgba[i * 4 + 3] >= DRAWN)
    }

    /// Whether `x`, `z` lies within the picture's frame, drawn or not.
    pub fn frames(&self, x: f32, z: f32) -> bool {
        self.pixel(x, z).is_some()
    }

    fn pixel(&self, x: f32, z: f32) -> Option<usize> {
        let [u, v] = super::fit::uv(self.frame, x, z);
        let (w, h) = (self.picture.width, self.picture.height);
        let (px, pz) = (u * w as f32, v * h as f32);
        let inside = (0.0..w as f32).contains(&px) && (0.0..h as f32).contains(&pz);
        inside.then(|| pz as usize * w + px as usize)
    }
}

/// How `map`'s area draws it on the pause map, or `None` when no area
/// does or its area has no camera or picture.
pub fn pictured(romfs: &Romfs, game: &Path, map: &str) -> Result<Option<Pictured>> {
    let map = drawn(map);
    let found = (areas(romfs, game)?.into_iter()).find_map(|a| {
        (0..2)
            .find(|&i| a.maps[i].as_deref() == Some(map))
            .map(|i| (i, a))
    });
    let Some((age, area)) = found else {
        return Ok(None);
    };
    let (Some(frame), Some(picture)) = (area.frame, picture(romfs, game, &area.pictures[age])?)
    else {
        return Ok(None);
    };
    Ok(Some(Pictured { frame, picture }))
}

/// Whether the pause map's menu shows `map` as an area's child map and as
/// no area's adult one, as Hyrule Castle's, whose name says no age.
pub fn child_only(romfs: &Romfs, game: &Path, map: &str) -> Result<bool> {
    let data = dump_file(romfs, game, MENU)?.context("no map menu")?;
    let doc = BymlDoc::parse(&data)?;
    let list = doc.root.as_map()?.get("MapMenuParamArray");
    let list = list.context("no map menu list")?.as_array()?;
    let mut ages = [false; 2];
    for e in list {
        let Some(names) = e.as_map().ok().and_then(|e| e.get("BancName")) else {
            continue;
        };
        for (age, name) in names.as_array()?.iter().enumerate().take(2) {
            ages[age] |= name.as_string().is_ok_and(|n| n == map);
        }
    }
    Ok(ages == [true, false])
}

/// One entry of the pause map's menu: an area or a dungeon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Area {
    /// The menu's name for it, like the Banc folder's.
    pub name: String,
    /// Its name in the game's text.
    pub label: String,
    /// Its child map and its adult map (a dungeon's are the same), `None`
    /// for an age the game has no map of it for.
    pub maps: [Option<String>; 2],
    /// Its picture for each age: an area's `_Child_00`, or for a dungeon
    /// its own name, which its floors' pictures start with.
    pub pictures: [String; 2],
    /// Where its pictures lie, `[left, top, width, depth]` in m. `None`
    /// without a camera.
    pub frame: Option<[f32; 4]>,
    /// Its spot on the world map, 0 to 1 across.
    pub world: Option<[f32; 2]>,
    /// Drawn from its navmesh: the game has no map art for it.
    pub plan: bool,
}

/// Every pause map picture is this size (a floor's gradient is half,
/// over the same ground).
const PICTURE: (usize, usize) = (2000, 1440);

/// The pause map's menu, each entry with its camera's frame.
pub fn areas(romfs: &Romfs, game: &Path) -> Result<Vec<Area>> {
    let data = dump_file(romfs, game, MENU)?.context("no map menu")?;
    let doc = BymlDoc::parse(&data)?;
    let list = doc.root.as_map()?.get("MapMenuParamArray");
    let list = list.context("no map menu list")?.as_array()?;
    let cams = captures(romfs, game)?;
    let names = crate::names::Names::load(romfs, std::iter::empty())?;
    let real: std::collections::BTreeSet<String> = (crate::checks::banc_files(romfs)?.iter())
        .map(|rel| crate::warp::map_of(rel).to_owned())
        .collect();
    let pair = |e: &ounce_formats::BymlMap, key: &str| -> Option<[String; 2]> {
        let v = e.get(key)?.as_array().ok()?;
        let s = |i: usize| v.get(i)?.as_string().ok().map(|s| s.to_string());
        Some([s(0)?, s(1)?])
    };
    let mut areas: Vec<Area> = (list.iter().enumerate())
        .filter_map(|(i, e)| {
            let e = e.as_map().ok()?;
            let name = e.get("LocationName")?.as_string().ok()?.to_string();
            let maps = pair(e, "BancName")?.map(|m| resolve(&m, &real));
            let pictures = pair(e, "TextureName")?;
            let frame = cams.get(i).copied().flatten();
            Some(Area {
                world: world_spot(&name),
                label: names.area(&name),
                frame: frame.map(|c| c.frame(PICTURE.0, PICTURE.1)),
                plan: false,
                name,
                maps,
                pictures,
            })
        })
        .collect();
    // An area listing another's picture for one age (Hyrule Castle's adult
    // Ganon's Castle) leaves that age to the area showing it for both.
    let owned: Vec<String> = (areas.iter())
        .filter(|a| a.pictures[0] == a.pictures[1])
        .map(|a| a.pictures[0].clone())
        .collect();
    for a in areas.iter_mut().filter(|a| a.pictures[0] != a.pictures[1]) {
        for age in 0..2 {
            if owned.contains(&a.pictures[age]) {
                a.maps[age] = None;
            }
        }
    }
    Ok(areas)
}

/// Menu areas the game keeps inside another area's maps, by name prefix:
/// the lake and the ranch are part of Hyrule Field.
const INSIDE: [(&str, &str); 2] = [
    ("LakeHylia_", "HyruleField_"),
    ("LonLonRanch_", "HyruleField_"),
];

/// The map a menu banc is drawn from: itself, the map holding it, or
/// `None` when neither exists.
fn resolve(banc: &str, real: &std::collections::BTreeSet<String>) -> Option<String> {
    let host = (INSIDE.iter())
        .find_map(|(from, to)| banc.strip_prefix(from).map(|rest| format!("{to}{rest}")));
    let map = host.unwrap_or_else(|| banc.to_owned());
    real.contains(&map).then_some(map)
}

/// Each menu entry's spot on the world map picture, 0 to 1 across, placed
/// by eye on its landmark. A test checks each lands on the drawn land.
const WORLD_SPOTS: [(&str, [f32; 2]); 31] = [
    ("KokiriForest", [0.760, 0.650]),
    ("KakarikoVillage", [0.610, 0.410]),
    ("LonLonRanch", [0.375, 0.530]),
    ("Market", [0.430, 0.365]),
    ("GoronCity", [0.670, 0.240]),
    ("ZoraDomain", [0.790, 0.475]),
    ("GerudoFortress", [0.200, 0.400]),
    ("LostWood", [0.600, 0.645]),
    ("SacredForestMeadow", [0.615, 0.600]),
    ("HyruleField", [0.400, 0.590]),
    ("HyruleCastle", [0.405, 0.260]),
    ("Graveyard", [0.690, 0.370]),
    ("DeathMountainTrail", [0.560, 0.260]),
    ("DeathMountainCrater", [0.630, 0.125]),
    ("ZoraRiver", [0.610, 0.515]),
    ("ZoraFountain", [0.860, 0.440]),
    ("LakeHylia", [0.380, 0.825]),
    ("GerudoValley", [0.240, 0.520]),
    ("HountedWasteland", [0.150, 0.315]),
    ("DesertColossus", [0.170, 0.220]),
    ("InsideTheDekuTree", [0.690, 0.715]),
    ("DodongoCavern", [0.545, 0.240]),
    ("InsideJabuJabuBelly", [0.870, 0.455]),
    ("ForestTemple", [0.630, 0.585]),
    ("FireTemple", [0.630, 0.105]),
    ("WaterTemple", [0.380, 0.840]),
    ("ShadowTemple", [0.700, 0.355]),
    ("SpiritTemple", [0.170, 0.205]),
    ("BottomOfTheWell", [0.620, 0.420]),
    ("IceCavern", [0.860, 0.425]),
    ("GanonCastle", [0.405, 0.245]),
];

fn world_spot(name: &str) -> Option<[f32; 2]> {
    (WORLD_SPOTS.iter()).find_map(|(n, at)| (*n == name).then_some(*at))
}

/// A dungeon floor's pictures, drawn in order: its back, its rooms, its
/// gradient. A floor lacking one kind leaves it out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Floor {
    /// The game's label: `B2`, `1F`.
    pub label: String,
    pub layers: Vec<String>,
}

/// The floors `dungeon` has pictures for in `names`, lowest first. Each
/// kind takes its first picture by name, so a floor with states or water
/// levels shows its first.
pub fn floors<'a>(dungeon: &str, names: impl IntoIterator<Item = &'a str>) -> Vec<Floor> {
    let mut by_floor: BTreeMap<i32, BTreeMap<usize, &str>> = BTreeMap::new();
    let prefix = format!("{dungeon}_");
    for name in names {
        let Some(rest) = name.strip_prefix(&prefix) else {
            continue;
        };
        let Some((label, _)) = rest.split_once('_') else {
            continue;
        };
        let (Some(level), Some(kind)) =
            (level(label), KINDS.iter().position(|k| rest.ends_with(k)))
        else {
            continue;
        };
        let layer = by_floor
            .entry(level)
            .or_default()
            .entry(kind)
            .or_insert(name);
        if name < *layer {
            *layer = name;
        }
    }
    (by_floor.into_iter())
        .map(|(level, layers)| Floor {
            label: label(level),
            layers: layers.into_values().map(str::to_owned).collect(),
        })
        .collect()
}

/// What marks a floor plan picture, beside the game's `_Main` and `_Back`.
pub const PLAN: &str = "_Plan";

/// A floor's layers, bottom to top. Not `_Grad`: a mask of the floor's
/// glows, black where it has none, which drawn over the floor hides it.
const KINDS: [&str; 3] = ["_Back", "_Main", PLAN];

/// `B2` is -2, `1F` is 1.
pub fn level(label: &str) -> Option<i32> {
    match label.strip_prefix('B') {
        Some(n) => n.parse::<i32>().ok().filter(|n| *n > 0).map(|n| -n),
        None => label.strip_suffix('F')?.parse().ok().filter(|n| *n > 0),
    }
}

/// A `MapParam` floor number as a level: 0 is 1F, -1 is B1.
pub fn level_of(floor: i32) -> i32 {
    match floor < 0 {
        true => floor,
        false => floor + 1,
    }
}

pub fn label(level: i32) -> String {
    match level < 0 {
        true => format!("B{}", -level),
        false => format!("{level}F"),
    }
}

/// Every map picture as a PNG in the dump's own cache folder, named by
/// picture, written once per dump. `plans` adds the floor plan pictures,
/// which the game has none of, before the folder counts as written.
pub fn baked(
    romfs: &Romfs,
    game: &Path,
    plans: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    let dir = crate::game::cached(game, "maps")?;
    if dir.join(DONE).exists() {
        return Ok(dir);
    }
    fs::create_dir_all(&dir)?;
    let keep = |path: &str| path.contains(FOLDER) || path.contains(WORLD_ARCHIVE);
    crate::game::unpacked_where(romfs, game, keep, |path, data, member| {
        if member && !path.ends_with(".bntx") {
            return Ok(());
        }
        let world = path.contains(WORLD_ARCHIVE);
        // A picture's name becomes a file name, so it must be a plain one.
        let wanted = |n: &str| match world {
            true => n == WORLD || n == LINK_SHADOW,
            false => !n.starts_with(MINI) && !n.ends_with(ALPHA) && nup_format::safe(n),
        };
        for mut t in ounce_formats::textures_named(data, wanted)? {
            let name = match t.name == LINK_SHADOW {
                true => {
                    shade(&mut t.rgba);
                    LINK_SHADOW_FILE
                }
                false => t.name.as_str(),
            };
            fs::write(dir.join(format!("{name}.png")), crate::sprites::png(&t)?)?;
        }
        Ok(())
    })?;
    plans(&dir)?;
    fs::write(dir.join(DONE), "")?;
    Ok(dir)
}

/// A mask's red channel as the alpha of black, so it shades what's under.
fn shade(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        *px = [0, 0, 0, px[0]];
    }
}

/// The map whose picture draws `map`. An area's alternative map (adult
/// Kakariko and Zora's Domain each have one) stands on its base map's
/// ground, so it shares that picture.
pub fn drawn(map: &str) -> &str {
    map.strip_suffix("_Alternative").unwrap_or(map)
}

/// The picture names in a baked folder.
pub fn names(dir: &Path) -> Result<Vec<String>> {
    let mut out: Vec<String> = (fs::read_dir(dir)?)
        .filter_map(|e| {
            e.ok()?
                .file_name()
                .to_str()?
                .strip_suffix(".png")
                .map(str::to_owned)
        })
        .collect();
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_labels_round_trip_and_order_lowest_first() {
        assert_eq!(level("B2"), Some(-2));
        assert_eq!(level("3F"), Some(3));
        assert_eq!(level("All"), None);
        assert_eq!(label(-1), "B1");
        let names = [
            "FakeKeep_1F_Back",
            "FakeKeep_1F_State01_Main",
            "FakeKeep_1F_State00_Main",
            "FakeKeep_B1_Main",
            "FakeKeep_All",
            "FakeKeep_1F_Grad",
        ];
        let floors = floors("FakeKeep", names);
        let got: Vec<(&str, Vec<&str>)> = (floors.iter())
            .map(|f| {
                (
                    f.label.as_str(),
                    f.layers.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("B1", vec!["FakeKeep_B1_Main"]),
                ("1F", vec!["FakeKeep_1F_Back", "FakeKeep_1F_State00_Main"]),
            ]
        );
    }

    /// The menu and the capture table share an order: every area's picture
    /// fits its map best at its own camera, but for the few that can't tell
    /// (checked by eye with `zootr probe map-fit AREA --out`): the Lost
    /// Woods is fog all over, the ruined Market and Ganon's Castle have
    /// little placed on their picture, and much of Zora's Fountain and the
    /// Colossus lies off the drawn land. Every picture clears a low floor.
    #[test]
    fn each_area_picture_fits_its_map_best_at_its_own_camera() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let cams = captures(&romfs, game).unwrap();
        let (mut checked, mut beaten) = (0, Vec::new());
        let all = areas(&romfs, game).unwrap();
        for (i, area) in all.iter().enumerate() {
            for age in 0..2 {
                let Some(map) = &area.maps[age] else { continue };
                let pic = (super::super::fit::check_picture(area, age).iter())
                    .find_map(|n| picture(&romfs, game, n).unwrap())
                    .unwrap_or_else(|| panic!("{} has no picture", area.name));
                let mask = super::super::fit::Mask::of(&pic);
                let placed = crate::warp::placements_in(&romfs, map).unwrap();
                let score = |cam: Capture| {
                    let frame = cam.frame(pic.width, pic.height);
                    let uvs: Vec<[f32; 2]> = (placed.iter())
                        .map(|p| super::super::fit::uv(frame, p.pose.at[0], p.pose.at[2]))
                        .collect();
                    mask.score(&uvs)
                };
                let own = score(cams[i].unwrap());
                assert!(own > 0.04, "{} {map}: {own:.3}", area.name);
                // An area inside another's map (the ranch in Hyrule Field)
                // is beaten by its host's camera, which frames the same map.
                let shared = |j: usize| {
                    all.get(j)
                        .is_some_and(|a| a.maps.contains(&Some(map.clone())))
                };
                let best = (cams.iter().enumerate())
                    .filter(|&(j, _)| j != i && !shared(j))
                    .map(|(j, cam)| (cam.map_or(0.0, score), j))
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((other, j)) = best.filter(|b| b.0 > own) {
                    beaten.push(format!("{map} (camera {j} {other:.3} over {own:.3})"));
                }
                checked += 1;
            }
        }
        assert!(checked > 50, "only {checked} pictures checked");
        const UNSURE: [&str; 5] = [
            "LostWood",
            "Market",
            "GanonCastle",
            "ZoraFountain",
            "DesertColossus",
        ];
        beaten.retain(|b| !UNSURE.iter().any(|u| b.starts_with(u)));
        assert!(beaten.is_empty(), "beaten by another camera: {beaten:?}");
    }

    /// Each world map spot lands on the drawn land, not the parchment
    /// border.
    #[test]
    fn each_world_spot_lands_on_the_land() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let mut world = None;
        crate::game::unpacked_where(
            &romfs,
            game,
            |p| p.contains(WORLD_ARCHIVE),
            |_, data, _| {
                if world.is_none() {
                    world = ounce_formats::textures_named(data, |n| n == WORLD)
                        .ok()
                        .and_then(|mut t| t.pop());
                }
                Ok(())
            },
        )
        .unwrap();
        let world = world.expect("no world map picture");
        // Land is inked everywhere (trees, dunes, rooftops); the parchment
        // border around it has no ink. Each spot needs ink within reach.
        let inked = |x: usize, y: usize| {
            let i = (y * world.width + x) * 4;
            let [r, g, b] = [world.rgba[i], world.rgba[i + 1], world.rgba[i + 2]].map(u32::from);
            r + g + b < 3 * 90
        };
        const REACH: usize = 48;
        for (name, [u, v]) in WORLD_SPOTS {
            let (x, y) = (
                (u * world.width as f32) as usize,
                (v * world.height as f32) as usize,
            );
            let patch =
                (y - REACH..y + REACH).flat_map(|y| (x - REACH..x + REACH).map(move |x| (x, y)));
            let ink = patch.filter(|&(x, y)| inked(x, y)).count();
            assert!(ink > 40, "{name}'s spot has no ink near it ({ink})");
        }
    }

    #[test]
    fn an_alternative_map_is_drawn_as_its_base() {
        assert_eq!(drawn("FakeVillage_Adult_Alternative"), "FakeVillage_Adult");
        assert_eq!(drawn("FakeVillage_Adult"), "FakeVillage_Adult");
    }

    #[test]
    fn a_frame_spans_the_long_side_and_centres_on_the_camera() {
        let cam = Capture {
            at: [10.0, -20.0],
            height: 200.0,
        };
        assert_eq!(cam.frame(2000, 1000), [-90.0, -70.0, 200.0, 100.0]);
    }
}
