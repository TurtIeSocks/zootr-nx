//! The Pro panel: the Lens of Truth, the Goron and Zora tunics, tricks, and
//! explosives.

use crate::settings::{Place, SettingDef};

mod explosives;
mod items;
mod tricks;

pub(crate) use explosives::EXPLOSIVES_PLACE;
pub(crate) use items::{GORON_TUNIC_PLACE, LENS_OF_TRUTH_PLACE, ZORA_TUNIC_PLACE};
pub(crate) use tricks::TRICKS_PLACE;

/// Tricks a seasoned player does that logic leaves out by default.
pub(crate) const PRO_GROUP: &str = "Pro";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 5] = [
    LENS_OF_TRUTH_PLACE,
    GORON_TUNIC_PLACE,
    ZORA_TUNIC_PLACE,
    TRICKS_PLACE,
    EXPLOSIVES_PLACE,
];

pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = items::defs();
    all.extend(tricks::defs());
    all.extend(explosives::defs());
    all
}
