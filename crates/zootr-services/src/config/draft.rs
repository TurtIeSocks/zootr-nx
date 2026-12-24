//! What the next seed builds with: the 🌐 Global defaults in the config,
//! and each run's own.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use super::Overlay;
use zootr_ids::settings::Settings;
use zootr_seed::generate::{Drafts, Extras};
use zootr_seed::shuffle::Fixed;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct Draft {
    /// Randomizer setting values by id. Missing ids take their default.
    pub settings: Settings,
    /// The plando draft the next seed gets: chest hash to the item it must
    /// hold. The hashes are JSON keys, so strings, and reach the UI whole.
    #[serde(skip_serializing_if = "Fixed::is_empty", deserialize_with = "hashes")]
    #[cfg_attr(feature = "specta", specta(type = BTreeMap<String, String>))]
    pub place: Fixed,
    /// The exclusion list the next seed gets: checks by their stable names
    /// that hold filler only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
    /// The Colors pane's draft: palette id to Vanilla, Random or a color.
    /// Random is drawn when a seed is built.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: zootr_cosmetics::colors::Draft,
    /// The Audio pane's draft: each pool's mode and each track's override.
    /// Shuffle and Random are dealt when a seed is built.
    #[serde(skip_serializing_if = "zootr_cosmetics::audio::Draft::is_empty")]
    pub audio: zootr_cosmetics::audio::Draft,
    /// The Colors pane's season. Random is drawn when a seed is built.
    #[serde(skip_serializing_if = "zootr_cosmetics::season::Pick::is_vanilla")]
    pub season: zootr_cosmetics::season::Pick,
    /// Christmas lights in the towns, whatever the season.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub christmas_lights: bool,
    /// The mods every seed gets, top first: where two change the same
    /// file or line, the higher wins.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<Overlay>,
    /// The custom music folders: songs that join the music pools
    /// (`zootr_cosmetics::audio::custom`). None plays the game's songs alone. Kept
    /// as `music`, which held one folder before several were read.
    #[serde(
        rename = "music",
        deserialize_with = "zootr_cosmetics::audio::custom::saved_folders",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "specta", specta(type = Vec<std::path::PathBuf>))]
    pub music_folders: Vec<std::path::PathBuf>,
    /// The player's N64 ROM, whose instruments play the music packs' N64
    /// sequences (`zootr_cosmetics::audio::n64`). None leaves those songs out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n64_rom: Option<std::path::PathBuf>,
    /// Leave the − menu's Randomizer tab out of every seed's code patch,
    /// for a game whose other mods hook the same − menu. Inverted so the
    /// derived `Default` keeps the tab.
    pub no_randomizer_tab: bool,
}

impl Draft {
    /// What Generate builds with besides the settings: the plando draft,
    /// the mods switched on, the music folders and the tab.
    pub fn extras(&self) -> Extras {
        Extras {
            place: self.place.clone(),
            exclude: self.exclude.clone(),
            overlays: (self.overlays.iter())
                .filter(|o| o.on)
                .map(|o| o.path.clone())
                .collect(),
            music_folders: self.music_folders.clone(),
            n64_rom: self.n64_rom.clone(),
            no_randomizer_tab: self.no_randomizer_tab,
            ..Default::default()
        }
    }

    /// The Colors and Audio panes' drafts, for [`Extras::styled`].
    pub fn drafts(&self) -> Drafts {
        Drafts {
            colors: self.colors.clone(),
            audio: self.audio.clone(),
            season: self.season,
            christmas_lights: self.christmas_lights,
        }
    }

    /// This draft with `other`'s colors, audio, season and lights: what a
    /// started run may still change.
    pub fn restyled(&self, other: &Draft) -> Draft {
        Draft {
            colors: other.colors.clone(),
            audio: other.audio.clone(),
            season: other.season,
            christmas_lights: other.christmas_lights,
            ..self.clone()
        }
    }
}

/// The plando's chest hashes, which a flattened draft hands over as the
/// strings JSON keeps them in rather than as numbers.
fn hashes<'de, D: Deserializer<'de>>(d: D) -> Result<Fixed, D::Error> {
    let raw = BTreeMap::<String, String>::deserialize(d)?;
    (raw.into_iter())
        .map(|(hash, item)| match hash.parse() {
            Ok(hash) => Ok((hash, item)),
            Err(_) => Err(serde::de::Error::custom(format!(
                "{hash} isn't a chest hash"
            ))),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_started_run_takes_only_the_new_looks() {
        let old = Draft {
            no_randomizer_tab: true,
            ..Default::default()
        };
        let new = Draft {
            colors: BTreeMap::from([(
                "FakePalette".into(),
                zootr_cosmetics::colors::Pick::Mode(zootr_cosmetics::colors::Mode::Random),
            )]),
            season: zootr_cosmetics::season::Pick::Winter,
            christmas_lights: true,
            ..Default::default()
        };
        let styled = old.restyled(&new);
        assert_eq!((&styled.colors, styled.season), (&new.colors, new.season));
        assert!(styled.christmas_lights && styled.drafts().christmas_lights);
        assert!(styled.no_randomizer_tab, "the rest stays the old draft's");
    }
}
