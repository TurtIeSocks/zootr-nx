//! The Shops section: what the eight shops sell and ask.

use crate::prices::Seller;
use crate::settings::{self, Place, Role, Setting, SettingDef, ShopSlots, place, schema};

use super::{SHOPS_GROUP, price_block};

pub(crate) const SHOPS_PLACE: Place = place::rows(
    Role::Shuffles,
    SHOPS_GROUP,
    "Shops",
    "What the eight shops sell and ask",
);

pub(super) fn defs() -> Vec<SettingDef> {
    let mut defs = vec![
        schema::toggle(
            Setting::Shopsanity,
            SHOPS_PLACE,
            "Shopsanity",
            "Shelf slots in the eight shops sell checks, each once, at the price Shop Prices says. One over 200 rupees needs a bigger wallet in logic",
        ),
        settings::requires(
            Setting::Shopsanity,
            schema::choice(
                Setting::ShopSlots,
                SHOPS_PLACE,
                "Shop Slots",
                "How many slots of each shop sell a check with Shopsanity on. The rest sell what they always did. Random rolls 1 to 8 for each shop from the seed",
                ShopSlots::label,
            ),
        )
        .all_at(ShopSlots::Eight),
    ];
    defs.extend(price_block(Seller::Shop));
    defs.push(schema::toggle(
        Setting::GateShopShields,
        SHOPS_PLACE,
        "Gate Shop Shields & Tunics",
        "A shop's own Deku Shield, Hylian Shield, Goron Tunic and Zora Tunic stay off sale until Link holds that item from somewhere else",
    ));
    defs
}
