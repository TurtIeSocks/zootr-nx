//! Whether enemies shuffle, and how the draw picks. Which actors a kind
//! stands for is `holders::enemies`'s.

use crate::settings::{
    self, Enemies, EnemyOdds, Place, Requires, Role, Setting, SettingDef, place, schema,
};

use super::ENEMIES_GROUP;

pub(crate) const ENEMIES_PLACE: Place = place::rows(
    Role::Shuffles,
    ENEMIES_GROUP,
    "Enemies",
    "Which enemy stands where",
);

/// Every enemy kind the draw can take, its toggle and its label.
pub const ENEMY_KINDS: [(Setting, &str); 36] = [
    (Setting::EnemyStalfos, "Stalfos"),
    (Setting::EnemyRedead, "ReDead"),
    (Setting::EnemyGibdo, "Gibdo"),
    (Setting::EnemyWolfos, "Wolfos"),
    (Setting::EnemyMoblin, "Moblin"),
    (Setting::EnemyDodongo, "Dodongo"),
    (Setting::EnemyBabyDodongo, "Baby Dodongo"),
    (Setting::EnemyDinolfos, "Dinolfos"),
    (Setting::EnemyLizalfos, "Lizalfos"),
    (Setting::EnemyIronKnuckle, "Iron Knuckle"),
    (Setting::EnemyDarkLink, "Dark Link"),
    (Setting::EnemyLikeLike, "Like Like"),
    (Setting::EnemyFloormaster, "Floormaster"),
    (Setting::EnemyArmos, "Armos"),
    (Setting::EnemyAnubis, "Anubis"),
    (Setting::EnemyBeamos, "Beamos"),
    (Setting::EnemyFreezard, "Freezard"),
    (Setting::EnemyLeever, "Leever"),
    (Setting::EnemyTektite, "Tektite"),
    (Setting::EnemyDekuBaba, "Deku Baba"),
    (Setting::EnemyTorchSlug, "Torch Slug"),
    (Setting::EnemyTailpasaran, "Tailpasaran"),
    (Setting::EnemySpike, "Spike"),
    (Setting::EnemyKeese, "Keese"),
    (Setting::EnemyGuay, "Guay"),
    (Setting::EnemyBubble, "Bubble"),
    (Setting::EnemyShabom, "Shabom"),
    (Setting::EnemyPeahat, "Peahat"),
    (Setting::EnemyPoe, "Poe"),
    (Setting::EnemyBiri, "Biri"),
    (Setting::EnemyBari, "Bari"),
    (Setting::EnemySkulltula, "Skulltula"),
    (Setting::EnemySkullwalltula, "Skullwalltula"),
    (Setting::EnemyOctorok, "Octorok"),
    (Setting::EnemyStinger, "Stinger"),
    (Setting::EnemyShellBlade, "Shell Blade"),
];

/// Which enemies stand where.
pub(super) fn defs() -> Vec<SettingDef> {
    let shuffled = || Requires::not(Enemies::Vanilla);
    // Not ready for players yet: the app shows them with developer tools.
    vec![
        settings::experimental(schema::base(
            settings::choice(
                Setting::Enemies,
                ENEMIES_PLACE,
                "Shuffle Enemies",
                "Which kind of enemy stands at each spot. Shuffled gives each enemy's spot a kind drawn from the seed, of its habitat: one on the ground or in the air, on a wall, or in water. Bosses, Gold Skulltulas and scrubs stay put. An enemy that drops a check still changes kind, and its check and its switch stay with its spot. With Enemy Drops: Small on, the ones over water keep their kinds. Where beating enemies opens something or drops a check, logic asks for what beats the ones drawn there",
                Enemies::label,
            ),
            Enemies::Vanilla,
        ))
        .all_at(Enemies::Shuffled),
        settings::experimental(settings::any_of(
            &[shuffled()],
            settings::choice(
                Setting::EnemyOdds,
                ENEMIES_PLACE,
                "Enemy Odds",
                "Weighted draws each kind as often as the game places it, so Iron Knuckles stay rare. Uniform draws every kind left on as often as any other",
                EnemyOdds::label,
            ),
        )),
    ]
}
