//! The Pool section: items that join the pool or change how it gives them.

use crate::settings::{
    self, Bombchus, IceTrapNames, IceTraps, Place, Role, Setting, SettingDef, place, schema,
};

use super::POOL_GROUP;

pub(crate) const POOL_PLACE: Place = place::rows(
    Role::Shuffles,
    POOL_GROUP,
    "Pool",
    "Items that join the pool or change how it gives them",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::ProgressiveItems,
            POOL_PLACE,
            "Progressive Items",
            "Upgrade chests and gifts give the next level Link doesn't have: Hookshot then Longshot, the Goron Bracelet then Silver and Gold Gauntlets, Silver then Gold Scale, Fairy Ocarina then Time, and each bag, quiver and wallet up a size",
        ),
        schema::base(
            settings::choice(
                Setting::Bombchus,
                POOL_PLACE,
                "Bombchus",
                "What caps the Bombchus Link holds. The bomb bag's, as in the game. Their own cap of 40, so they open the same checks bombs do without waiting on the bag. Or three Bombchu Bags in the pool, holding 20, 30 and 40, and none until the first",
                Bombchus::label,
            ),
            Bombchus::BombBag,
        )
        .all_at(Bombchus::Bag),
        settings::toggle(
            Setting::ShuffleMasks,
            POOL_PLACE,
            "Masks",
            "The eight masks are items in the pool, less any Link starts with, and the Happy Mask Shop is sold out, its keeper gone. Off, the shop lends them in order, as in the game",
        ),
        settings::choice(
            Setting::IceTraps,
            POOL_PLACE,
            "Ice Traps",
            "Swaps junk (rupees, ammo, recovery hearts) for ice traps. Each looks like an item logic needs until Link gets it, then says FOOL! and freezes him",
            IceTraps::label,
        )
        .all_at(IceTraps::Some),
        settings::unless(
            IceTraps::Off,
            settings::choice(
                Setting::IceTrapNames,
                POOL_PLACE,
                "Ice Trap Names",
                "What a disguised trap is called on a shop's shelf and in a scrub's offer. Similar swaps one word for a look-alike from the game's own text (Hoot for Hook); Misspelled changes one vowel; Identical keeps its disguise's name; Revealed says Ice Trap",
                IceTrapNames::label,
            ),
        ),
    ]
}
