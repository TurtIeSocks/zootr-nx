//! What a new game can skip: every cutscene, a few by name, or an area's.

use std::collections::BTreeSet;

use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};

use crate::typed::words;

words! {
    /// A skip, by its setting's id.
    Skip {
        /// Every one below.
        All = "skip-cutscenes";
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
    /// What `--skip` calls it.
    pub fn name(self) -> &'static str {
        let area = || self.word().strip_prefix("skip-");
        match self {
            Self::All => "all",
            _ => area().expect("a skip's word starts so"),
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.name() == name)
    }
}

/// The skips that aren't an area's, and what `--skip` says of each.
const NAMED: [(Skip, &str); 6] = [
    (Skip::All, "Every cutscene below"),
    (Skip::Intro, "The opening movie and Navi's wake-up"),
    (Skip::Saria, "Saria outside Link's house"),
    (Skip::Owl, "Kaepora Gaebora, rides included"),
    (
        Skip::GreatDeku,
        "The Great Deku Tree's talk and his mouth opening",
    ),
    (
        Skip::Arrivals,
        "The camera pan the first time Link reaches an area",
    ),
];

/// Each area's skip, label, and the name prefixes after `Dm_`. `SY` (system
/// events) and `Title` (title screen demos) aren't areas.
// Text: the command line reads these before a dump is open.
pub const AREAS: [(Skip, &str, &[&str]); 27] = [
    (Skip::Kokiri, "Kokiri Forest", &["Kokiri"]),
    (Skip::DekuTree, "Inside the Deku Tree", &["Deku"]),
    (Skip::LostWoods, "Lost Woods", &["LostWood", "SacredForest"]),
    (Skip::HyruleField, "Hyrule Field", &["HrlField"]),
    (Skip::Castle, "Hyrule Castle and Market", &["HrlCastle"]),
    (Skip::LonLon, "Lon Lon Ranch", &["LonLon"]),
    (Skip::Kakariko, "Kakariko Village", &["Kakariko"]),
    (Skip::Graveyard, "Graveyard", &["Graveyard"]),
    (
        Skip::DeathMountain,
        "Death Mountain",
        &["DeathMtTrail", "DeathMtCrater"],
    ),
    (Skip::Goron, "Goron City", &["Goron"]),
    (Skip::Dodongo, "Dodongo's Cavern", &["DodongoCave"]),
    (
        Skip::Zora,
        "Zora's River, Domain and Fountain",
        &["ZoraRiver", "Zora", "ZoraFountain"],
    ),
    (Skip::Jabu, "Jabu-Jabu's Belly", &["InsideJabu"]),
    (Skip::Lake, "Lake Hylia", &["LakeHrl"]),
    (
        Skip::Gerudo,
        "Gerudo Valley and Fortress",
        &["GerudoValley", "Gerudo"],
    ),
    (Skip::Colossus, "Desert Colossus", &["DesertColossus"]),
    (Skip::Time, "Temple of Time", &["TimeTemple"]),
    (Skip::ForestTemple, "Forest Temple", &["ForestTemple"]),
    (Skip::FireTemple, "Fire Temple", &["FireTemple"]),
    (Skip::WaterTemple, "Water Temple", &["WaterTemple"]),
    (Skip::ShadowTemple, "Shadow Temple", &["ShadowTemple"]),
    (Skip::SpiritTemple, "Spirit Temple", &["SpiritTemple"]),
    (
        Skip::Ganon,
        "Ganon's Castle",
        &["GanonCastle", "InsideGanonCastle", "FinalBattle"],
    ),
    (Skip::Songs, "Learning Songs", &["MelodyGet"]),
    (Skip::Fairies, "Great Fairies", &["FairyFountain"]),
    (Skip::Sages, "Sages", &["Awake", "SageRoom"]),
    (Skip::Ending, "Ending", &["Ending", "StaffCredit"]),
];

/// The name prefixes after `Dm_`, as in [`AREAS`], whose scenes play
/// whole whatever the setting: the final battle with Ganon, and the ending
/// and the credits past his defeat. Cut, one froze the game past his
/// defeat (maintainer, 2026-12-10), and nothing is left to skip toward.
// Text: read the way AREAS is.
pub const WHOLE: [&str; 3] = ["FinalBattle", "Ending", "StaffCredit"];

/// For clap: `--skip`'s names, with what each skips as its help.
pub fn parser() -> impl TypedValueParser<Value = Skip> {
    let areas = AREAS.iter().map(|a| (a.0, a.1));
    let names = (NAMED.into_iter().chain(areas))
        .map(|(skip, help)| PossibleValue::new(skip.name()).help(help));
    PossibleValuesParser::new(names).map(|name| Skip::from_name(&name).expect("a name it offers"))
}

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
    #[cfg(any(test, feature = "fixture"))]
    pub fn every() -> Skips {
        Skips {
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

    #[test]
    fn a_skip_goes_by_its_flag_s_name_too() {
        assert_eq!(Skip::All.name(), "all");
        assert_eq!(Skip::GreatDeku.name(), "great-deku");
        for &skip in Skip::ALL {
            assert_eq!(Skip::from_name(skip.name()), Some(skip));
        }
        assert_eq!(Skip::from_name("cutscenes"), None);
    }

    #[test]
    fn every_skip_has_a_line_of_help_once() {
        let listed: Vec<Skip> = (NAMED.iter().map(|n| n.0))
            .chain(AREAS.iter().map(|a| a.0))
            .collect();
        assert_eq!(listed, Skip::ALL);
    }
}
