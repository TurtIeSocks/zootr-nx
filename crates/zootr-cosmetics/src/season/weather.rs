//! The weather: what falls from the sky.

use anyhow::Result;
use ounce_formats::Byml;
use ounce_romfs::ModBuilder;

use super::{Mods, edit_pack};
use crate::known::{SKY_PACK, field};

/// The weathers of a map with none of its own. A storm, ash and the cold
/// have theirs.
const USUAL: [&str; 3] = ["Default", "Kokiri", "Cloudy"];
/// The game's falling snow, by its effect's hash. Light, unlike the storm's.
const SNOWFALL: u32 = 0x47f6_27bd;

pub(super) fn write(builder: &mut ModBuilder, mods: &mut Mods) -> Result<()> {
    if mods.have(SKY_PACK, SKY_PACK) {
        return Ok(());
    }
    let usual = |file: &str| {
        let name = file.strip_prefix("WorldMgr/ResWeatherInfluenceParam/");
        name.is_some_and(|n| n.split('.').next().is_some_and(|n| USUAL.contains(&n)))
    };
    edit_pack(builder, SKY_PACK, usual, |_, root| {
        root.insert(field::WEATHER_EFFECT.get().into(), Byml::U32(SNOWFALL));
        Ok(())
    })
}
