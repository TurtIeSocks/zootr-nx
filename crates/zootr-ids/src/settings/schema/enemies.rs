//! The Enemies sections: whether enemies shuffle, and the kinds they draw
//! from. Which actors a kind stands for is `holders::enemies`'s.

use super::*;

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

/// Which enemies stand where, and the kinds Shuffled draws.
pub(super) fn enemy_defs() -> Vec<SettingDef> {
    let shuffled = || Requires::not(Enemies::Vanilla);
    // Not ready for players yet: the app shows them with developer tools.
    let mut defs = vec![
        experimental(base(
            choice(
                Setting::Enemies,
                place::ENEMIES,
                "Shuffle Enemies",
                "Which kind of enemy stands at each spot. Shuffled gives each enemy's spot a kind drawn from the seed, of its habitat: one on the ground or in the air, on a wall, or in water. Bosses, Gold Skulltulas and scrubs stay put. An enemy that drops a check still changes kind, and its check and its switch stay with its spot. With Enemy Drops: Small on, the ones over water keep their kinds. Where beating enemies opens something or drops a check, logic asks for what beats the ones drawn there",
                Enemies::label,
            ),
            Enemies::Vanilla,
        )),
        experimental(any_of(
            &[shuffled()],
            choice(
                Setting::EnemyOdds,
                place::ENEMIES,
                "Enemy Odds",
                "Weighted draws each kind as often as the game places it, so Iron Knuckles stay rare. Uniform draws every kind left on as often as any other",
                EnemyOdds::label,
            ),
        )),
    ];
    let kinds = ENEMY_KINDS.iter().map(|&(id, label)| {
        let def = toggle(id, place::ENEMY_KINDS, label, place::ENEMY_KINDS.about);
        experimental(any_of(
            &[shuffled()],
            SettingDef {
                kind: Kind::Toggle { default: true },
                ..def
            },
        ))
    });
    defs.extend(kinds);
    defs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The enemy randomizer isn't ready for players: each of its settings
    /// shows only with developer tools, and a seed keeps its enemies
    /// unless one is picked.
    #[test]
    fn the_enemies_settings_are_experimental_and_vanilla() {
        let defs = enemy_defs();
        assert_eq!(defs.len(), 2 + ENEMY_KINDS.len());
        assert!(
            defs.iter().all(|d| d.experimental),
            "every one experimental"
        );
        let vanilla = Enemies::Vanilla.word();
        assert!(matches!(&defs[0].kind, Kind::Choice { default, .. } if *default == vanilla));
    }
}
