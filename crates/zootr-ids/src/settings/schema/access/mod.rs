use crate::settings::SettingDef;

mod areas;
mod entrances;
mod extras;

pub(crate) use areas::AREA_PLACE;
pub(crate) use entrances::ENTRANCES_PLACE;
pub(crate) use extras::EXTRAS_PLACE;

/// What stands open from the start and where doors lead.
pub(crate) const ACCESS_GROUP: &str = "Access";

pub(super) fn access_defs() -> Vec<SettingDef> {
    let mut all = areas::defs();
    all.extend(entrances::defs());
    all.extend(extras::defs());
    all
}
