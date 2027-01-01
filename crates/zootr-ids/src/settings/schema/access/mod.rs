//! The Access panel: area access, entrances and extras.

use crate::settings::{Place, SettingDef};

mod areas;
mod entrances;
mod extras;
pub(crate) use areas::AREA_PLACE;
pub(crate) use entrances::ENTRANCES_PLACE;
pub(crate) use extras::EXTRAS_PLACE;

/// What stands open from the start and where doors lead.
pub(crate) const ACCESS_GROUP: &str = "Access";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 3] = [AREA_PLACE, ENTRANCES_PLACE, EXTRAS_PLACE];

pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = areas::defs();
    all.extend(entrances::defs());
    all.extend(extras::defs());
    all
}
