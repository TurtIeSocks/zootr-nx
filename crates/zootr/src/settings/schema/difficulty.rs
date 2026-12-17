//! The Difficulty section: how hard the fights are.

use super::*;

/// Three picks, each vanilla at 1x.
pub(super) fn difficulty_defs() -> Vec<SettingDef> {
    vec![
        experimental(base(
            choice(
                DAMAGE_MULTIPLIER,
                place::DIFFICULTY,
                "Damage Multiplier",
                "How much harder enemies and traps hit Link. Falls and heat stay the same. One-Hit KO: any health he loses is all of it, so a fall, deep water he can't swim in, heat and every other hazard kill too. A fairy in a bottle still saves him",
                DamageMultiplier::label,
            ),
            DamageMultiplier::One,
        )),
        experimental(base(
            choice(
                ENEMY_HEALTH,
                place::DIFFICULTY,
                "Enemy Health",
                "How much health enemies have, mini-bosses and Gold Skulltulas included. Dungeon bosses keep theirs, and Dark Link always has as much as Link",
                EnemyHealth::label,
            ),
            EnemyHealth::One,
        )),
        experimental(base(
            choice(
                ENEMY_SPEED,
                place::DIFFICULTY,
                "Enemy Speed",
                "Enemies move faster, and a few also attack sooner. Dungeon bosses keep their pace",
                EnemySpeed::label,
            ),
            EnemySpeed::One,
        )),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_difficulty_settings_are_experimental_and_vanilla() {
        let defs: Vec<_> = (schema().into_iter())
            .filter(|d| d.section == place::DIFFICULTY.section)
            .collect();
        let ids: Vec<_> = defs.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, [DAMAGE_MULTIPLIER, ENEMY_HEALTH, ENEMY_SPEED]);
        for d in &defs {
            assert!(d.experimental, "{}", d.id);
            assert_eq!(d.group, place::DIFFICULTY.group, "{}", d.id);
            assert_eq!(d.kind.default_value(), "1x", "{}", d.id);
        }
        let new_game = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        assert_eq!(new_game.difficulty, Difficulty::default());
    }

    #[test]
    fn each_pick_reaches_the_seed() {
        let picks = [
            (DAMAGE_MULTIPLIER, "ohko"),
            (ENEMY_HEALTH, "1/2x"),
            (ENEMY_SPEED, "1.5x"),
        ];
        let settings = picks.map(|(id, v)| (id.to_owned(), v.into())).into();
        let picked = Difficulty {
            damage: DamageMultiplier::OneHitKo,
            health: EnemyHealth::Half,
            speed: EnemySpeed::OneAndHalf,
        };
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(new_game.difficulty, picked);
    }
}
