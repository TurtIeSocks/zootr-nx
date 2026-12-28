//! What a new game skips with [`Setting::SkipCutscenes`] on: a few cutscenes
//! by name, and each area's, less the scenes a hint is told in.

use std::collections::BTreeSet;

use super::{Setting, Words};
use crate::known::{FlowName, scene};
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

/// Sheik's legend, in Link's first adult scene, and the scene right before
/// it in the same flow.
const LEGEND: &[&FlowName] = &[scene::TIME_TEMPLE_0050, scene::TIME_TEMPLE_0055];

/// Zelda's reveal in the Temple of Time, up to Ganondorf's last word. One
/// chain, so it's kept or cut whole.
const REVEAL: &[&FlowName] = &[
    scene::TIME_TEMPLE_0110,
    scene::TIME_TEMPLE_0115,
    scene::TIME_TEMPLE_0125,
    scene::TIME_TEMPLE_0130,
    scene::TIME_TEMPLE_0135,
];

/// The hints told in a cutscene, and the scenes each keeps. Mido's keeps
/// [`Skip::GreatDeku`]'s instead: skipped, the quest is past the step he
/// speaks at.
const TOLD: [(Setting, &[&FlowName]); 4] = [
    (Setting::AltarHint, LEGEND),
    (Setting::ZeldaLightArrowsHint, REVEAL),
    (Setting::GanondorfHint, REVEAL),
    (Setting::OcarinaOfTimeHint, REVEAL),
];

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
    /// The scenes that play in a skipped area, for a hint told there.
    pub kept: Vec<&'static FlowName>,
}

impl Skips {
    /// What a new game with `on` on skips: nothing, or everything but the
    /// scenes a hint is told in.
    pub fn read(on: &Words) -> Self {
        if !on.has(Setting::SkipCutscenes) {
            return Self::default();
        }
        // By the scenes, as three hints share the reveal.
        let told = |scenes: &&[&'static FlowName]| {
            (TOLD.iter()).any(|(hint, its)| its == scenes && on.has(*hint))
        };
        let kept = [LEGEND, REVEAL].into_iter().filter(told);
        Self {
            great_deku: !on.has(Setting::MidoHint),
            kept: kept.flatten().copied().collect(),
            ..Self::every()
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
            kept: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `on` skips, with Skip Cutscenes on too.
    fn with(on: &[Setting]) -> Skips {
        Skips::read(&Words::of(
            on.iter().copied().chain([Setting::SkipCutscenes]),
        ))
    }

    #[test]
    fn off_skips_nothing_whatever_hint_is_on() {
        assert_eq!(
            Skips::read(&Words::of([Setting::AltarHint])),
            Skips::default()
        );
        assert_eq!(with(&[]), Skips::every());
    }

    #[test]
    fn a_hint_keeps_the_scenes_it_s_told_in_and_no_others() {
        let kept = |scenes: &[&'static FlowName]| Skips {
            kept: scenes.to_vec(),
            ..Skips::every()
        };
        assert_eq!(with(&[Setting::AltarHint]), kept(LEGEND));
        let reveal = [
            Setting::ZeldaLightArrowsHint,
            Setting::GanondorfHint,
            Setting::OcarinaOfTimeHint,
        ];
        for hint in reveal {
            assert_eq!(with(&[hint]), kept(REVEAL), "{hint}");
        }
        assert_eq!(with(&reveal), kept(REVEAL));
        let both = [LEGEND, REVEAL].concat();
        assert_eq!(
            with(&[Setting::GanondorfHint, Setting::AltarHint]),
            kept(&both)
        );
        let mido = Skips {
            great_deku: false,
            ..Skips::every()
        };
        assert_eq!(with(&[Setting::MidoHint]), mido);
        assert_eq!(with(&[Setting::BiggoronHint]), Skips::every());
    }
}
