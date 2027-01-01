//! The favorites that come with the app. The player's own are the config's
//! (`config::favorites`).

use serde::Serialize;

use super::{
    AdultStory, Bombchus, BossEntrances, ChildStory, DoorOfTime, DungeonEntrances, Scrubs, Settings,
};
use crate::settings::Setting;
use crate::starting;
use crate::vocab::Item;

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

/// The randomizer's usual setup. It's free to change: settings saved while
/// these were the defaults take the ones of their day ([`super::upgrade`]).
pub fn randomizer() -> Settings {
    let start = starting::Start::of(&[Item::MasterSword]);
    let mut settings = on(&[
        Setting::Chests,
        Setting::ProgressiveItems,
        Setting::ShuffleMagicMeter,
        Setting::QuietNavi,
        Setting::SkipCutscenes,
        Setting::EarlyGranny,
        Setting::Menus,
        Setting::NoTutorials,
        Setting::NoPickupTexts,
    ]);
    settings.lay(time_savers());
    settings.lay(on(&COMFORTS));
    settings.extend([
        (Setting::DoorOfTime, DoorOfTime::Open.into()),
        (Setting::ChildStoryNeeds, ChildStory::Stones.into()),
        (Setting::AdultStoryNeeds, AdultStory::Medallions.into()),
        (Setting::Bombchus, Bombchus::Free.into()),
        (Setting::Scrubs, Scrubs::All.into()),
        (Setting::BunnyHoodSpeed, FAVORITE_HOOD_SPEED.into()),
        (Setting::StartInventory, (&start).into()),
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
const TIME_SAVERS: [Setting; 11] = [
    Setting::FastFishing,
    Setting::FishingAnySize,
    Setting::DampeFirstDig,
    Setting::BowlingAllPrizes,
    Setting::MemoryGameOneRound,
    Setting::FastTheater,
    Setting::FastSongs,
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
pub const COMFORTS: [Setting; 5] = [
    Setting::KeepProgress,
    Setting::KeyColors,
    Setting::MenuCycling,
    Setting::RandomizerTab,
    Setting::ReturnToStart,
];

/// Nothing shuffled, with the comfort enhancements and time savers on.
pub fn vanilla_plus() -> Settings {
    let mut settings = on(&[
        Setting::SkipCutscenes,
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
        Setting::ShuffleInteriorEntrances,
        Setting::ShuffleGrottoEntrances,
        Setting::ShuffleSpawns,
        Setting::ShuffleWarpSongs,
        Setting::ShuffleOwlDrops,
        Setting::MixedEntrancePools,
        Setting::DecoupledEntrances,
    ]));
    settings.set(Setting::ShuffleDungeonEntrances, DungeonEntrances::OnGanon);
    settings.set(Setting::ShuffleBossEntrances, BossEntrances::On);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Id, Kind, schema};

    #[test]
    fn every_default_is_vanilla_and_the_randomizer_favorite_differs_from_each() {
        let schema = schema();
        for (id, value) in randomizer().known() {
            let def = schema.iter().find(|d| Id::from(d.id) == id);
            let def = def.unwrap_or_else(|| panic!("no setting {id}"));
            let default = def.kind.default_value();
            assert_ne!(*value, default, "{id}");
        }
        for def in schema {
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
        let moves = |id| [Setting::SkipEponaRace, Setting::MaskQuestDone].contains(&id);
        let savers = (schema().iter())
            .filter(|d| d.section == crate::settings::schema::TIME_SAVERS_PLACE.section)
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
        let want = true.into();
        for id in COMFORTS {
            assert_eq!(randomizer().get(id), Some(&want), "{id}");
            assert_eq!(vanilla_plus().get(id), Some(&want), "{id}");
            let kept = id != Setting::KeyColors;
            assert_eq!(older.get(id), Some(&kept.into()), "{id}");
            assert_eq!(current.get(id), None, "{id}");
        }
    }

    #[test]
    fn every_built_in_value_is_one_its_setting_takes() {
        let schema = schema();
        for b in built_in() {
            for (id, value) in b.settings.iter() {
                let def = schema.iter().find(|d| d.id.word() == id);
                let def = def.unwrap_or_else(|| panic!("{}: no setting {id}", b.name));
                // A value of the wrong kind reads as the default.
                let taken = match &def.kind {
                    Kind::Toggle { .. } => value.is_boolean(),
                    Kind::Choice { options, .. } => {
                        options.iter().any(|o| value.as_str() == Some(&*o.id))
                    }
                    Kind::Number { .. } => value.is_i64(),
                    Kind::Goal { .. } => value.is_string(),
                    Kind::Inventory { .. } => true,
                };
                assert!(taken, "{}: {id} doesn't take {value}", b.name);
            }
        }
    }
}
