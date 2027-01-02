//! The Enemy Souls section: whose souls are in the pool. Which foes each
//! toggle covers is `foes`'.

use crate::settings::{Place, Role, Setting, SettingDef, place, schema};

use super::POOL_GROUP;

pub const ENEMY_SOULS_PLACE: Place = place::rows(
    Role::Rules,
    POOL_GROUP,
    "Enemy Souls",
    "Whose souls are in the pool. Until Link holds its soul, an enemy is a grey stone statue, or not there at all. Whatever waits on beating it waits for the soul",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        schema::toggle(
            Setting::EnemySoulsSmall,
            ENEMY_SOULS_PLACE,
            "Enemy Souls: Small Enemies",
            "The Keese, Guays, Skulltulas, Skullwalltulas, Gold Skulltulas, Tektites, Deku Babas, Deku Scrubs that fight, Leevers, Octoroks, Shaboms, Bubbles, Stalchildren, Poes, Spikes, Shell Blades, Stingers, Biri, Bari, Tailpasarans, Baby Dodongos, Parasitic Tentacles and the Deku Tree's Gohma eggs. They're small in a fight, not in the seed: Skulltulas and Keese hold back the most checks of any enemy",
        ),
        schema::toggle(
            Setting::EnemySoulsTough,
            ENEMY_SOULS_PLACE,
            "Enemy Souls: Tough Enemies",
            "The Stalfos, Wolfos, Lizalfos, Dinolfos, ReDeads, Gibdos, Like Likes, Iron Knuckles, Freezards, Torch Slugs, Dodongos, Peahats, Moblins, Wallmasters, Floormasters, Armos, Anubis and Beamos. Nabooru's Iron Knuckle waits for Nabooru's soul instead",
        ),
        schema::toggle(
            Setting::EnemySoulsMiniBosses,
            ENEMY_SOULS_PLACE,
            "Enemy Souls: Mini-Bosses",
            "Dark Link, Big Octo, the Flare Dancers, Dead Hand, the Poe Sisters and the Gerudo thieves. No thief comes to a carpenter's cell without theirs, so the cell stays locked",
        ),
    ]
}
