//! What a new game skips with [`Setting::SkipCutscenes`] on: a few cutscenes
//! by name, and each area's.

use std::collections::BTreeSet;

use super::{Setting, Words};
use crate::typed::words;

words! {
    /// A skip, by the id it had while each was a setting of its own
    /// ([`super::upgrade`]).
    Skip {
        Intro = "skip-intro";
        Saria = "skip-saria";
        Owl = "skip-owl";
        GreatDeku = "skip-great-deku";
        Arrivals = "skip-arrivals";
        // The areas, in `AREAS`' order.
        Kokiri = "skip-kokiri";
        DekuTree = "skip-deku-tree";
        LostWoods = "skip-lost-woods";
        HyruleField = "skip-hyrule-field";
        Castle = "skip-castle";
        LonLon = "skip-lon-lon";
        Kakariko = "skip-kakariko";
        Graveyard = "skip-graveyard";
        DeathMountain = "skip-death-mountain";
        Goron = "skip-goron";
        Dodongo = "skip-dodongo";
        Zora = "skip-zora";
        Jabu = "skip-jabu";
        Lake = "skip-lake";
        Gerudo = "skip-gerudo";
        Colossus = "skip-colossus";
        Time = "skip-time";
        ForestTemple = "skip-forest-temple";
        FireTemple = "skip-fire-temple";
        WaterTemple = "skip-water-temple";
        ShadowTemple = "skip-shadow-temple";
        SpiritTemple = "skip-spirit-temple";
        Ganon = "skip-ganon";
        Songs = "skip-songs";
        Fairies = "skip-fairies";
        Sages = "skip-sages";
        Ending = "skip-ending";
    }
}

impl Skip {
    /// How `zootr cutscenes` prints it.
    pub fn name(self) -> &'static str {
        let name = self.word().strip_prefix("skip-");
        name.expect("a skip's word starts so")
    }
}

/// Each area's skip, and the name prefixes after `Dm_`. `SY` (system
/// events) and `Title` (title screen demos) aren't areas.
// Text: a scene's name is matched against these.
pub const AREAS: [(Skip, &[&str]); 27] = [
    (Skip::Kokiri, &["Kokiri"]),
    (Skip::DekuTree, &["Deku"]),
    (Skip::LostWoods, &["LostWood", "SacredForest"]),
    (Skip::HyruleField, &["HrlField"]),
    (Skip::Castle, &["HrlCastle"]),
    (Skip::LonLon, &["LonLon"]),
    (Skip::Kakariko, &["Kakariko"]),
    (Skip::Graveyard, &["Graveyard"]),
    (Skip::DeathMountain, &["DeathMtTrail", "DeathMtCrater"]),
    (Skip::Goron, &["Goron"]),
    (Skip::Dodongo, &["DodongoCave"]),
    (Skip::Zora, &["ZoraRiver", "Zora", "ZoraFountain"]),
    (Skip::Jabu, &["InsideJabu"]),
    (Skip::Lake, &["LakeHrl"]),
    (Skip::Gerudo, &["GerudoValley", "Gerudo"]),
    (Skip::Colossus, &["DesertColossus"]),
    (Skip::Time, &["TimeTemple"]),
    (Skip::ForestTemple, &["ForestTemple"]),
    (Skip::FireTemple, &["FireTemple"]),
    (Skip::WaterTemple, &["WaterTemple"]),
    (Skip::ShadowTemple, &["ShadowTemple"]),
    (Skip::SpiritTemple, &["SpiritTemple"]),
    (
        Skip::Ganon,
        &["GanonCastle", "InsideGanonCastle", "FinalBattle"],
    ),
    (Skip::Songs, &["MelodyGet"]),
    (Skip::Fairies, &["FairyFountain"]),
    (Skip::Sages, &["Awake", "SageRoom"]),
    (Skip::Ending, &["Ending", "StaffCredit"]),
];

/// The name prefixes after `Dm_`, as in [`AREAS`], whose scenes play
/// whole whatever the setting: the final battle with Ganon, and the ending
/// and the credits past his defeat. Cut, one froze the game past his
/// defeat (maintainer, 2026-12-10), and nothing is left to skip toward.
// Text: read the way AREAS is.
pub const WHOLE: [&str; 3] = ["FinalBattle", "Ending", "StaffCredit"];

/// Which skips are on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skips {
    pub intro: bool,
    pub saria: bool,
    pub owl: bool,
    pub great_deku: bool,
    /// Every area's first-arrival intro, see `arrivals`.
    pub arrivals: bool,
    /// The areas skipped.
    pub areas: BTreeSet<Skip>,
}

impl Skips {
    /// What a new game with `on` on skips: everything or nothing.
    pub fn read(on: &Words) -> Self {
        match on.has(Setting::SkipCutscenes) {
            true => Self::every(),
            false => Self::default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether Learning Songs is skipped.
    pub fn songs(&self) -> bool {
        self.areas.contains(&Skip::Songs)
    }

    /// Whether Ganon's Castle's scenes are skipped, Ganondorf's entrance
    /// among them.
    pub fn ganon(&self) -> bool {
        self.areas.contains(&Skip::Ganon)
    }

    /// Every skip on.
    pub fn every() -> Self {
        Self {
            intro: true,
            saria: true,
            owl: true,
            great_deku: true,
            arrivals: true,
            areas: AREAS.iter().map(|a| a.0).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No hint is told in a scene, so none keeps one.
    #[test]
    fn skip_cutscenes_alone_decides_whatever_hints_are_on() {
        let hints = [
            Setting::AltarHint,
            Setting::SheikLightArrowsHint,
            Setting::OcarinaOfTimeHint,
            Setting::MidoHint,
            Setting::BiggoronHint,
        ];
        assert_eq!(Skips::read(&Words::of(hints)), Skips::default());
        let on = hints.into_iter().chain([Setting::SkipCutscenes]);
        assert_eq!(Skips::read(&Words::of(on)), Skips::every());
    }
}
