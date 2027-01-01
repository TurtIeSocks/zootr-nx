//! The Great Fairies section: what the Great Fairies ask.

use crate::prices::Seller;
use crate::settings::{Place, Role, SettingDef, place};

use super::{price_block, SHOPS_GROUP};

pub(crate) const GREAT_FAIRIES_PLACE: Place = place::rows(
    Role::Shuffles,
    SHOPS_GROUP,
    "Great Fairies",
    "What the Great Fairies ask",
);

pub(super) fn defs() -> Vec<SettingDef> {
    price_block(Seller::Fairy)
}
