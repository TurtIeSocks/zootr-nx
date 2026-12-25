//! The weathers the story brings: they stay, whatever the player picks.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlMap};
use zootr_game::gamedata::{GameData, Op};
use zootr_hook::weather::Weather;

use super::{PICK, SNOWY, THUNDERSTORM, picked, world};
use crate::known::{FlagName, MapName, field, flag, map};

/// A weather a map has for a part of the story, which no pick changes. The
/// map's last row is the weather after it.
pub(super) struct Story {
    map: &'static MapName,
    pub(super) weather: &'static str,
    /// What brings it. The map starts with it if nothing does.
    from: Option<&'static FlagName>,
    until: &'static FlagName,
    /// What brings the weather after it ahead of it. Nothing does on a map that
    /// starts with it.
    ahead: Option<&'static FlagName>,
}

const STORIES: [Story; 2] = [
    Story {
        map: map::KAKARIKO_VILLAGE_ADULT,
        weather: THUNDERSTORM,
        from: Some(flag::HAVE_PLAYED_EVENT_DM_KAKARIKO_0030),
        until: flag::SAGE_OF_SHADOW_IS_COMPLETED_EXP,
        ahead: Some(flag::SAGE_OF_FIRE_IS_COMPLETED_EXP),
    },
    Story {
        map: map::ZORA_FOUNTAIN_ADULT,
        weather: SNOWY,
        from: None,
        until: flag::SAGE_OF_WATER_IS_COMPLETED_EXP,
        ahead: None,
    },
];

impl Story {
    /// The one on the map whose settings are at `path`.
    pub(super) fn of(path: &str) -> Option<&'static Self> {
        STORIES.iter().find(|s| world(s.map) == path)
    }

    /// The condition true while this weather lasts, or is the one picked.
    pub(super) fn lasts(&self) -> String {
        format!("{}_{}", PICK.name(), self.weather)
    }

    /// The condition true while the map would have the weather after it.
    fn clears(&self) -> String {
        format!("{}_After", self.lasts())
    }

    /// The pick that brings the same weather.
    pub(super) fn pick(&self) -> Option<Weather> {
        (Weather::PICKED.into_iter()).find(|&p| picked(p, false) == self.weather)
    }

    /// The conditions its map asks.
    fn exps(&self, gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
        let until = Op::read(gd, self.until)?;
        let mut lasts = vec![until, Op::Not];
        if let Some(from) = self.from {
            lasts.extend([Op::read(gd, from)?, Op::And]);
        }
        if let Some(pick) = self.pick() {
            lasts.extend([Op::IntIs(PICK.id(), pick as i64), Op::Or]);
        }
        let mut exps = vec![(self.lasts(), lasts)];
        if let Some(ahead) = self.ahead {
            exps.push((self.clears(), vec![until, Op::read(gd, ahead)?, Op::Or]));
        }
        Ok(exps)
    }

    /// The rows of its map before a pick's: `own` in one at most, the weather
    /// after this one. The map starts with that if nothing comes ahead.
    pub(super) fn before(&self, weathers: &mut BymlMap, own: &[Byml]) -> Result<Vec<Byml>> {
        let file = field::WEATHER_FILE_NAME.get();
        let after = own.last().context("a story without an end")?.as_map()?;
        let after = after.get(file).context("a row without a weather")?;
        if self.ahead.is_none() {
            weathers.insert(file.into(), after.clone());
            return Ok(Vec::new());
        }
        let asks = Byml::String(self.clears().into());
        let row = [
            (field::GAME_DATA_CONDITION.get(), asks),
            (file, after.clone()),
        ];
        Ok(vec![Byml::from_iter(row)])
    }
}

/// The conditions of every story's map.
pub(super) fn exps(gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    let exps: Result<Vec<_>> = STORIES.iter().map(|s| s.exps(gd)).collect();
    Ok(exps?.concat())
}
