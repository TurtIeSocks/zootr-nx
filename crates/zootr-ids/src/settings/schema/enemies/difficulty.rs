//! The Difficulty section: how hard the fights are.

use crate::settings::{self, Percent, Place, Role, Setting, SettingDef, place};

use super::ENEMIES_GROUP;

pub(crate) const DIFFICULTY_PLACE: Place = place::rows(
    Role::Extras,
    ENEMIES_GROUP,
    "Difficulty",
    "How hard fights are. 100% is vanilla",
);

/// One-Hit KO and three sliders, each vanilla at 100%.
pub(super) fn defs() -> Vec<SettingDef> {
    let percent = |id, label, description, range| {
        let vanilla = Percent::VANILLA.0;
        settings::experimental(settings::number(
            id,
            DIFFICULTY_PLACE,
            label,
            description,
            range,
            vanilla,
        ))
    };
    vec![
        settings::experimental(settings::toggle(
            Setting::OneHitKo,
            DIFFICULTY_PLACE,
            "One-Hit KO",
            "Any health Link loses is all of it, so a fall, deep water he can't swim in, heat and every other hazard kill too. A fairy in a bottle still saves him",
        )),
        percent(
            Setting::DamageMultiplier,
            "Damage to Link %",
            "How hard enemies and traps hit Link. 50 is half, 200 is twice. A hit rounds down to a quarter heart, so below 100 the lightest do nothing and below 200 some stay the same. Falls and heat always do",
            (50, 1600, 25),
        ),
        percent(
            Setting::EnemyHealth,
            "Enemy Health %",
            "How much health enemies have, mini-bosses and Gold Skulltulas included. 50 is half, 200 is twice. Dungeon bosses keep theirs, and Dark Link always has as much as Link",
            (25, 1000, 25),
        ),
        percent(
            Setting::EnemySpeed,
            "Enemy Speed %",
            "How fast enemies move, and for a few, how soon they attack again. 50 is half, 200 is twice. Dungeon bosses keep their pace",
            (25, 300, 25),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Difficulty, NewGame, Settings, schema};

    #[test]
    fn the_difficulty_settings_are_experimental_and_vanilla() {
        let defs: Vec<_> = (schema().iter())
            .filter(|d| d.section == DIFFICULTY_PLACE.section)
            .collect();
        let ids: Vec<_> = defs.iter().map(|d| d.id).collect();
        assert_eq!(
            ids,
            [
                Setting::OneHitKo,
                Setting::DamageMultiplier,
                Setting::EnemyHealth,
                Setting::EnemySpeed
            ]
        );
        for d in &defs {
            assert!(d.experimental, "{}", d.id);
            assert_eq!(d.group, DIFFICULTY_PLACE.group, "{}", d.id);
        }
        let new_game = NewGame::from_settings(&Settings::new()).unwrap();
        assert_eq!(new_game.difficulty, Difficulty::default());
    }

    #[test]
    fn each_slider_reaches_the_seed_on_its_own() {
        let settings = [
            (Setting::OneHitKo, true.into()),
            (Setting::DamageMultiplier, 175.into()),
            (Setting::EnemyHealth, 50.into()),
            (Setting::EnemySpeed, 125.into()),
        ];
        let new_game = NewGame::from_settings(&settings.into()).unwrap();
        let want = Difficulty {
            one_hit_ko: true,
            damage: Percent(175),
            health: Percent(50),
            speed: Percent(125),
        };
        assert_eq!(new_game.difficulty, want);
    }
}
