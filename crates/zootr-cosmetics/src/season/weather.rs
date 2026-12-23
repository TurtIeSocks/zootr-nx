//! The weather: what falls from the sky.

use anyhow::Result;
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::ModBuilder;

use super::{Mods, edit_pack};
use crate::known::{MapName, SKY_PACK, field, map};

/// The weathers of a map with none of its own. A storm, ash and the cold
/// have theirs.
pub(super) const USUAL: [&str; 3] = ["Default", "Kokiri", "Cloudy"];
/// The game's falling snow, by its effect's hash. Light, unlike the storm's.
const SNOWFALL: u32 = 0x47f6_27bd;
/// The game's snowstorm.
pub(super) const STORM: &str = "Snowy";
/// The weathers, in the sky's pack.
const WEATHERS: &str = "WorldMgr/ResWeatherInfluenceParam/";
/// Each map's own settings.
pub(super) const WORLDS: &str = "WorldMgr/WorldParam";

pub(super) fn world(map: &MapName) -> String {
    format!("{WORLDS}/{map}.game__wm__WorldParam.bgyml")
}

/// The maps under Ganon's dark sky, which a storm's fog would hide the last
/// fights in.
const GANONS: [&MapName; 3] = [
    map::GANON_CASTLE,
    map::GRUMBLING_GANON_CASTLE,
    map::FINAL_BATTLE_FIELD,
];

/// The snowstorm wherever a map names a usual weather, in the maps' own
/// settings: a weather the story brings stays.
pub(super) fn storm(builder: &mut ModBuilder, mods: &mut Mods) -> Result<()> {
    for path in builder.romfs().files(WORLDS)? {
        if GANONS.iter().any(|m| world(m) == path) {
            continue;
        }
        let data = builder.read(&path)?;
        let mut doc = BymlDoc::parse(&data)?;
        let root = doc.root.as_mut_map()?;
        // The woods name none, and take the usual one.
        if path == world(map::LOST_WOOD_CHILD) {
            let file = field::WEATHER_FILE_NAME.get().into();
            let weather = BymlMap::from_iter([(file, Byml::String(weather_file(STORM).into()))]);
            root.insert(field::WEATHER_DATA.get().into(), Byml::Map(weather));
        } else if !root.get_mut(field::WEATHER_DATA.get()).is_some_and(swap) {
            continue;
        }
        if mods.have(&path, WORLDS) {
            continue;
        }
        let new = doc.to_binary();
        builder.scale(&path, data.len(), new.len())?;
        builder.write(&path, &new)?;
    }
    Ok(())
}

/// The file maps name `weather` by.
fn weather_file(weather: &str) -> String {
    format!("Work/{WEATHERS}{weather}.game__wm__ResWeatherInfluenceParam.gyml")
}

/// Puts the storm in place of each usual weather `data` holds, at any depth.
/// Whether it held one.
fn swap(data: &mut Byml) -> bool {
    let mut held = false;
    match data {
        Byml::Map(map) => {
            for (key, value) in map.iter_mut() {
                let usual = matches!(value, Byml::String(file)
                    if key == field::WEATHER_FILE_NAME.get()
                        && USUAL.iter().any(|w| weather_file(w) == file.as_str()));
                if usual {
                    *value = Byml::String(weather_file(STORM).into());
                }
                held |= usual || swap(value);
            }
        }
        Byml::Array(list) => list.iter_mut().for_each(|v| held |= swap(v)),
        _ => {}
    }
    held
}

/// The name of every weather `data` holds, at any depth, by its file's.
#[cfg(test)]
pub(super) fn names(data: &Byml, out: &mut Vec<String>) {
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
pub(super) fn snowfall(builder: &mut ModBuilder, mods: &mut Mods) -> Result<()> {
    if mods.have(SKY_PACK, SKY_PACK) {
        return Ok(());
    }
    let usual = |file: &str| {
        let name = file.strip_prefix(WEATHERS);
        name.is_some_and(|n| n.split('.').next().is_some_and(|n| USUAL.contains(&n)))
    };
    edit_pack(builder, SKY_PACK, usual, |_, root| {
        root.insert(field::WEATHER_EFFECT.get().into(), Byml::U32(SNOWFALL));
        Ok(())
    })
}
