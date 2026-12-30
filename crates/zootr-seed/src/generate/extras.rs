//! The options only the CLI sets, kept with a seed.

use serde::{Deserialize, Serialize};

use crate::ap_seed::ApSeed;
use crate::game::Release;
use crate::settings::{self, Settings, SettingsVersion};
use crate::shuffle::Fixed;

/// The Colors and Audio panes' drafts, as a seed was asked for. The season
/// is the Colors pane's too.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Drafts {
    #[serde(skip_serializing_if = "crate::colors::Draft::is_empty")]
    pub colors: crate::colors::Draft,
    #[serde(skip_serializing_if = "crate::audio::Draft::is_empty")]
    pub audio: crate::audio::Draft,
    #[serde(skip_serializing_if = "crate::season::Pick::is_vanilla")]
    pub season: crate::season::Pick,
    /// Whether the towns hang Christmas lights: the Colors pane's too.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub christmas_lights: bool,
}

impl Drafts {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Options only the CLI sets. Kept with a seed so it reinstalls the same.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extras {
    /// New-game edits beyond the settings, as `NAME=VALUE`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub defaults: Vec<String>,
    /// Plando: chest hash to item.
    #[serde(skip_serializing_if = "Fixed::is_empty")]
    pub place: Fixed,
    /// The exclusion list: checks by their stable names (`check_names`)
    /// that hold filler only ([`super::exclude`]). Names, so a share code
    /// and a YAML read the same list.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
    /// Where a new game starts, as `MAP/SPOT`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn: Option<String>,
    /// A test course's ladder, as `FROM:TO:STEP`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub course: Option<String>,
    /// A test course's gaps, as `FROM:TO:STEP`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaps: Option<String>,
    /// How far its gaps' landings stand over the deck, in metres.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rise: Option<String>,
    /// Pouch items a new game is handed, by actor.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub give: Vec<String>,
    /// Quest steps the opening moves on, as `CHALLENGE=STEP`, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub progress: Vec<String>,
    /// Placement fields set by hand, as `HASH.PATH=VALUE`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
    /// Dungeon doors pinned by hand, as `DOOR=DUNGEON`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub doors: Vec<String>,
    /// An Archipelago seed: its placements stand in for the shuffle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ap: Option<ApSeed>,
    /// The build the seed is made for, from `shuffle --release`; the
    /// dump's own build without it. Not a setting: within a build every
    /// seed's hook is the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release: Option<Release>,
    /// The colors the seed paints, Random already drawn. Cosmetic: left
    /// out of the share code and the seed's icons ([`Self::cosmetic_free`]).
    #[serde(skip_serializing_if = "crate::colors::Colors::is_empty")]
    pub colors: crate::colors::Colors,
    /// The songs the seed plays, each slot dealt. Cosmetic, as colors are.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub audio: crate::audio::Audio,
    /// The season the world is in, Random drawn. Cosmetic, as colors are.
    #[serde(skip_serializing_if = "crate::season::Season::is_vanilla")]
    pub season: crate::season::Season,
    /// Whether the towns hang Christmas lights. Cosmetic, as colors are.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub christmas_lights: bool,
    /// The colors, music and season as the panes asked for them, Random still
    /// Random: what drift and Reset to Last Seed compare with. Cosmetic,
    /// as colors are.
    #[serde(skip_serializing_if = "Drafts::is_empty")]
    pub drafts: Drafts,
    /// Shuffle nothing, so every check keeps its own item: the CLI's
    /// `--vanilla`, for the harness. Not a setting: the app has no use
    /// for it, and as one it hid every shuffle when it was off (#531).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vanilla: bool,
    /// Keep the moat scene on beaten bosses: a seed from before the stones
    /// brought it ([`crate::settings::boss_moat`]), dealt under that rule.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub boss_moat: bool,
    /// Ask no song at a Closed Door of Time: a seed from between the two
    /// rules ([`crate::settings::songless_door`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub songless_door: bool,
    /// The mods switched on, top first: local folders of files in romfs
    /// layout laid over the seed (`crate::overlay`). Paths on this
    /// machine, so they stay out of the share code, as colors do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<std::path::PathBuf>,
    /// The custom music folders: the player's own songs, which join the
    /// music pools (`crate::audio::custom`). Paths on this machine, so
    /// they stay out of the share code, as mods do. Kept as `music`, which
    /// held one folder before several were read.
    #[serde(
        default,
        rename = "music",
        deserialize_with = "crate::audio::custom::saved_folders",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub music_folders: Vec<std::path::PathBuf>,
    /// The player's N64 ROM, whose instruments play the music folders' N64
    /// sequences. A path on this machine, kept out of the share code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n64_rom: Option<std::path::PathBuf>,
    /// Leave the − menu's Randomizer tab out of the code patch, for a game
    /// whose other mods hook the same − menu. This machine's choice, so it
    /// stays out of the share code, as mods do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_randomizer_tab: bool,
}

impl Extras {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Keeps the rules a seed with `settings`, saved under `from`, was dealt
    /// by and its settings don't say.
    pub fn keep_rules(&mut self, settings: &Settings, from: SettingsVersion) {
        self.boss_moat |= settings::boss_moat(settings, from);
        self.songless_door |= !self.boss_moat && settings::songless_door(settings, from);
    }

    /// These extras without what only changes how the seed looks: what a
    /// share code carries and the seed's icons hash.
    pub fn cosmetic_free(&self) -> Self {
        Self {
            colors: Default::default(),
            audio: Default::default(),
            season: Default::default(),
            christmas_lights: false,
            drafts: Default::default(),
            overlays: vec![],
            music_folders: vec![],
            n64_rom: None,
            no_randomizer_tab: false,
            ..self.clone()
        }
    }

    /// These extras painted and scored as `drafts` asks for `seed`, Random
    /// drawn and the pools dealt, the drafts kept beside them.
    pub fn styled(self, drafts: Drafts, seed: u64) -> anyhow::Result<Self> {
        Ok(Self {
            colors: crate::colors::resolve(&drafts.colors, seed)?,
            audio: crate::audio::resolve(
                &drafts.audio,
                seed,
                &crate::audio::custom::songs(
                    &self.sources_for(&drafts.audio),
                    drafts.audio.n64,
                    drafts.audio.tracks.values(),
                ),
            )?,
            season: crate::season::resolve(drafts.season, seed),
            christmas_lights: drafts.christmas_lights,
            drafts,
            ..self
        })
    }

    /// Where the seed's custom songs come from.
    pub fn sources(&self) -> crate::audio::custom::Sources {
        self.sources_for(&self.drafts.audio)
    }

    fn sources_for(&self, audio: &crate::audio::Draft) -> crate::audio::custom::Sources {
        crate::audio::custom::Sources {
            folders: self.music_folders.clone(),
            rom: self.n64_rom.clone(),
            n64_pools: audio.n64_pools.clone(),
        }
    }

    /// The drafts the seed was asked for. A seed made before they were
    /// kept answers with the colors and music it drew.
    pub fn asked(&self) -> Drafts {
        match self.drafts.is_empty() {
            false => self.drafts.clone(),
            true => Drafts {
                colors: crate::colors::draft(&self.colors),
                audio: crate::audio::draft(&self.audio),
                season: crate::season::draft(self.season),
                christmas_lights: self.christmas_lights,
            },
        }
    }

    /// An Archipelago seed's, with nothing else.
    pub fn ap(ap: ApSeed) -> Self {
        Self {
            ap: Some(ap),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::gamedata::got_flag;
    use crate::known::{field, item, map};

    #[test]
    fn extras_round_trip_and_stay_out_of_plain_seeds() {
        assert_eq!(serde_json::to_string(&Extras::default()).unwrap(), "{}");
        let extras = Extras {
            defaults: vec![format!("{}=true", got_flag(item::BOOMERANG))],
            place: Fixed::from([(u64::MAX, item::HOOKSHOT.to_string())]),
            spawn: Some(format!(
                "{}/{}",
                map::GRAVEYARD_CHILD,
                field::SHADOW_NOCTURNE
            )),
            give: vec![item::GLASS_TRUTH.to_string()],
            release: Some(Release::V100),
            ..Default::default()
        };
        let json = serde_json::to_string(&extras).unwrap();
        assert_eq!(serde_json::from_str::<Extras>(&json).unwrap(), extras);
    }

    #[test]
    fn a_seed_keeps_its_drafts_as_asked_and_an_old_one_answers_with_its_draw() {
        use crate::audio::{Pool, PoolMode};
        use crate::colors::{Mode, Pick};
        use crate::season;
        let drafts = Drafts {
            colors: [("hair".to_string(), Pick::Mode(Mode::Random))].into(),
            audio: crate::audio::Draft {
                pools: [(Pool::Area, PoolMode::Shuffle)].into(),
                ..Default::default()
            },
            season: season::Pick::Random,
            christmas_lights: true,
        };
        let styled = Extras::default().styled(drafts.clone(), 7).unwrap();
        assert!(styled.colors.contains_key("hair"), "Random is drawn");
        assert!(!styled.audio.is_empty(), "the pool is dealt");
        assert_eq!(styled.season, season::resolve(season::Pick::Random, 7));
        assert!(styled.christmas_lights);
        assert_eq!(styled.asked(), drafts, "Random stays Random");
        assert!(styled.cosmetic_free().is_empty(), "the drafts are cosmetic");
        let old = Extras {
            drafts: Drafts::default(),
            ..styled.clone()
        };
        let asked = old.asked();
        assert_eq!(asked.colors, crate::colors::draft(&styled.colors));
        assert_eq!(asked.audio, crate::audio::draft(&styled.audio));
        assert_eq!(asked.season, season::draft(styled.season));
        assert!(asked.christmas_lights);
    }

    /// The music folders as saved: a list, or the one folder or none `music`
    /// held before.
    #[test]
    fn the_folders_read_as_a_list_or_as_one_old_folder() {
        let read = |json: &str| {
            let extras: Extras = serde_json::from_str(json).unwrap();
            extras.music_folders
        };
        assert_eq!(read(r#"{"music": "/a"}"#), [PathBuf::from("/a")]);
        assert_eq!(read(r#"{"music": null}"#), Vec::<PathBuf>::new());
        assert_eq!(read("{}"), Vec::<PathBuf>::new());
        let both = [PathBuf::from("/a"), PathBuf::from("/b")];
        assert_eq!(read(r#"{"music": ["/a", "/b"]}"#), both);
    }
}
