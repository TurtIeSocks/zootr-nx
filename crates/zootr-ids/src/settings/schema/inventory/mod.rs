use crate::settings::SettingDef;

mod start;

pub(crate) use start::START_PLACE;

/// What a new save starts holding or having done.
pub(crate) const INVENTORY_GROUP: &str = "Inventory";

pub(super) fn inventory_defs() -> Vec<SettingDef> {
    start::defs()
}
