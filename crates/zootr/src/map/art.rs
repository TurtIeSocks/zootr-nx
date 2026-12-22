//! The game's pause-map pictures and the camera each was taken with.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, Texture};
use ounce_romfs::Romfs;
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
/// A dungeon floor's room mask, which the map doesn't draw as a picture:
/// [`super::rooms`] traces its rooms instead.
const ALPHA: &str = "_Alpha";
/// What marks a cache folder whose pictures are all written. A new name
/// each time the bake writes more, so an older folder bakes again.
const DONE: &str = "done.6";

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
    /// Whether it has floors with pictures, so the map draws it a floor at
    /// a time ([`drawn_floors`]). One picture for both ages doesn't make a
    /// dungeon: Outside Ganon's Castle has one and no floors.
    pub dungeon: bool,
    /// A room plan's host (room plans spec): the area whose picture shows
    /// its badge, which it hides and shows with.
    pub host: Option<String>,
    /// A room plan's way in: where its badge stands on its map, x, y (up),
    /// z in m.
    pub door: Option<[f32; 3]>,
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
                dungeon: false,
                host: None,
                door: None,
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
    /// Its first variant's layers.
    pub layers: Vec<String>,
    /// Each way the game can draw it, by water level and state, the first
    /// first: one, for a floor the game always draws alike.
    pub variants: Vec<Variant>,
}

/// One way the game draws a floor: at a Water Temple level (`Lv1` is 1),
/// in a state (`State00` is 0), each `None` on a floor without that axis.
/// The game picks it from GameData flags (dungeon map states research).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Variant {
    pub water: Option<u32>,
    pub state: Option<u32>,
    pub layers: Vec<String>,
}

/// The floors with pictures among `names` of each area showing one picture
/// for both ages, by that picture, marking each area that has any a
/// dungeon.
pub fn drawn_floors(areas: &mut [Area], names: &[String]) -> DungeonFloors {
    let mut out = BTreeMap::new();
    for a in areas.iter_mut().filter(|a| a.pictures[0] == a.pictures[1]) {
        let drawn = floors(&a.pictures[0], names.iter().map(String::as_str));
        a.dungeon = !drawn.is_empty();
        if a.dungeon {
            out.insert(a.pictures[0].clone(), drawn);
        }
    }
    out
}

/// The floors `dungeon` has pictures for in `names`, lowest first, each
/// with every variant its pictures name (`_Lv2_State01_Main`). A variant
/// takes each kind's picture naming its own axes, else one naming fewer
/// (a floor's one `_Back` under all its states), else the kind's first.
pub fn floors<'a>(dungeon: &str, names: impl IntoIterator<Item = &'a str>) -> Vec<Floor> {
    let mut by_floor: BTreeMap<i32, ByKind> = BTreeMap::new();
    let prefix = format!("{dungeon}_");
    for name in names {
        let Some(rest) = name.strip_prefix(&prefix) else {
            continue;
        };
        let Some((label, rest)) = rest.split_once('_') else {
            continue;
        };
        let (Some(level), Some(kind)) =
            (level(label), KINDS.iter().position(|k| name.ends_with(k)))
        else {
            continue;
        };
        let axes = rest.split('_').fold((None, None), |(w, s), part| {
            let n = |p: &str| part.strip_prefix(p).and_then(|n| n.parse().ok());
            (n("Lv").or(w), n("State").or(s))
        });
        let kinds = by_floor.entry(level).or_default();
        kinds.entry(kind).or_default().push((axes, name));
    }
    (by_floor.into_iter())
        .map(|(level, mut kinds)| {
            kinds.values_mut().for_each(|k| k.sort_by_key(|(_, n)| *n));
            let mut axes: Vec<Axes> = kinds.values().flatten().map(|(a, _)| *a).collect();
            axes.sort();
            axes.dedup();
            let fits = |want: Option<u32>, got: Option<u32>| got.is_none() || got == want;
            // A picture naming fewer axes stands under the variants that
            // name more, and makes none of its own.
            let under =
                |(w, s): Axes, (ow, os): Axes| (w, s) != (ow, os) && fits(ow, w) && fits(os, s);
            let all = axes.clone();
            axes.retain(|a| !all.iter().any(|o| under(*a, *o)));
            let variants: Vec<Variant> = (axes.into_iter())
                .map(|(water, state)| Variant {
                    water,
                    state,
                    layers: (kinds.values())
                        .map(|pictures| {
                            let fit = |(w, s): Axes| fits(water, w) && fits(state, s);
                            let best = (pictures.iter().rev()).max_by_key(|(a, _)| {
                                (fit(*a), a.0.is_some() as u8 + a.1.is_some() as u8)
                            });
                            let best = best.filter(|(a, _)| fit(*a)).unwrap_or(&pictures[0]);
                            best.1.to_owned()
                        })
                        .collect(),
                })
                .collect();
            Floor {
                label: label(level),
                layers: variants[0].layers.clone(),
                variants,
            }
        })
        .collect()
}

/// A picture's water level and state, each `None` when it names none.
type Axes = (Option<u32>, Option<u32>);

/// A floor's pictures by kind, each with its axes.
type ByKind<'a> = BTreeMap<usize, Vec<(Axes, &'a str)>>;

/// Each dungeon's drawn floors, by its picture name.
pub type DungeonFloors = BTreeMap<String, Vec<Floor>>;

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

    /// An area showing one picture for both ages is a dungeon only where
    /// that picture has floors.
    #[test]
    fn a_dungeon_is_an_area_with_floors() {
        let area = |name: &str, pictures: [&str; 2]| Area {
            name: name.into(),
            label: name.into(),
            maps: [Some(name.into()), Some(name.into())],
            pictures: pictures.map(str::to_owned),
            frame: None,
            world: None,
            plan: false,
            dungeon: false,
            host: None,
            door: None,
        };
        let mut areas = [
            area("FakeKeep", ["FakeKeep", "FakeKeep"]),
            area("FakeYard", ["FakeYard_Adult_00", "FakeYard_Adult_00"]),
            area("FakeField", ["FakeField_Child_00", "FakeField_Adult_00"]),
        ];
        let names = [
            "FakeKeep_1F_Main",
            "FakeYard_Adult_00",
            "FakeField_Child_00",
        ]
        .map(str::to_owned);
        let floors = drawn_floors(&mut areas, &names);
        let dungeons: Vec<bool> = areas.iter().map(|a| a.dungeon).collect();
        assert_eq!(dungeons, [true, false, false]);
        assert_eq!(floors.keys().collect::<Vec<_>>(), ["FakeKeep"]);
        assert_eq!(floors["FakeKeep"][0].label, "1F");
    }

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

    /// A floor drawn by water level and state keeps each way in order,
    /// the first first, and a kind with one picture stands under them all.
    #[test]
    fn a_floor_keeps_each_water_level_and_state() {
        let mut names: Vec<String> = (1..=3)
            .flat_map(|lv| (0..2).map(move |st| format!("FakeKeep_1F_Lv{lv}_State0{st}_Main")))
            .collect();
        names.extend(["FakeKeep_1F_Back".into(), "FakeKeep_2F_Main".into()]);
        names.extend(["FakeKeep_3F_State00_Back", "FakeKeep_3F_State01_Back"].map(Into::into));
        names.extend((0..3).map(|st| format!("FakeKeep_3F_State0{st}_Main")));
        names.reverse();
        let floors = floors("FakeKeep", names.iter().map(String::as_str));
        let ways = |f: &Floor| -> Vec<(Option<u32>, Option<u32>, Vec<String>)> {
            (f.variants.iter())
                .map(|v| (v.water, v.state, v.layers.clone()))
                .collect()
        };
        let water = ways(&floors[0]);
        assert_eq!(water.len(), 6);
        assert_eq!(
            water.iter().map(|w| (w.0, w.1)).collect::<Vec<_>>(),
            (1..=3)
                .flat_map(|lv| (0..2).map(move |st| (Some(lv), Some(st))))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            water[3].2,
            ["FakeKeep_1F_Back", "FakeKeep_1F_Lv2_State01_Main"]
        );
        assert_eq!(floors[0].layers, water[0].2);
        assert_eq!(
            ways(&floors[1]),
            [(None, None, vec!["FakeKeep_2F_Main".into()])]
        );
        let spirit = ways(&floors[2]);
        assert_eq!(spirit.len(), 3);
        assert_eq!(
            spirit[2].2,
            ["FakeKeep_3F_State00_Back", "FakeKeep_3F_State02_Main"],
            "no State02 back: the first stands in"
        );
        assert_eq!(spirit[1].2[0], "FakeKeep_3F_State01_Back");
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
