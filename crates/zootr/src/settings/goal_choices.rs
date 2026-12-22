//! The choices of what a seed is won by, and what opens the way there: its
//! goals, the bridge, Ganon's boss key and the trials.

use clap::ValueEnum;

/// A goal a gate can wait on, shared by the bridge and Ganon's Boss Key:
/// four set goals, the setting's own text, or one of the four rolled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GoalPreset {
    SixMedallions,
    StonesAndMedallions,
    EveryBoss,
    SkulltulaHunt,
    Custom,
    Random,
}

impl GoalPreset {
    /// What Random rolls from.
    const SET: [Self; 4] = [
        Self::SixMedallions,
        Self::StonesAndMedallions,
        Self::EveryBoss,
        Self::SkulltulaHunt,
    ];

    /// The goal's text: a set goal's own, Custom's `custom`, Random's roll
    /// off `seed`, rotated by `turn` so each gate rolls apart.
    pub fn text(self, custom: &str, seed: u64, turn: u32) -> String {
        match self {
            Self::SixMedallions => "6 of medallions".into(),
            Self::StonesAndMedallions => "9 of rewards".into(),
            Self::EveryBoss => "8 of bosses".into(),
            Self::SkulltulaHunt => "item:gold-skulltula-token*50".into(),
            Self::Custom => custom.into(),
            Self::Random => {
                let roll =
                    crate::rng::Rng::new(seed.rotate_left(turn)).below(Self::SET.len() as u64);
                Self::SET[roll as usize].text(custom, seed, turn)
            }
        }
    }

    /// Whether the text is the same on every seed: neither Custom nor
    /// Random.
    pub fn fixed(self) -> bool {
        Self::SET.contains(&self)
    }

    fn label(self) -> &'static str {
        match self {
            Self::SixMedallions => "Six Medallions",
            Self::StonesAndMedallions => "Stones and Medallions",
            Self::EveryBoss => "Every Boss",
            Self::SkulltulaHunt => "Skulltula Hunt",
            Self::Custom => "Custom",
            Self::Random => "Random",
        }
    }
}

/// How Link wins.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum WinCondition {
    /// By beating Ganon, as in the game
    #[default]
    DefeatGanon,
    /// By holding enough Triforce pieces
    TriforceHunt,
}

impl WinCondition {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::DefeatGanon => "Defeat Ganon",
            Self::TriforceHunt => "Triforce Hunt",
        }
    }
}

/// What raises the rainbow bridge to Ganon's Castle.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Bridge {
    /// Once Zelda gives the Light Arrows, as in the game
    #[default]
    Vanilla,
    /// Up from the start
    Open,
    /// Once Link holds all six medallions
    SixMedallions,
    /// Once Link holds the three stones and the six medallions
    StonesAndMedallions,
    /// Once Link has beaten the eight dungeon bosses
    EveryBoss,
    /// Once Link holds 50 Gold Skulltula tokens
    SkulltulaHunt,
    /// Once the `bridge-goal` setting's goal holds
    Custom,
    /// One of the four goals above, rolled from the seed
    Random,
}

impl Bridge {
    /// The rotation Random's roll takes, which no other roll uses.
    const TURN: u32 = 53;
    /// What Vanilla's bridge waits on: Zelda's Light Arrows scene, after
    /// the Shadow and Spirit Temples.
    const VANILLA: &str = "beat:bongo-bongo and beat:twinrova";

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Open => "Open",
            _ => self.preset().map_or("", GoalPreset::label),
        }
    }

    /// The goal this option waits on, if it waits on one.
    pub fn preset(self) -> Option<GoalPreset> {
        match self {
            Self::Vanilla | Self::Open => None,
            Self::SixMedallions => Some(GoalPreset::SixMedallions),
            Self::StonesAndMedallions => Some(GoalPreset::StonesAndMedallions),
            Self::EveryBoss => Some(GoalPreset::EveryBoss),
            Self::SkulltulaHunt => Some(GoalPreset::SkulltulaHunt),
            Self::Custom => Some(GoalPreset::Custom),
            Self::Random => Some(GoalPreset::Random),
        }
    }

    /// The goal's text, Random rolled off `seed`, if the bridge waits on
    /// a goal.
    pub fn goal_text(self, custom: &str, seed: u64) -> Option<String> {
        Some(self.preset()?.text(custom, seed, Self::TURN))
    }

    /// What the bridge waits on, as goal text: a goal's, or Vanilla's
    /// bosses. `None` stands open.
    pub fn need_text(self, custom: &str, seed: u64) -> Option<String> {
        match self {
            Self::Open => None,
            Self::Vanilla => Some(Self::VANILLA.into()),
            _ => self.goal_text(custom, seed),
        }
    }
}

/// How Link gets Ganon's Castle's boss key.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum GanonsBossKey {
    /// As the small keys deal it
    #[default]
    Keys,
    /// Given once Link holds all six medallions
    SixMedallions,
    /// Given once Link holds the three stones and the six medallions
    StonesAndMedallions,
    /// Given once Link has beaten the eight dungeon bosses
    EveryBoss,
    /// Given once Link holds 50 Gold Skulltula tokens
    SkulltulaHunt,
    /// Given once the `ganons-boss-key-goal` setting's goal holds
    Custom,
    /// One of the four goals above, rolled from the seed
    Random,
}

impl GanonsBossKey {
    /// The rotation Random's roll takes, which no other roll uses.
    const TURN: u32 = 59;

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Keys => "Keys",
            _ => self.preset().map_or("", GoalPreset::label),
        }
    }

    /// The goal that gives the key, if one does.
    pub fn preset(self) -> Option<GoalPreset> {
        match self {
            Self::Keys => None,
            Self::SixMedallions => Some(GoalPreset::SixMedallions),
            Self::StonesAndMedallions => Some(GoalPreset::StonesAndMedallions),
            Self::EveryBoss => Some(GoalPreset::EveryBoss),
            Self::SkulltulaHunt => Some(GoalPreset::SkulltulaHunt),
            Self::Custom => Some(GoalPreset::Custom),
            Self::Random => Some(GoalPreset::Random),
        }
    }

    /// The goal's text, Random rolled off `seed`, if a goal gives the key.
    pub fn goal_text(self, custom: &str, seed: u64) -> Option<String> {
        Some(self.preset()?.text(custom, seed, Self::TURN))
    }
}

/// Whether the six trials in Ganon's Castle stand between Link and the
/// tower.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Trials {
    /// Each trial cleared in the castle, as in the game
    #[default]
    AllSix,
    /// Every barrier down from the start
    Done,
}

impl Trials {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::AllSix => "All Six",
            Self::Done => "Done",
        }
    }
}
