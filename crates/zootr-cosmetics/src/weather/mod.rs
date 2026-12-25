//! The weather: what falls from the sky, in a season and by the player's pick
//! on the Randomizer page. See
//! `superpowers/specs/2026-12-24-weather-and-lights-switches-design.md`.

use anyhow::{Context, Result, bail};
use ounce_formats::paths::stem;
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ModBuilder, PARENT, Romfs};
use roead::sarc::{Sarc, SarcWriter};
use zootr_game::gamedata::{GameData, Op};
use zootr_game::saved::{self, Int, Saved};
use zootr_hook::weather::Weather;

use crate::known::{BOOTUP, MapName, Name, SKY_PACK, field, map};
use crate::modded::Mods;
use crate::season::edit_pack;

mod story;

use story::Story;

/// The weathers of a map with none of its own. A storm, ash and the cold
/// have theirs.
pub(crate) const USUAL: [&str; 3] = ["Default", "Kokiri", "Cloudy"];
/// What a weather drops, by its effect's hash: nothing, the game's snow, its
/// rain and its thunderstorm's.
const NOTHING: u32 = 0x7e3d_1e46;
const SNOWFALL: u32 = 0x47f6_27bd;
const RAINFALL: u32 = 0x0f29_b0a0;
const DOWNPOUR: u32 = 0xaad4_32ee;
/// The game's snowstorm. It leaves a pale sky behind when it's switched off.
pub(crate) const SNOWY: &str = "Snowy";
const THUNDERSTORM: &str = "Thunderstorm";
/// The snowstorm a player can switch off.
const STORM: &str = "Rando_Snowstorm";
/// The snowstorm's sky.
const SNOW_SKY: &Name = field::FIXED_FIELD_SNOWY;
/// A weather under its map's cloudy sky, by the kind's hash.
const CLOUDY_SKY: u32 = 0xb468_1160;
/// The kinds of file in the sky's pack: a weather, the palettes of a sky by
/// the hour, and a palette.
const WEATHERS: &str = "ResWeatherInfluenceParam";
const TABLES: &str = "ResEnvPaletteTimeTable";
const PALETTES: &str = "ResEnvPalette";
/// Each map's own settings.
pub(crate) const WORLDS: &str = "WorldMgr/WorldParam";
/// The forest's maps, the Sacred Forest Meadow with Kokiri Forest's. What falls
/// there is the map's own to say, not its weather's.
const FORESTS: [&MapName; 2] = [map::KOKIRI_FOREST_CHILD, map::LOST_WOOD_CHILD];
/// The Lost Woods' sky, and our gray one.
const WOODS: &str = "LostWood";
const WOODS_GRAY: &str = "Rando_LostWoodCloudy";
/// The gray sky of each of the forest's maps, which the game gives one sky for
/// clear and cloudy weather alike. The field's would be all but black in the
/// Lost Woods, lit far dimmer than the rest.
fn gray_sky(path: &str) -> Option<&'static str> {
    let grays = [
        (map::KOKIRI_FOREST_CHILD, field::FIXED_FIELD_CLOUDY.get()),
        (map::LOST_WOOD_CHILD, WOODS_GRAY),
    ];
    let mut grays = grays.into_iter();
    grays.find_map(|(map, sky)| (world(map) == path).then_some(sky))
}
/// The settings most outdoor maps start from, Ganon's among them. Each one
/// that isn't Ganon's names its own weather over it.
const SHARED: &str = "WorldMgr/WorldParam/FixedField.game__wm__WorldParam.bgyml";

/// The number the player picks the weather by.
pub const PICK: Saved<Int> = saved::WEATHER;

/// A file of ours in the sky's pack, made from one of the game's as it ships:
/// a season's changes to that one aren't in it.
struct Own {
    kind: &'static str,
    name: &'static str,
    from: &'static str,
    edit: fn(&mut BymlMap) -> Result<()>,
}

const OWN: [Own; 8] = [
    own(WEATHERS, "Rando_Clear", "Default", |_| Ok(())),
    own(WEATHERS, "Rando_ClearForest", "Kokiri", |_| Ok(())),
    own(WEATHERS, "Rando_Cloudy", "Cloudy", |_| Ok(())),
    own(WEATHERS, "Rando_LightSnow", "Default", snowing),
    own(WEATHERS, "Rando_LightSnowForest", "Kokiri", snowing),
    own(WEATHERS, STORM, SNOWY, storming),
    own(TABLES, WOODS_GRAY, WOODS, graying_hours),
    own(PALETTES, WOODS_GRAY, WOODS, graying),
];

const fn own(
    kind: &'static str,
    name: &'static str,
    from: &'static str,
    edit: fn(&mut BymlMap) -> Result<()>,
) -> Own {
    Own {
        kind,
        name,
        from,
        edit,
    }
}

/// The Lost Woods' hours, each with our gray palette.
fn graying_hours(table: &mut BymlMap) -> Result<()> {
    let hours = table.get_mut(field::TIME_TABLE_ARRAY.get());
    for hour in hours.context("a sky without hours")?.as_mut_array()? {
        let palette = Byml::String(named(PALETTES, WOODS_GRAY).into());
        (hour.as_mut_map()?).insert(field::ENV_PALETTE.get().into(), palette);
    }
    Ok(())
}

/// The sun behind clouds: gray where the Lost Woods' is teal, at two fifths
/// of its strength.
fn graying(palette: &mut BymlMap) -> Result<()> {
    let gray = [("R", 0.8), ("G", 0.86), ("B", 0.92), ("A", 1.0)];
    let gray = gray.map(|(channel, value)| (channel, Byml::Float(value)));
    palette.insert(field::SKY_SUN_COLOR.get().into(), Byml::from_iter(gray));
    let sun = palette.get_mut(field::SKY_SUN_COLOR_INTENSITY.get());
    let sun = sun.context("a sky without a sun")?;
    *sun = Byml::Float(sun.as_float()? * 0.4);
    Ok(())
}

fn snowing(weather: &mut BymlMap) -> Result<()> {
    weather.insert(field::WEATHER_EFFECT.get().into(), Byml::U32(SNOWFALL));
    Ok(())
}

/// The game's snowstorm on its map's cloudy sky ([`skies`]). The sky the game's
/// own brings comes a weather late, and stays when the storm goes.
fn storming(weather: &mut BymlMap) -> Result<()> {
    weather.remove(field::ENV_PALETTE_TIME_TABLE.get());
    let kind = field::SELECT_TIME_PALETTE_TYPE.get().into();
    weather.insert(kind, Byml::U32(CLOUDY_SKY));
    Ok(())
}

/// The weather `pick` brings. The forest's air stays damp.
fn picked(pick: Weather, forest: bool) -> &'static str {
    match pick {
        Weather::Default => unreachable!("the seed's own weather has no file"),
        Weather::Clear if forest => "Rando_ClearForest",
        Weather::Clear => "Rando_Clear",
        Weather::Cloudy => "Rando_Cloudy",
        Weather::LightSnow if forest => "Rando_LightSnowForest",
        Weather::LightSnow => "Rando_LightSnow",
        Weather::Snowstorm => STORM,
        Weather::Rain => "Rainy",
        Weather::Thunderstorm => THUNDERSTORM,
    }
}

/// What falls while `pick` is on.
fn drops(pick: Weather) -> u32 {
    match pick {
        Weather::Default | Weather::Clear | Weather::Cloudy => NOTHING,
        Weather::LightSnow | Weather::Snowstorm => SNOWFALL,
        Weather::Rain => RAINFALL,
        Weather::Thunderstorm => DOWNPOUR,
    }
}

pub(crate) fn world(map: &MapName) -> String {
    format!("{WORLDS}/{map}.game__wm__WorldParam.bgyml")
}

/// The maps under Ganon's dark sky, which a storm's fog would hide the last
/// fights in.
const GANONS: [&MapName; 3] = [
    map::GANON_CASTLE,
    map::GRUMBLING_GANON_CASTLE,
    map::FINAL_BATTLE_FIELD,
];

/// Whether the weather is the player's to pick, in a seed with the
/// Randomizer page (`page`): a mod's sky has none of our weathers.
pub fn offered(page: bool, modded: &[String]) -> bool {
    page && !modded.iter().any(|f| f == SKY_PACK)
}

/// The saved number, on the seed's own weather in a new file.
pub fn ints() -> Vec<(String, i64)> {
    vec![(PICK.name().to_owned(), Weather::Default as i64)]
}

/// The condition true while `pick` is the weather picked.
fn while_picked(pick: Weather) -> String {
    format!("{}_{}", PICK.name(), pick as u8)
}

/// The snowstorm wherever a map names a usual weather, in the maps' own
/// settings: a weather the story brings stays. It's ours where the player can
/// switch it off (`offered`), the game's own where it's there for good.
pub(crate) fn storm(builder: &mut ModBuilder, offered: bool, mods: &mut Mods) -> Result<()> {
    let storm = if offered { STORM } else { SNOWY };
    edit_worlds(builder, mods, |_, _, map| {
        let weathers = weathers(map)?;
        match weathers.is_empty() {
            true => {
                let file = field::WEATHER_FILE_NAME.get().into();
                weathers.insert(file, Byml::String(named(WEATHERS, storm).into()));
            }
            false => weathers.values_mut().for_each(|w| swap(w, storm)),
        }
        Ok(())
    })
}

/// Gives a map of the forest its gray sky.
fn gray(path: &str, map: &mut BymlMap) {
    if let Some(sky) = gray_sky(path) {
        let sky = Byml::String(named(TABLES, sky).into());
        map.insert(field::BASE_PALETTE_CLOUDY.get().into(), sky);
    }
}

/// The map settings at `path`. The field's shared ones are in the pack the game
/// boots from.
fn settings(romfs: &Romfs, path: &str) -> Result<BymlDoc> {
    if romfs.has(path) {
        return BymlDoc::parse(&romfs.read(path)?);
    }
    let pack = romfs.files(BOOTUP)?.into_iter().next();
    let pack = romfs.read(&pack.with_context(|| format!("no {BOOTUP}* pack"))?)?;
    let pack = Sarc::new(&pack[..])?;
    let data = pack.get_data(path);
    BymlDoc::parse(data.with_context(|| format!("no {path}"))?)
}

/// The skies of the map at `path` for clear and for cloudy weather, the
/// nearest of its own and the settings it starts from.
fn base_skies(romfs: &Romfs, path: &str) -> Result<[Byml; 2]> {
    let slots = [field::BASE_PALETTE_BLUESKY, field::BASE_PALETTE_CLOUDY];
    let mut skies = slots.map(|_| None);
    let mut next = Some(path.to_owned());
    while let Some(path) = next {
        let doc = settings(romfs, &path)?;
        let root = doc.root.as_map()?;
        for (sky, slot) in skies.iter_mut().zip(slots) {
            *sky = sky.take().or_else(|| root.get(slot.get()).cloned());
        }
        let parent = root.get(PARENT).map(|p| p.as_string()).transpose()?;
        next = parent.map(|p| format!("{WORLDS}/{}.game__wm__WorldParam.bgyml", stem(p)));
    }
    let [Some(clear), Some(cloudy)] = skies else {
        bail!("{path} has no sky");
    };
    Ok([clear, cloudy])
}

/// The rows that give the map at `path` the snowstorm's sky: while the storm is
/// picked, or is the seed's own weather (`stormed`). The game reads them as a
/// map loads, so a storm picked in one snows under its cloudy sky until the
/// next. The first true row wins here, unlike among the weathers: a story's
/// weather keeps the map's own sky, and ours come before the map's rows.
fn skies(romfs: &Romfs, path: &str, stormed: bool) -> Result<Vec<Byml>> {
    let [clear, cloudy] = base_skies(romfs, path)?;
    let row = |condition: String, cloudy: Byml| {
        Byml::from_iter([
            (
                field::GAME_DATA_CONDITION.get(),
                Byml::String(condition.into()),
            ),
            (field::BASE_PALETTE_BLUESKY.get(), clear.clone()),
            (field::BASE_PALETTE_CLOUDY.get(), cloudy),
        ])
    };
    let snow = || Byml::String(named(TABLES, SNOW_SKY.get()).into());
    let own = stormed.then(|| row(while_picked(Weather::Default), snow()));
    let picked = row(while_picked(Weather::Snowstorm), snow());
    let story = Story::of(path).map(|s| row(s.lasts(), cloudy.clone()));
    Ok(story.into_iter().chain([picked]).chain(own).collect())
}

/// Takes the list `key` out of `map`, empty when it has none.
fn take(map: &mut BymlMap, key: &str) -> Vec<Byml> {
    match map.remove(key) {
        Some(Byml::Array(list)) => list,
        _ => Vec::new(),
    }
}

/// The weathers in a map's settings.
fn weathers(map: &mut BymlMap) -> Result<&mut BymlMap> {
    let weathers = map.get_mut(field::WEATHER_DATA.get());
    Ok(weathers.context("a map without weathers")?.as_mut_map()?)
}

/// Edits the settings of each outdoor map that has a usual weather, by their
/// path. The Lost Woods name none, and take the usual one: theirs are empty.
fn edit_worlds(
    builder: &mut ModBuilder,
    mods: &mut Mods,
    edit: impl Fn(&Romfs, &str, &mut BymlMap) -> Result<()>,
) -> Result<()> {
    let passed: Vec<String> = GANONS.map(world).into_iter().collect();
    for path in builder.romfs().files(WORLDS)? {
        if path == SHARED || passed.contains(&path) {
            continue;
        }
        let data = builder.read(&path)?;
        let mut doc = BymlDoc::parse(&data)?;
        let root = doc.root.as_mut_map()?;
        if path == world(map::LOST_WOOD_CHILD) {
            let none = Byml::Map(BymlMap::default());
            root.insert(field::WEATHER_DATA.get().into(), none);
        }
        let Some(weathers) = root.get(field::WEATHER_DATA.get()) else {
            continue;
        };
        let weathers = weathers.as_map()?;
        if !(weathers.is_empty() || weathers.values().any(usual)) || mods.have(&path, WORLDS) {
            continue;
        }
        edit(builder.romfs(), &path, root)?;
        let new = doc.to_binary();
        builder.scale(&path, data.len(), new.len())?;
        builder.write(&path, &new)?;
    }
    Ok(())
}

/// Whether `data` holds a usual weather, or a season's storm in its place,
/// at any depth.
fn usual(data: &Byml) -> bool {
    names_weather(data, &USUAL) || names_weather(data, &[STORM])
}

/// Whether `data` holds one of `weathers`, at any depth.
fn names_weather(data: &Byml, weathers: &[&str]) -> bool {
    let holds = |data: &Byml| names_weather(data, weathers);
    match data {
        Byml::String(file) => weathers.iter().any(|w| named(WEATHERS, w) == file.as_str()),
        Byml::Map(map) => map.values().any(holds),
        Byml::Array(list) => list.iter().any(holds),
        _ => false,
    }
}

/// How the game's files name `name`, a `kind` in the sky's pack.
fn named(kind: &str, name: &str) -> String {
    format!("Work/WorldMgr/{kind}/{name}.game__wm__{kind}.gyml")
}

/// The file of `name`, a `kind`, in the sky's pack.
fn packed(kind: &str, name: &str) -> String {
    format!("WorldMgr/{kind}/{name}.game__wm__{kind}.bgyml")
}

/// Puts `storm` in place of each usual weather `data` holds, at any depth.
fn swap(data: &mut Byml, storm: &str) {
    match data {
        Byml::String(file) if USUAL.iter().any(|w| named(WEATHERS, w) == file.as_str()) => {
            *data = Byml::String(named(WEATHERS, storm).into());
        }
        Byml::Map(map) => map.values_mut().for_each(|v| swap(v, storm)),
        Byml::Array(list) => list.iter_mut().for_each(|v| swap(v, storm)),
        _ => {}
    }
}

/// Puts our files in the sky's pack.
fn add(builder: &mut ModBuilder) -> Result<()> {
    let (shipped, now) = (builder.romfs().read(SKY_PACK)?, builder.read(SKY_PACK)?);
    let (shipped, now) = (Sarc::new(&shipped[..])?, Sarc::new(&now[..])?);
    let mut out = SarcWriter::from_sarc(&now);
    for own in OWN {
        let (path, from) = (packed(own.kind, own.name), packed(own.kind, own.from));
        let old = shipped
            .get_data(&from)
            .with_context(|| format!("no {from}"))?;
        let mut doc = BymlDoc::parse(old)?;
        (own.edit)(doc.root.as_mut_map()?)?;
        let new = doc.to_binary();
        builder.add_scaled_entry(&path, &from, old.len(), new.len())?;
        out.add_file(&path, new);
    }
    builder.write(SKY_PACK, &out.to_binary())
}

/// The conditions the maps ask: one for each weather the number can hold, and
/// each story's own.
pub fn exps(gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    let picks = [Weather::Default].into_iter().chain(Weather::PICKED);
    let picks = picks.map(|p| (while_picked(p), vec![Op::IntIs(PICK.id(), p as i64)]));
    Ok(picks.chain(story::exps(gd)?).collect())
}

/// Has each outdoor map take the weather the player picks, in a seed where
/// it's theirs to ([`offered`]). After the season: a map's own weathers are
/// what it left. A map whose settings a mod has keeps its weather.
pub fn write(builder: &mut ModBuilder, page: bool, modded: &[String]) -> Result<Vec<String>> {
    let mut mods = Mods::new("Weather", modded);
    if !page || mods.have(SKY_PACK, SKY_PACK) {
        return Ok(mods.notes);
    }
    add(builder)?;
    edit_worlds(builder, &mut mods, |romfs, path, map| {
        if FORESTS.map(world).iter().any(|f| f == path) {
            gray(path, map);
            let drops = Weather::PICKED.map(|p| falling(while_picked(p), drops(p)));
            let key = field::WEATHER_EFFECT_FLAG.get().into();
            map.insert(key, Byml::Array(drops.into()));
        }
        // The snow sky would be all but black in the Lost Woods.
        if path != world(map::LOST_WOOD_CHILD) {
            let stormed = weathers(map)?.values().any(|w| names_weather(w, &[STORM]));
            let key = field::CONDITION_ENV_TIME_PALETTE.get();
            let mut rows = skies(romfs, path, stormed)?;
            rows.extend(take(map, key));
            map.insert(key.into(), Byml::Array(rows));
        }
        let weathers = weathers(map)?;
        let forest = path == world(map::KOKIRI_FOREST_CHILD);
        let key = field::WEATHER_WORLD_SETTING.get();
        let mut rows = take(weathers, key);
        let story = Story::of(path);
        if let Some(story) = story {
            rows = story.before(weathers, &rows)?;
        }
        // The last true row wins, and the game reads no more than seven: the
        // story's brings its weather for a pick too.
        let same = story.and_then(Story::pick);
        let picks = Weather::PICKED.into_iter().filter(|&p| Some(p) != same);
        rows.extend(picks.map(|p| row(while_picked(p), picked(p, forest))));
        rows.extend(story.map(|s| row(s.lasts(), s.weather)));
        weathers.insert(key.into(), Byml::Array(rows));
        Ok(())
    })?;
    Ok(mods.notes)
}

/// A map's row: `weather` while `condition` is true.
fn row(condition: String, weather: &str) -> Byml {
    Byml::from_iter([
        (
            field::GAME_DATA_CONDITION.get(),
            Byml::String(condition.into()),
        ),
        (
            field::WEATHER_FILE_NAME.get(),
            Byml::String(named(WEATHERS, weather).into()),
        ),
    ])
}

/// A forest map's row: `drops` falls while `condition` is true.
fn falling(condition: String, drops: u32) -> Byml {
    Byml::from_iter([
        (
            field::GAME_DATA_CONDITION.get(),
            Byml::String(condition.into()),
        ),
        (field::TYPE.get(), Byml::U32(drops)),
    ])
}

/// The name of every weather `data` holds, at any depth, by its file's.
#[cfg(test)]
pub(crate) fn names(data: &Byml, out: &mut Vec<String>) {
    match data {
        Byml::Map(map) => {
            if let Some(Byml::String(file)) = map.get(field::WEATHER_FILE_NAME.get()) {
                out.push(ounce_formats::paths::stem(file).to_owned());
            }
            map.values().for_each(|v| names(v, out));
        }
        Byml::Array(list) => list.iter().for_each(|v| names(v, out)),
        _ => {}
    }
}

/// Light snow under the usual weathers, their skies as they are.
pub(crate) fn snowfall(builder: &mut ModBuilder, mods: &mut Mods) -> Result<()> {
    if mods.have(SKY_PACK, SKY_PACK) {
        return Ok(());
    }
    let usual = |file: &str| USUAL.iter().any(|w| packed(WEATHERS, w) == file);
    edit_pack(builder, SKY_PACK, usual, |_, root| {
        root.insert(field::WEATHER_EFFECT.get().into(), Byml::U32(SNOWFALL));
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet, HashMap};

    use ounce_formats::{murmur3, paths};
    use ounce_romfs::Romfs;

    use super::*;
    use crate::known::flag;

    type Season = fn(&mut ModBuilder, &mut Mods) -> Result<()>;

    fn wrote(
        romfs: &Romfs,
        name: &str,
        season: Season,
        modded: &[String],
    ) -> (BTreeMap<String, Vec<u8>>, Vec<String>) {
        let dir = scratch::dir(name);
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        season(&mut builder, &mut Mods::new("Season", modded)).unwrap();
        let notes = write(&mut builder, true, modded).unwrap();
        let paths: BTreeSet<String> = builder.written().iter().cloned().collect();
        let files = paths.into_iter().map(|p| {
            let data = builder.read(&p).unwrap();
            (p, data)
        });
        (files.collect(), notes)
    }

    /// The weathers of `world`, and what each asks, the first asking nothing.
    fn rows(data: &[u8]) -> Vec<(Option<String>, String)> {
        let doc = BymlDoc::parse(data).unwrap();
        let root = doc.root.as_map().unwrap();
        let usual = || (None, "Default".to_owned());
        let Some(weathers) = root.get(field::WEATHER_DATA.get()) else {
            return vec![usual()];
        };
        let weathers = weathers.as_map().unwrap();
        let text = |map: &BymlMap, key: &str| Some(map.get(key)?.as_string().unwrap().to_string());
        let named = |map: &BymlMap| {
            let file = text(map, field::WEATHER_FILE_NAME.get())?;
            Some(paths::stem(&file).to_owned())
        };
        let list = weathers.get(field::WEATHER_WORLD_SETTING.get());
        let list = list.and_then(|l| l.as_array().ok()).unwrap_or_default();
        let own = named(weathers).map_or_else(usual, |own| (None, own));
        let more = list.iter().map(|row| {
            let row = row.as_map().unwrap();
            let asks = text(row, field::GAME_DATA_CONDITION.get()).unwrap();
            (Some(asks), named(row).unwrap())
        });
        std::iter::once(own).chain(more).collect()
    }

    /// The weather the game takes from `rows`: the last whose condition is
    /// true, of the map's own and the seven after it. It never reads more.
    fn winner(rows: &[(Option<String>, String)], is: impl Fn(&str) -> bool) -> &str {
        let read = rows.iter().take(1 + 7);
        let mut on = read.filter(|(asks, _)| asks.as_deref().is_none_or(&is));
        &on.next_back().unwrap().1
    }

    /// What `program` comes to with `on` true and the pick at `pick`.
    fn run(program: &[Op], on: &BTreeSet<u32>, pick: i64) -> bool {
        let mut stack: Vec<bool> = Vec::new();
        for op in program {
            let two = |stack: &mut Vec<bool>| (stack.pop().unwrap(), stack.pop().unwrap());
            let value = match *op {
                Op::Bool(id) | Op::Exp(id) => on.contains(&id),
                Op::IntIs(id, n) => {
                    assert_eq!(id, PICK.id());
                    n == pick
                }
                Op::IntAbove(..) => unreachable!(),
                Op::Not => !stack.pop().unwrap(),
                Op::And => {
                    let (a, b) = two(&mut stack);
                    a && b
                }
                Op::Or => {
                    let (a, b) = two(&mut stack);
                    a || b
                }
            };
            stack.push(value);
        }
        assert_eq!(stack.len(), 1);
        stack[0]
    }

    /// The outdoor maps' settings with a usual weather. The rest of the maps
    /// (dungeons, indoors, Ganon's, the wasteland, Zora's Domain) have none,
    /// or keep theirs.
    const OUTDOORS: [&MapName; 18] = [
        map::DEATH_MOUNTAIN_TRAIL_ADULT,
        map::DEATH_MOUNTAIN_TRAIL_CHILD,
        map::DESERT_COLOSSUS_CHILD,
        map::GERUDO_FORTRESS_ADULT,
        map::GERUDO_VALLEY_CHILD,
        map::GRAVEYARD_CHILD,
        map::HYRULE_CASTLE,
        map::HYRULE_FIELD_CHILD,
        map::KAKARIKO_VILLAGE_ADULT,
        map::KAKARIKO_VILLAGE_CHILD,
        map::KOKIRI_FOREST_CHILD,
        map::LOST_WOOD_CHILD,
        map::MARKET_ADULT,
        map::MARKET_CHILD,
        map::ZORA_FOUNTAIN_ADULT,
        map::ZORA_FOUNTAIN_CHILD,
        map::ZORA_RIVER_ADULT,
        map::ZORA_RIVER_CHILD,
    ];

    /// At each step of the story, on every map.
    #[test]
    fn a_pick_brings_its_weather_and_leaves_the_storys() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (files, notes) = wrote(&romfs, "zootr-weather-picks", |_, _| Ok(()), &[]);
        assert!(notes.is_empty(), "{notes:?}");
        let exps = exps(&GameData::load(&romfs).unwrap()).unwrap();
        let exps: HashMap<_, _> = exps.into_iter().collect();
        let mut storied = BTreeSet::new();
        for map in OUTDOORS {
            let path = world(map);
            let old = rows(&romfs.read(&path).unwrap());
            let new = rows(
                files
                    .get(&path)
                    .unwrap_or_else(|| panic!("{map} isn't written")),
            );
            let flags: Vec<&str> = old.iter().filter_map(|(asks, _)| asks.as_deref()).collect();
            for step in 0..1u32 << flags.len() {
                let on = flags.iter().enumerate().filter(|(i, _)| step >> i & 1 == 1);
                let on: BTreeSet<u32> = on.map(|(_, f)| murmur3(f)).collect();
                let was = winner(&old, |f| on.contains(&murmur3(f)));
                let now = |pick: Weather| {
                    winner(&new, |asks| match exps.get(asks) {
                        Some(program) => run(program, &on, pick as i64),
                        None if flags.contains(&asks) => on.contains(&murmur3(asks)),
                        None => panic!("{map} asks {asks}, which nothing answers"),
                    })
                };
                assert_eq!(now(Weather::Default), was, "{map}, {on:?}");
                for pick in Weather::PICKED {
                    let want = match USUAL.contains(&was) {
                        true => picked(pick, map == map::KOKIRI_FOREST_CHILD),
                        false => was,
                    };
                    assert_eq!(now(pick), want, "{map}, {on:?}, {pick:?}");
                }
                if !USUAL.contains(&was) {
                    storied.insert(was.to_owned());
                }
            }
        }
        assert_eq!(storied.iter().collect::<Vec<_>>(), [SNOWY, THUNDERSTORM]);
        let mut written: BTreeSet<_> = files.into_keys().collect();
        assert!(written.remove(SKY_PACK));
        assert_eq!(written, OUTDOORS.map(world).into_iter().collect());
    }

    /// The file `weather` in the pack at `data`.
    fn weather(data: &[u8], weather: &str) -> BymlMap {
        let pack = Sarc::new(data).unwrap();
        let file = pack.get_data(&packed(WEATHERS, weather));
        let file = file.unwrap_or_else(|| panic!("no {weather}"));
        BymlDoc::parse(file).unwrap().root.into_map().unwrap()
    }

    /// Winter snows under the game's own weathers. Ours are made from them as
    /// they ship.
    #[test]
    fn clear_is_clear_in_winter_and_the_games_weathers_stay_the_seasons() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (files, _) = wrote(&romfs, "zootr-weather-winter", snowfall, &[]);
        let (old, new) = (romfs.read(SKY_PACK).unwrap(), &files[SKY_PACK]);
        for (ours, games) in [
            ("Rando_Clear", "Default"),
            ("Rando_ClearForest", "Kokiri"),
            ("Rando_Cloudy", "Cloudy"),
        ] {
            assert_eq!(weather(new, ours), weather(&old, games));
            assert_ne!(weather(new, games), weather(&old, games));
        }
        let effect = |weather: BymlMap| weather[field::WEATHER_EFFECT.get()].as_u32().unwrap();
        for snowy in ["Rando_LightSnow", "Rando_LightSnowForest", STORM] {
            assert_eq!(effect(weather(new, snowy)), SNOWFALL);
        }
        let forest = weather(new, "Rando_LightSnowForest");
        let damp = forest[field::RAIN_EXPOSURE_RATE.get()].as_float().unwrap();
        assert!(damp > 0.0);
    }

    /// The game's storm brings a sky of its own, which outlives it. Ours is
    /// that storm on the sky its map has for clouds.
    #[test]
    fn our_storm_is_the_games_without_a_sky_of_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (files, _) = wrote(&romfs, "zootr-weather-storms", |_, _| Ok(()), &[]);
        let old = romfs.read(SKY_PACK).unwrap();
        let kind = field::SELECT_TIME_PALETTE_TYPE.get();
        let mut want = weather(&old, SNOWY);
        assert!(want.remove(field::ENV_PALETTE_TIME_TABLE.get()).is_some());
        want.insert(kind.into(), weather(&old, "Cloudy")[kind].clone());
        assert_eq!(weather(&files[SKY_PACK], STORM), want);
    }

    /// The cloudy sky the game takes from `world` as the map loads: its first
    /// row whose condition is true, or else `base`.
    fn cloudy_sky(world: &[u8], base: &Name, is: impl Fn(&str) -> bool) -> String {
        let doc = BymlDoc::parse(world).unwrap();
        let list = doc.root.as_map().unwrap();
        let list = list.get(field::CONDITION_ENV_TIME_PALETTE.get());
        let list = list.and_then(|l| l.as_array().ok()).unwrap_or_default();
        let text = |row: &Byml, key: &Name| {
            let text = row.as_map().unwrap()[key.get()].as_string();
            text.unwrap().to_string()
        };
        let on = |row: &&Byml| is(&text(row, field::GAME_DATA_CONDITION));
        let sky = list.iter().find(on);
        let sky = sky.map(|row| text(row, field::BASE_PALETTE_CLOUDY));
        sky.map_or(base.get().to_owned(), |sky| paths::stem(&sky).to_owned())
    }

    /// Adult Kakariko in its story's storm among them, and a seed that's in a
    /// storm from the start.
    #[test]
    fn a_map_has_the_snow_sky_in_our_storm_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let exps = exps(&GameData::load(&romfs).unwrap()).unwrap();
        let exps: HashMap<_, _> = exps.into_iter().collect();
        let kakariko = BTreeSet::from([murmur3(flag::HAVE_PLAYED_EVENT_DM_KAKARIKO_0030.get())]);
        let field = BTreeSet::from([murmur3(flag::HYRULE_FIELD_CHANGE_ENV.get())]);
        let maps = [
            (map::KAKARIKO_VILLAGE_ADULT, field::FIXED_FIELD_CLOUDY),
            (map::KAKARIKO_VILLAGE_CHILD, field::FIXED_FIELD_CLOUDY),
            (map::GRAVEYARD_CHILD, field::FIXED_FIELD_CLOUDY_GRAVEYARD),
            (map::HYRULE_FIELD_CHILD, field::MAIN_FIELD_CLOUDY),
            (map::MARKET_ADULT, map::MARKET_ADULT.name()),
            (map::KOKIRI_FOREST_CHILD, field::FIXED_FIELD_CLOUDY),
        ];
        let seasons: [Season; 2] = [|_, _| Ok(()), |b, mods| storm(b, true, mods)];
        for season in seasons {
            let (files, _) = wrote(&romfs, "zootr-weather-skies", season, &[]);
            for (map, base) in maps {
                let data = &files[&world(map)];
                for on in [&BTreeSet::new(), &kakariko, &field] {
                    for pick in [Weather::Default].into_iter().chain(Weather::PICKED) {
                        let is = |asks: &str| match exps.get(asks) {
                            Some(program) => run(program, on, pick as i64),
                            None => on.contains(&murmur3(asks)),
                        };
                        let storms = winner(&rows(data), is) == STORM;
                        let want = if storms { SNOW_SKY } else { base };
                        assert_eq!(
                            cloudy_sky(data, base, is),
                            want.get(),
                            "{map}, {on:?}, {pick:?}"
                        );
                    }
                }
            }
        }
    }

    /// The forest's maps take what falls from a list of their own, never from
    /// the weather's file.
    #[test]
    fn the_forest_has_what_each_weather_drops() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (files, _) = wrote(&romfs, "zootr-weather-forest", |_, _| Ok(()), &[]);
        for map in OUTDOORS {
            let doc = BymlDoc::parse(&files[&world(map)]).unwrap();
            let list = doc.root.as_map().unwrap();
            let Some(list) = list.get(field::WEATHER_EFFECT_FLAG.get()) else {
                assert!(!FORESTS.contains(&map), "{map}");
                continue;
            };
            assert!(FORESTS.contains(&map), "{map}");
            let list = list.as_array().unwrap();
            assert_eq!(list.len(), Weather::PICKED.len());
            for (row, pick) in list.iter().zip(Weather::PICKED) {
                let row = row.as_map().unwrap();
                let asks = row[field::GAME_DATA_CONDITION.get()].as_string().unwrap();
                assert_eq!(asks.as_str(), while_picked(pick));
                let file = weather(&files[SKY_PACK], picked(pick, true));
                let drops = file.get(field::WEATHER_EFFECT.get());
                let drops = drops.map_or(NOTHING, |e| e.as_u32().unwrap());
                assert_eq!(row[field::TYPE.get()], Byml::U32(drops), "{map}, {pick:?}");
            }
        }
    }

    /// The forest's maps have one sky for clear and cloudy weather alike. The
    /// field's gray is all but black in the Lost Woods, which are lit far
    /// dimmer. The Meadow's own is gray already.
    #[test]
    fn a_gray_weather_grays_the_forests_sky() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let seasons: [Season; 2] = [|_, _| Ok(()), |b, mods| storm(b, true, mods)];
        for season in seasons {
            let (files, _) = wrote(&romfs, "zootr-weather-gray", season, &[]);
            for map in FORESTS {
                let sky = named(TABLES, gray_sky(&world(map)).unwrap());
                let of = |data: &[u8], key: &Name| {
                    let doc = BymlDoc::parse(data).unwrap();
                    let root = doc.root.as_map().unwrap();
                    root.get(key.get()).cloned()
                };
                let (old, new) = (romfs.read(&world(map)).unwrap(), &files[&world(map)]);
                assert_eq!(
                    of(new, field::BASE_PALETTE_CLOUDY),
                    Some(Byml::String(sky.into())),
                    "{map}"
                );
                let clear = field::BASE_PALETTE_BLUESKY;
                assert_eq!(of(new, clear), of(&old, clear), "{map}");
            }
            let pack = Sarc::new(&files[SKY_PACK][..]).unwrap();
            let file = |kind, name| {
                let file = pack.get_data(&packed(kind, name)).unwrap();
                BymlDoc::parse(file).unwrap().root.into_map().unwrap()
            };
            let hours = &file(TABLES, WOODS_GRAY)[field::TIME_TABLE_ARRAY.get()];
            for hour in hours.as_array().unwrap() {
                let palette = &hour.as_map().unwrap()[field::ENV_PALETTE.get()];
                assert_eq!(palette, &Byml::String(named(PALETTES, WOODS_GRAY).into()));
            }
            let (old, new) = (file(PALETTES, WOODS), file(PALETTES, WOODS_GRAY));
            let changed: Vec<&str> = (new.iter())
                .filter(|(k, v)| old.get(*k) != Some(v))
                .map(|(k, _)| k.as_str())
                .collect();
            assert_eq!(
                changed.into_iter().collect::<BTreeSet<_>>(),
                BTreeSet::from([
                    field::SKY_SUN_COLOR.get(),
                    field::SKY_SUN_COLOR_INTENSITY.get()
                ])
            );
        }
    }

    /// The game refuses a file its size table doesn't list.
    #[test]
    fn each_file_of_ours_is_sized() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-weather-sizes");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let old = OUTDOORS.map(|m| builder.entry(&world(m)));
        storm(&mut builder, true, &mut Mods::new("Season", &[])).unwrap();
        write(&mut builder, true, &[]).unwrap();
        for own in OWN {
            let size = |name| builder.entry(&packed(own.kind, name));
            assert!(size(own.name) >= size(own.from) && size(own.name).is_some());
        }
        for (map, old) in OUTDOORS.iter().zip(old) {
            assert!(builder.entry(&world(map)) > old, "{map}");
        }
    }

    #[test]
    fn a_new_file_starts_on_the_seeds_own_weather() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let exps = exps(&gd).unwrap();
        let new = GameData::edited(&romfs, |root| {
            zootr_game::gamedata::add_valued_ints(root, &ints())?;
            zootr_game::gamedata::add_exps(root, &exps)
        });
        assert_eq!(new.unwrap().kind(PICK.id()), Some("Int"));
        assert_eq!(ints(), [("Rando_Weather".to_owned(), 0)]);
    }

    #[test]
    fn a_mods_sky_or_map_stays() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sky = [SKY_PACK.to_owned()];
        assert!(!offered(true, &sky) && offered(true, &[]) && !offered(false, &[]));
        let (files, notes) = wrote(&romfs, "zootr-weather-sky", |_, _| Ok(()), &sky);
        assert!(files.is_empty());
        assert_eq!(notes.len(), 1, "{notes:?}");
        let field = [world(map::HYRULE_FIELD_CHILD)];
        let (files, notes) = wrote(&romfs, "zootr-weather-map", |_, _| Ok(()), &field);
        assert!(!files.contains_key(&field[0]));
        assert_eq!((files.len(), notes.len()), (OUTDOORS.len(), 1), "{notes:?}");
    }

    #[test]
    fn a_seed_without_the_page_has_no_weather_of_ours() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-weather-off");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let sky = [SKY_PACK.to_owned()];
        assert!(write(&mut builder, false, &sky).unwrap().is_empty());
        assert!(builder.written().is_empty());
    }

    /// Where nothing can switch it off, a season's storm is the game's own.
    #[test]
    fn a_seasons_storm_is_ours_where_the_weather_is_the_players() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (offered, want) in [(true, STORM), (false, SNOWY)] {
            let dir = scratch::dir("zootr-weather-season");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            storm(&mut builder, offered, &mut Mods::new("Season", &[])).unwrap();
            let field = builder.read(&world(map::HYRULE_FIELD_CHILD)).unwrap();
            assert_eq!(rows(&field)[0].1, want);
        }
    }
}
