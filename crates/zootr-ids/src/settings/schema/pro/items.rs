//! The Pro sections for the items logic can do without: each item's own
//! toggle, then a row for every place that asks it.

use crate::settings::{self, Place, Role, SettingDef, TrickItem, place, tricks};

use super::PRO_GROUP;

pub(crate) const LENS_OF_TRUTH_PLACE: Place = place::rows(
    Role::Extras,
    PRO_GROUP,
    "Lens of Truth",
    "Places logic expects Link through without the Lens of Truth, all off by default",
);
pub(crate) const GORON_TUNIC_PLACE: Place = place::rows(
    Role::Extras,
    PRO_GROUP,
    "Goron Tunic",
    "Hot places logic expects Link through on the heat timer, all off by default",
);
pub(crate) const ZORA_TUNIC_PLACE: Place = place::rows(
    Role::Extras,
    PRO_GROUP,
    "Zora Tunic",
    "Underwater places logic expects Link through on the drowning timer, all off by default",
);

/// Each item's rows, in the order [`tricks::ITEMS`] lists them, which is the
/// order their sections show.
pub(super) fn defs() -> Vec<SettingDef> {
    (tricks::ITEMS.iter()).flat_map(spared_defs).collect()
}

/// `item`'s own toggle, then each place's, which it turns on.
fn spared_defs(item: &'static TrickItem) -> impl Iterator<Item = SettingDef> {
    let everywhere = settings::toggle(item.everywhere, item.section, item.label, item.about);
    let places = item.places().map(|at| SettingDef {
        parent: Some(item.everywhere),
        ..settings::toggle(at.setting(), item.section, at.label(), at.about())
    });
    [everywhere].into_iter().chain(places)
}
