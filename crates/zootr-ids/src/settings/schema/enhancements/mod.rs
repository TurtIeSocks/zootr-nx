//! The Enhancements panel: comfort, time savers, gameplay and resource
//! drops.

use crate::settings::{Place, SettingDef};

mod comfort;
mod gameplay;
mod resource_drops;
mod time_savers;
pub(crate) use comfort::COMFORT_PLACE;
pub(crate) use gameplay::GAMEPLAY_PLACE;
pub(crate) use resource_drops::RESOURCE_DROPS_PLACE;

pub(crate) use time_savers::TIME_SAVERS_PLACE;

/// Changes to how Link plays and what plays out: nothing shuffled, nothing
/// opened.
pub(crate) const ENHANCEMENTS_GROUP: &str = "Enhancements";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 4] = [
    COMFORT_PLACE,
    TIME_SAVERS_PLACE,
    GAMEPLAY_PLACE,
    RESOURCE_DROPS_PLACE,
];

pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = comfort::defs();
    all.extend(time_savers::defs());
    all.extend(gameplay::defs());
    all.extend(resource_drops::defs());
    all
}
