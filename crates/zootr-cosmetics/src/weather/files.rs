//! Our files in the sky's pack: weathers, and the Lost Woods' gray sky.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::ModBuilder;
use roead::sarc::{Sarc, SarcWriter};

use super::{PALETTES, SNOWFALL, SNOWY, STORM, TABLES, WEATHERS, WOODS, WOODS_GRAY, named, packed};
use crate::known::{SKY_PACK, field};

/// A weather under its map's cloudy sky, by the kind's hash.
const CLOUDY_SKY: u32 = 0xb468_1160;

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

/// The game's snowstorm on its map's cloudy sky ([`super::skies`]). The sky the game's
/// own brings comes a weather late, and stays when the storm goes.
fn storming(weather: &mut BymlMap) -> Result<()> {
    weather.remove(field::ENV_PALETTE_TIME_TABLE.get());
    let kind = field::SELECT_TIME_PALETTE_TYPE.get().into();
    weather.insert(kind, Byml::U32(CLOUDY_SKY));
    Ok(())
}

/// Puts our files in the sky's pack.
pub(super) fn add(builder: &mut ModBuilder) -> Result<()> {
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

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{OUTDOORS, wrote};
    use super::super::{snowfall, storm, world, write};
    use super::*;
    use crate::modded::Mods;

    /// The file `weather` in the pack at `data`.
    pub(in crate::weather) fn weather(data: &[u8], weather: &str) -> BymlMap {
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
}
