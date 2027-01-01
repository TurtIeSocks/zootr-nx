//! The Enemy Drops section: whose first defeat gives a check.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::SHUFFLES_GROUP;

pub(crate) const ENEMY_DROPS_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "Enemy Drops",
    "Whose first defeat gives a check. A Triforce piece floats over an enemy that holds one until Link picks up what it dropped",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::EnemyDropsSmall,
            ENEMY_DROPS_PLACE,
            "Enemy Drops: Small",
            "Baby Dodongos, Baris, Biris, Bubbles, Deku Babas, Guays, Keese, Leevers, Mad Scrubs, Octoroks, Parasitic Tentacles, Poes (but not Big Poes), Shaboms, Shell Blades, Skulltulas, Skullwalltulas, Spikes, Stingers, Tailpasarans and Tektites",
        ),
        settings::toggle(
            Setting::EnemyDropsTough,
            ENEMY_DROPS_PLACE,
            "Enemy Drops: Tough",
            "Anubises, Armos, Beamos, Dinolfos, Dodongos, Floormasters, Freezards, Gibdos, Iron Knuckles, Like Likes, Lizalfos, Moblins, Peahats, ReDeads, Stalfos, Torch Slugs, Wallmasters and Wolfos",
        ),
        settings::toggle(
            Setting::EnemyDropsMiniBosses,
            ENEMY_DROPS_PLACE,
            "Enemy Drops: Mini-Bosses",
            "Dark Link, Big Octo, the two Flare Dancers, the two Dead Hands and the four Poe Sisters",
        ),
    ]
}
