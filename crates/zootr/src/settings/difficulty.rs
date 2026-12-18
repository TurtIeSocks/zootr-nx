//! The Difficulty settings: how hard Link is hit, and how tough and fast
//! enemies are, each a percent of the game's. At 100 each writes nothing.

use super::{
    DAMAGE_MULTIPLIER, ENEMY_HEALTH, ENEMY_SPEED, ONE_HIT_KO, SettingDef, Settings, is_on,
    number_of,
};

/// A seed's difficulty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difficulty {
    /// Any health Link loses is all of it. The hook's.
    pub one_hit_ko: bool,
    /// What a hit does to Link.
    pub damage: Percent,
    /// How much health an enemy has.
    pub health: Percent,
    /// How fast an enemy moves, and how soon it attacks again.
    pub speed: Percent,
}

impl Default for Difficulty {
    fn default() -> Self {
        Self {
            one_hit_ko: false,
            damage: Percent::VANILLA,
            health: Percent::VANILLA,
            speed: Percent::VANILLA,
        }
    }
}

impl Difficulty {
    pub(super) fn of(schema: &[SettingDef], settings: &Settings) -> Self {
        let percent = |id| Percent(number_of(schema, settings, id));
        Self {
            one_hit_ko: is_on(schema, settings, ONE_HIT_KO),
            damage: percent(DAMAGE_MULTIPLIER),
            health: percent(ENEMY_HEALTH),
            speed: percent(ENEMY_SPEED),
        }
    }
}

/// A percent of the game's own number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Percent(pub i32);

impl Default for Percent {
    fn default() -> Self {
        Self::VANILLA
    }
}

impl Percent {
    pub const VANILLA: Self = Self(100);

    /// What the game's number is multiplied by.
    pub fn factor(self) -> f32 {
        self.0 as f32 / 100.0
    }
}
