//! The Difficulty picks: how hard Link is hit, and how tough and fast
//! enemies are. Each at 1x writes nothing.

use clap::ValueEnum;

use super::{DAMAGE_MULTIPLIER, ENEMY_HEALTH, ENEMY_SPEED, Settings, chosen};

/// The three picks of a seed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Difficulty {
    pub damage: DamageMultiplier,
    pub health: EnemyHealth,
    pub speed: EnemySpeed,
}

impl Difficulty {
    pub(super) fn of(settings: &Settings) -> Self {
        Self {
            damage: chosen(settings, DAMAGE_MULTIPLIER),
            health: chosen(settings, ENEMY_HEALTH),
            speed: chosen(settings, ENEMY_SPEED),
        }
    }
}

/// How many times the damage a hit does to Link.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum DamageMultiplier {
    /// As the game has it
    #[default]
    #[value(name = "1x")]
    One,
    /// Twice
    #[value(name = "2x")]
    Two,
    /// Four times
    #[value(name = "4x")]
    Four,
    /// Eight times
    #[value(name = "8x")]
    Eight,
    /// Sixteen times
    #[value(name = "16x")]
    Sixteen,
    /// Any lost health is all of it
    #[value(name = "ohko")]
    OneHitKo,
}

impl DamageMultiplier {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::One => "1x",
            Self::Two => "2x",
            Self::Four => "4x",
            Self::Eight => "8x",
            Self::Sixteen => "16x",
            Self::OneHitKo => "One-Hit KO",
        }
    }

    /// What Link's damage rates are multiplied by. One-Hit KO is the
    /// hook's, so its rates stay the game's.
    pub fn factor(self) -> f32 {
        match self {
            Self::One | Self::OneHitKo => 1.0,
            Self::Two => 2.0,
            Self::Four => 4.0,
            Self::Eight => 8.0,
            Self::Sixteen => 16.0,
        }
    }
}

/// How many times the health an enemy has.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum EnemyHealth {
    /// As the game has it
    #[default]
    #[value(name = "1x")]
    One,
    /// Half, at least 1
    #[value(name = "1/2x")]
    Half,
    /// Twice
    #[value(name = "2x")]
    Two,
    /// Four times
    #[value(name = "4x")]
    Four,
}

impl EnemyHealth {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::One => "1x",
            Self::Half => "1/2x",
            Self::Two => "2x",
            Self::Four => "4x",
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Self::One => 1.0,
            Self::Half => 0.5,
            Self::Two => 2.0,
            Self::Four => 4.0,
        }
    }
}

/// How many times as fast an enemy moves and attacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum EnemySpeed {
    /// As the game has it
    #[default]
    #[value(name = "1x")]
    One,
    /// Half again
    #[value(name = "1.5x")]
    OneAndHalf,
    /// Twice
    #[value(name = "2x")]
    Two,
}

impl EnemySpeed {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::One => "1x",
            Self::OneAndHalf => "1.5x",
            Self::Two => "2x",
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Self::One => 1.0,
            Self::OneAndHalf => 1.5,
            Self::Two => 2.0,
        }
    }
}
