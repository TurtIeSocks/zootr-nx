//! The defaults settings were saved under, and what the first ones held.

use serde::{Deserialize, Serialize};

use crate::settings::difficulty::Percent;
use crate::settings::{Bombchus, DoorOfTime, Scrubs, Setting, Settings};
use crate::starting::Start;
use crate::vocab::Item;

/// Which defaults a file's settings were saved under, kept in the file
/// beside them. A file without one is from before the defaults went
/// vanilla.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SettingsVersion(u32);

impl SettingsVersion {
    /// The randomizer's defaults ([`randomizer_defaults`]).
    pub const RANDOMIZER: Self = Self(1);
    /// Every setting at the game's own behavior.
    pub const VANILLA: Self = Self(2);
    /// Items always shuffle: [`super::SHUFFLE_ITEMS`] is gone.
    pub const SHUFFLED: Self = Self(3);
    /// The bean seller left [`Setting::Merchants`] for [`Setting::Beans`].
    pub const BEANS: Self = Self(4);
    /// The temples' boss keys left [`Setting::Keys`] for [`Setting::BossKeys`].
    pub const BOSS_KEYS: Self = Self(5);
    /// Granny's shop opens early only with [`Setting::EarlyGranny`] on.
    pub const EARLY_GRANNY: Self = Self(6);
    /// [`super::MAGIC_WITH_FIRST_ITEM`] became [`Setting::ShuffleMagicMeter`], off by
    /// default as the game plays.
    pub const MAGIC_METER: Self = Self(7);
    /// What every seed did became settings, off by default:
    /// [`crate::settings::favorites::COMFORTS`].
    pub const COMFORTS: Self = Self(8);
    /// So did Return to Start, the last of them.
    pub const RETURN: Self = Self(9);
    /// The frogs' two heart pieces left [`Setting::NpcGifts`] for [`Setting::Frogs`].
    pub const FROGS: Self = Self(10);
    /// [`Setting::OpenForest`] left adult Mido to [`Setting::OpenForestAdult`].
    pub const FOREST_BY_AGE: Self = Self(11);
    /// A randomizer's ammo comes in packs of one size ([`Setting::PackSizes`]).
    pub const PACKS: Self = Self(12);
    /// Each cutscene's own skip became [`Setting::SkipCutscenes`].
    pub const CUTSCENES: Self = Self(13);
    /// `trick-redeads-no-suns-song` became [`Setting::RedeadsNeedSunsSong`], off
    /// by default.
    pub const REDEADS: Self = Self(14);
    /// The three Spiritual Stones bring Zelda's escape in a randomizer, where
    /// beaten bosses did ([`super::NewGame::boss_moat`]).
    pub const MOAT_STONES: Self = Self(15);
    /// What brings that escape is [`Setting::ChildStoryNeeds`], the bosses by
    /// default, and a Closed Door of Time asks for its song again
    /// ([`super::songless_door`]).
    pub const STORY_NEEDS: Self = Self(16);
    /// Grass dealt every kind of shrub under [`Setting::Grass`]; the tall
    /// ones and Hyrule Field's each took a toggle of their own.
    pub const GRASS_KINDS: Self = Self(17);
    /// A blast counted as breaking a pot, crate, rock, shrub or plant in
    /// every seed; now it waits on Pro's
    /// [`Setting::ExplosivesBreakables`] ([`super::breakables_blast`]).
    pub const EXPLOSIVE_BREAKABLES: Self = Self(18);
    pub const CURRENT: Self = Self::EXPLOSIVE_BREAKABLES;

    /// What a file that names no version was saved under.
    pub fn unwritten() -> Self {
        Self::RANDOMIZER
    }
}

/// A new file's settings are current.
impl Default for SettingsVersion {
    fn default() -> Self {
        Self::CURRENT
    }
}

/// A settings map saved before the vanilla defaults that set nothing, as
/// it loads now: the defaults of its day, and what every seed did.
#[cfg(any(test, feature = "fixture"))]
pub fn before_vanilla() -> Settings {
    let mut settings = Settings::new();
    super::upgrade(&mut settings, SettingsVersion::RANDOMIZER);
    settings
}

/// Every setting the defaults had on before they went vanilla, at its value
/// then. The Randomizer favorite started as these and has changed since, so
/// they're written out here: an old seed takes nothing newer. The hood ran at
/// Link's own speed.
pub(super) fn randomizer_defaults() -> Settings {
    let start = Start::of(&[Item::MasterSword]);
    Settings::from([
        (Setting::Chests, true.into()),
        (Setting::Scrubs, Scrubs::All.into()),
        (Setting::ProgressiveItems, true.into()),
        (Setting::QuietNavi, true.into()),
        (Setting::Menus, true.into()),
        (Setting::NoTutorials, true.into()),
        (Setting::NoPickupTexts, true.into()),
        (Setting::DoorOfTime, DoorOfTime::Open.into()),
        (Setting::Bombchus, Bombchus::Free.into()),
        (Setting::BunnyHoodSpeed, Percent::VANILLA.0.into()),
        (Setting::StartInventory, (&start).into()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ChildStory;

    /// The defaults as they were, to the setting: one the Randomizer
    /// favorite took on since stays out of a seed made before it.
    #[test]
    fn settings_from_before_the_vanilla_defaults_take_only_what_was_on_then() {
        let start = Start::of(&[Item::MasterSword]);
        let want = Settings::from([
            (Setting::Chests, true.into()),
            (Setting::Scrubs, Scrubs::All.into()),
            (Setting::ProgressiveItems, true.into()),
            (Setting::QuietNavi, true.into()),
            // The intro and the area intros were, each a setting then.
            (Setting::SkipCutscenes, true.into()),
            (Setting::Menus, true.into()),
            (Setting::NoTutorials, true.into()),
            (Setting::NoPickupTexts, true.into()),
            (Setting::DoorOfTime, DoorOfTime::Open.into()),
            (Setting::Bombchus, Bombchus::Free.into()),
            (Setting::BunnyHoodSpeed, 100.into()),
            (Setting::StartInventory, (&start).into()),
            // What every seed did, a setting since.
            (Setting::ShuffleMagicMeter, true.into()),
            (Setting::BiggoronNoClock, true.into()),
            (Setting::KeepProgress, true.into()),
            (Setting::KeyColors, true.into()),
            (Setting::MenuCycling, true.into()),
            (Setting::RandomizerTab, true.into()),
            (Setting::ReturnToStart, true.into()),
            (Setting::ChildStoryNeeds, ChildStory::Stones.into()),
            // A blast broke every breakable, before Pro's setting.
            (Setting::ExplosivesBreakables, true.into()),
        ]);
        assert_eq!(before_vanilla(), want);
    }
}
