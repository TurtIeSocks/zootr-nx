//! The Abilities & Bags section: what Link does or carries only once he
//! finds it.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::POOL_GROUP;

pub(crate) const ABILITIES_PLACE: Place = place::rows(
    Role::Shuffles,
    POOL_GROUP,
    "Abilities & Bags",
    "What Link does or carries only once he finds it",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::ShuffleNutBag,
            ABILITIES_PLACE,
            "Nut Bag",
            "The Small Nut Bag is an item in the pool, and Link holds no Deku Nuts until he finds it. Off, the first nut he picks up brings it, as in the game",
        ),
        settings::toggle(
            Setting::ShuffleStickBag,
            ABILITIES_PLACE,
            "Stick Bag",
            "The Small Stick Bag is an item in the pool, and Link holds no Deku Sticks until he finds it. Off, the first stick he picks up brings it, as in the game",
        ),
        settings::toggle(
            Setting::ShuffleKokiriWallet,
            ABILITIES_PLACE,
            "Kokiri Wallet",
            "The Kokiri Wallet is an item in the pool, and Link holds no rupees until he finds it. Off, a new game starts with it, as in the game",
        ),
        settings::toggle(
            Setting::FullWallets,
            ABILITIES_PLACE,
            "Full Wallets",
            "A new game starts with as many rupees as its wallet holds, and each wallet Link gets arrives full",
        ),
        settings::toggle(
            Setting::ShuffleLift,
            ABILITIES_PLACE,
            "Lifting (Power Bracelet)",
            "The Power Bracelet is an item in the pool, and Link lifts nothing (pots, rocks, crates, bombs) until he finds it or a higher bracelet. Off, he lifts them from the start, as in the game",
        ),
        settings::toggle(
            Setting::ShuffleSwim,
            ABILITIES_PLACE,
            "Swimming (Bronze Scale)",
            "The Bronze Scale is an item in the pool, and Link voids out of deep water until he finds it or a higher scale. Iron Boots on, he sinks and walks as usual. Off, he swims from the start, as in the game",
        ),
        settings::toggle(
            Setting::ShuffleJump,
            ABILITIES_PLACE,
            "Jumping (Progressive Feather)",
            "Kokiri's Feather and Roc's Feather are items in the pool, worn on Link's cap from the Equipment page. With none on, he can't jump, backflip, side hop or jump attack, whichever button does it. Either brings those moves, and Roc's Feather lets him jump again in midair. Running off a ledge still drops him. Off, he has the four moves from the start, as in the remake",
        ),
        settings::toggle(
            Setting::ShuffleMagicMeter,
            ABILITIES_PLACE,
            "Magic Meter",
            "A Magic Meter is an item in the pool, and only it or Doubled Magic turns the magic meter on. Off, the first spell, magic arrow, Lens of Truth or Improved Spin Link finds turns it on, as in the game. With Progressive Items on a Magic Meter joins the pool either way, so the meter always comes before the double",
        ),
    ]
}
