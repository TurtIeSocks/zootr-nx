//! The Inventory panel: what a new game starts with.

use crate::settings::{Place, SettingDef};

mod start;
pub(crate) use start::START_PLACE;

/// What a new save starts holding or having done.
pub(crate) const INVENTORY_GROUP: &str = "Inventory";

/// The panel's one section.
pub(crate) const SECTIONS: [Place; 1] = [START_PLACE];

pub(super) fn defs() -> Vec<SettingDef> {
    start::defs()
}
