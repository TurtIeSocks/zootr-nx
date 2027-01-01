//! The Scrubs section: what Business Scrubs sell and ask.

use crate::prices::Seller;
use crate::settings::{self, Place, Role, Scrubs, Setting, SettingDef, place, schema};

use super::{SHOPS_GROUP, price_block};

pub(crate) const SCRUBS_PLACE: Place = place::rows(
    Role::Shuffles,
    SHOPS_GROUP,
    "Scrubs",
    "What Business Scrubs sell and ask",
);

pub(super) fn defs() -> Vec<SettingDef> {
    let mut defs = vec![schema::base(
        settings::choice(
            Setting::Scrubs,
            SCRUBS_PLACE,
            "Business Scrubs",
            "Which Business Scrubs outside the Dream World sell a check once. One-Time Only: the ones that sell once in the vanilla game, the bag upgrades and the heart pieces. All: every one, and those that sold ammo on repeat sell their one item and leave",
            Scrubs::label,
        ),
        Scrubs::Off,
    )
        .all_at(Scrubs::All)];
    defs.extend(price_block(Seller::Scrub));
    defs
}
