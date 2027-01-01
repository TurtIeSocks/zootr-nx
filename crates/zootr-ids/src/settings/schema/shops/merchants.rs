//! The Merchants section: what people who sell one thing sell and ask.

use crate::prices::Seller;
use crate::settings::{
    self, Beans, Item, Place, Requires, Role, Setting, SettingDef, place, schema,
};

use super::{SHOPS_GROUP, price_block};

pub(crate) const MERCHANTS_PLACE: Place = place::rows(
    Role::Shuffles,
    SHOPS_GROUP,
    "Merchants",
    "What people who sell one thing sell and ask",
);

pub(super) fn defs() -> Vec<SettingDef> {
    let mut defs = vec![
        settings::toggle(
            Setting::Merchants,
            MERCHANTS_PLACE,
            "Merchants",
            "People who sell one thing sell a check once: Medigoron's Giant's Knife, the carpet merchant's Bombchus and Granny's Blue Potion. Granny's check needs no bottle. Bombchus and Blue Potions stay on sale after that",
        ),
        settings::requires(
            Setting::Merchants,
            settings::toggle(
                Setting::EarlyGranny,
                MERCHANTS_PLACE,
                "Early Granny's Shop",
                "Granny's shop opens from the start. Off, it opens as in the game, once Fado takes the Odd Powder",
            ),
        ),
        schema::base(
            settings::choice(
                Setting::Beans,
                MERCHANTS_PLACE,
                "Beans",
                "On, the bean seller's first sale is a check and a pack of ten Magic Beans is in the pool. He's sold out after it. Off, he sells them one at a time, less any Link starts with",
                Beans::label,
            ),
            Beans::Vanilla,
        )
        .all_at(Beans::Shuffled),
        settings::any_of(
            &[
                Requires::not(Beans::Vanilla),
                Requires::holds(Item::MagicBeans),
            ],
            settings::toggle(
                Setting::PlantBeans,
                MERCHANTS_PLACE,
                "Plant Beans",
                "Every soft soil is planted for Link: once he gets the pack with Beans shuffled, else from the start with starting beans. The beans he holds stay his",
            ),
        ),
    ];
    defs.extend(price_block(Seller::Merchant));
    defs
}
