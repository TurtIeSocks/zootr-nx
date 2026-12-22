//! Favorites: drafts kept by name — a setting set with its plando, its
//! colors and its music. The player's own live in the config, and two come
//! built in.

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use super::{Bombchus, DoorOfTime, DungeonEntrances, Scrubs, Settings, choice_id};
use crate::rules::vocab::Item;
use crate::settings::{Setting, Skip};
use crate::shuffle::Fixed;
use crate::starting;

/// A draft the player keeps by name: its settings, plando, colors and
/// music. Never a test setup or flag edits.
///
/// A pane is `None` when the favorite says nothing about it, which is how a
/// favorite saved before the panes were kept reads, and how a built-in
/// stands. `Some` with nothing in it says "nothing here": the plando
/// clears, the colors go Vanilla, the music goes vanilla.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Favorite {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// When it was saved or last updated, in seconds as History's times.
    pub time: u32,
    pub settings: Settings,
    /// The plando it pins: chest hash to the item it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "specta",
        specta(type = Option<std::collections::BTreeMap<String, String>>)
    )]
    pub place: Option<Fixed>,
    /// The exclusion list it keeps: checks by name that hold filler only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<Vec<String>>,
    /// The colors as the Colors pane asked for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<crate::colors::Draft>,
    /// The music as the Audio pane asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<crate::audio::Draft>,
}

/// A favorite that comes with the app: never stored, renamed, updated or
/// deleted.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct BuiltIn {
    /// What `--favorite` takes, beside the name.
    pub id: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    /// Values over the defaults.
    pub settings: Settings,
}

/// The randomizer's usual setup: every setting the defaults had on before
/// they went vanilla, at that value. A settings map saved before then
/// takes these where it says nothing.
pub fn randomizer() -> Settings {
    let start = starting::Start::of(&[Item::MasterSword]);
    let mut settings = on(&[
        Setting::Chests,
        Setting::ProgressiveItems,
        Setting::ShuffleMagicMeter,
        Setting::QuietNavi,
        Setting::Skip(Skip::Intro),
        Setting::Skip(Skip::Arrivals),
        Setting::EarlyGranny,
        Setting::Menus,
        Setting::NoTutorials,
        Setting::NoPickupTexts,
    ]);
    settings.lay(time_savers());
    settings.lay(on(&COMFORTS));
    settings.extend([
        (Setting::DoorOfTime, choice_id(DoorOfTime::Open).into()),
        (Setting::Bombchus, choice_id(Bombchus::Free).into()),
        (Setting::Scrubs, choice_id(Scrubs::All).into()),
        (Setting::BunnyHoodSpeed, FAVORITE_HOOD_SPEED.into()),
        (
            Setting::StartInventory,
            serde_json::to_value(start).expect("a map"),
        ),
    ]);
    settings
}

/// The Randomizer favorite with `over` laid over it, for a test that needs
/// a shuffle.
#[cfg(any(test, feature = "fixture"))]
pub fn randomizer_and(over: Settings) -> Settings {
    let mut settings = randomizer();
    settings.lay(over);
    settings
}

/// The Bunny Hood's speed in both built-in favorites, in percent.
const FAVORITE_HOOD_SPEED: u32 = 150;

/// Every time saver that's a toggle, on in both built-in favorites.
const TIME_SAVERS: [Setting; 9] = [
    Setting::FastFishing,
    Setting::FishingAnySize,
    Setting::DampeFirstDig,
    Setting::BowlingAllPrizes,
    Setting::MemoryGameOneRound,
    Setting::ChestGameSureWin,
    Setting::TalonOneCucco,
    Setting::BiggoronNoClock,
    Setting::OwlAlwaysFlies,
];

/// Every time saver that counts, at its fewest in both.
const COUNTS: [Setting; 2] = [Setting::AnjuCuccoCount, Setting::BigPoeCount];

/// Every time saver, as both built-in favorites have it.
fn time_savers() -> Settings {
    let mut settings = on(&TIME_SAVERS);
    settings.extend(COUNTS.map(|id| (id, 1.into())));
    settings
}

/// What every seed did before each had a setting, on in both built-in
/// favorites and in settings saved before then ([`super::upgrade`]).
pub(crate) const COMFORTS: [Setting; 5] = [
    Setting::KeepProgress,
    Setting::KeyColors,
    Setting::MenuCycling,
    Setting::RandomizerTab,
    Setting::ReturnToStart,
];

/// Nothing shuffled, with the comfort enhancements and time savers on.
fn vanilla_plus() -> Settings {
    let mut settings = on(&[
        Setting::Skip(Skip::All),
        Setting::QuietNavi,
        Setting::Menus,
        Setting::NoTutorials,
        Setting::NoPickupTexts,
    ]);
    settings.lay(time_savers());
    settings.lay(on(&COMFORTS));
    settings.set(Setting::BunnyHoodSpeed, FAVORITE_HOOD_SPEED);
    settings
}

/// The Randomizer favorite with every entrance shuffle on, Ganon's Castle's
/// door among the dungeons' (total entrance shuffle spec).
fn total_entrances() -> Settings {
    let mut settings = randomizer();
    settings.lay(on(&[
        Setting::ShuffleOverworldEntrances,
        Setting::ShuffleBossEntrances,
        Setting::ShuffleSpawns,
        Setting::ShuffleWarpSongs,
        Setting::ShuffleOwlDrops,
        Setting::MixedEntrancePools,
        Setting::DecoupledEntrances,
    ]));
    let dungeons = choice_id(DungeonEntrances::OnGanon);
    settings.set(Setting::ShuffleDungeonEntrances, dungeons);
    settings
}

/// `ids`, each on.
fn on(ids: &[Setting]) -> Settings {
    ids.iter().map(|&id| (id, true.into())).collect()
}

/// The favorites that come with the app, in the order the list shows them.
pub fn built_in() -> Vec<BuiltIn> {
    vec![
        BuiltIn {
            id: "vanilla-plus",
            name: "Vanilla+",
            note: "Nothing shuffled, with comfort enhancements on",
            settings: vanilla_plus(),
        },
        BuiltIn {
            id: "randomizer",
            name: "Randomizer",
            note: "The randomizer's usual setup",
            settings: randomizer(),
        },
        BuiltIn {
            id: "total-entrances",
            name: "Total entrances",
            note: "The Randomizer favorite with every entrance shuffled",
            settings: total_entrances(),
        },
    ]
}

/// The settings of the favorite called `name`: a built-in by its id or
/// name, else one of `mine` by name, ignoring case either way.
pub fn find(name: &str, mine: &[Favorite]) -> Result<Settings> {
    let built = built_in();
    let found = (built.iter())
        .find(|b| b.id.eq_ignore_ascii_case(name) || b.name.eq_ignore_ascii_case(name))
        .map(|b| &b.settings)
        .or_else(|| {
            (mine.iter())
                .find(|f| f.name.eq_ignore_ascii_case(name))
                .map(|f| &f.settings)
        });
    match found {
        Some(settings) => Ok(settings.clone()),
        None => {
            let names: Vec<&str> = (built.iter().map(|b| b.id))
                .chain(mine.iter().map(|f| f.name.as_str()))
                .collect();
            bail!("no favorite is called {name}: there's {}", names.join(", "))
        }
    }
}

/// Fails when `mine` can't be kept: a name blank, taken twice, or a
/// built-in's, ignoring case.
pub fn check(mine: &[Favorite]) -> Result<()> {
    let taken: Vec<String> = (built_in().iter())
        .flat_map(|b| [b.id, b.name])
        .map(str::to_lowercase)
        .collect();
    let mut seen = Vec::new();
    for f in mine {
        let name = f.name.trim().to_lowercase();
        if name.is_empty() {
            bail!("a favorite needs a name");
        }
        if taken.contains(&name) || seen.contains(&name) {
            bail!("a favorite is already called {}", f.name.trim());
        }
        seen.push(name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Draft as AudioDraft;
    use crate::colors::{Draft as PaletteDraft, Mode, Pick};
    use crate::known::item;
    use crate::settings::{Id, Kind, schema};

    fn mine(name: &str, settings: Settings) -> Favorite {
        Favorite {
            name: name.into(),
            note: String::new(),
            time: 0,
            settings,
            place: None,
            exclude: None,
            colors: None,
            audio: None,
        }
    }

    /// A favorite's own draft, panes named.
    fn draft(name: &str) -> Favorite {
        Favorite {
            place: Some(Fixed::from([(7, item::HOOKSHOT.to_string())])),
            exclude: Some(vec!["KF Fake Chest".into()]),
            colors: Some(PaletteDraft::from([(
                "kokiri-tunic".into(),
                Pick::Mode(Mode::Random),
            )])),
            audio: Some(AudioDraft::default()),
            ..mine(name, Settings::new())
        }
    }

    #[test]
    fn a_favorite_keeps_its_draft_and_an_old_one_says_nothing() {
        let kept = draft("My Run");
        let json = serde_json::to_string(&kept).unwrap();
        assert_eq!(serde_json::from_str::<Favorite>(&json).unwrap(), kept);

        // A favorite saved before the panes were kept says nothing about them.
        let old = serde_json::to_string(&mine("Old", Settings::new())).unwrap();
        assert!(!old.contains("place") && !old.contains("colors"), "{old}");
        assert!(!old.contains("exclude"), "{old}");
        let read: Favorite = serde_json::from_str(&old).unwrap();
        assert_eq!((read.place, read.colors, read.audio), (None, None, None));
        assert_eq!(read.exclude, None);

        // An empty pane is "nothing here", not silence: it clears.
        let cleared: Favorite = serde_json::from_str(
            r#"{"name":"Cleared","time":0,"settings":{},"place":{},"exclude":[],"colors":{},"audio":{}}"#,
        )
        .unwrap();
        assert_eq!(
            (cleared.place, cleared.colors, cleared.audio),
            (
                Some(Fixed::new()),
                Some(PaletteDraft::new()),
                Some(AudioDraft::default())
            )
        );
        assert_eq!(cleared.exclude, Some(vec![]));
    }

    #[test]
    fn every_default_is_vanilla_and_the_randomizer_favorite_differs_from_each() {
        let schema = schema();
        for (id, value) in randomizer().known() {
            let def = schema.iter().find(|d| Id::from(d.id) == id);
            let def = def.unwrap_or_else(|| panic!("no setting {id}"));
            let default = def.kind.default_value();
            assert_ne!(*value, default, "{id}");
        }
        for def in &schema {
            // One on by default does nothing until a setting it needs is
            // picked away from its own vanilla default (the enemy kinds).
            if let Kind::Toggle { default } = def.kind {
                assert!(
                    !default || !def.requires.is_empty(),
                    "{} is on by default",
                    def.id
                );
            }
        }
    }

    #[test]
    fn the_time_savers_are_on_in_both_favorites() {
        // A quest moved on at the start is neither favorite's.
        let moves = |id: Setting| {
            id == Setting::SkipEponaRace || crate::presets::PRESETS.iter().any(|p| p.name == id)
        };
        let savers = (schema().into_iter())
            .filter(|d| d.section == crate::settings::place::TIME_SAVERS.section)
            .filter(|d| !moves(d.id))
            .map(|d| d.id);
        let savers: Vec<Setting> = savers.collect();
        assert!(savers.len() > 1, "{savers:?}");
        for id in savers {
            // A count is on at its fewest.
            let want = match COUNTS.contains(&id) {
                true => 1.into(),
                false => true.into(),
            };
            assert_eq!(randomizer().get(id), Some(&want), "{id}");
            assert_eq!(vanilla_plus().get(id), Some(&want), "{id}");
        }
    }

    #[test]
    fn what_every_seed_did_is_on_in_both_favorites_and_in_older_settings() {
        use crate::settings::upgrade::{SettingsVersion, upgrade};
        let mut older = Settings::from([(Setting::KeyColors, false.into())]);
        upgrade(&mut older, SettingsVersion::MAGIC_METER);
        let mut current = Settings::new();
        upgrade(&mut current, SettingsVersion::CURRENT);
        for id in COMFORTS {
            // A count is on at its fewest.
            let want = match COUNTS.contains(&id) {
                true => 1.into(),
                false => true.into(),
            };
            assert_eq!(randomizer().get(id), Some(&want), "{id}");
            assert_eq!(vanilla_plus().get(id), Some(&want), "{id}");
            let kept = id != Setting::KeyColors;
            assert_eq!(older.get(id), Some(&kept.into()), "{id}");
            assert_eq!(current.get(id), None, "{id}");
        }
    }

    #[test]
    fn every_built_in_value_is_a_setting() {
        let schema = schema();
        for b in built_in() {
            for (id, _) in b.settings.iter() {
                let known = schema.iter().any(|d| d.id.word() == id);
                assert!(known, "{}: {id}", b.name);
            }
        }
    }

    #[test]
    fn a_favorite_is_found_by_id_or_name_ignoring_case() {
        let own = Settings::from([(Setting::Chests, false.into())]);
        let list = [mine("My Run", own.clone())];
        assert_eq!(find("randomizer", &list).unwrap(), randomizer());
        assert_eq!(find("VANILLA+", &list).unwrap(), vanilla_plus());
        assert_eq!(find("my run", &list).unwrap(), own);
        let err = find("nope", &list).unwrap_err().to_string();
        assert!(
            err.contains("vanilla-plus, randomizer, total-entrances, My Run"),
            "{err}"
        );
    }

    #[test]
    fn names_are_unique_ignoring_case_and_never_a_built_ins() {
        let s = Settings::new;
        assert!(check(&[mine("A", s()), mine("B", s())]).is_ok());
        assert!(check(&[mine("A", s()), mine(" a ", s())]).is_err());
        assert!(check(&[mine("randomizer", s())]).is_err());
        assert!(check(&[mine("Vanilla+", s())]).is_err());
        assert!(check(&[mine("  ", s())]).is_err());
    }
}
