//! The choices of what a seed is won by, and what opens the way there: its
//! goals, the bridge, Ganon's boss key and the trials.

use super::picks;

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

    /// Six Medallions' goal, where a custom goal starts too.
    pub(super) const SIX_MEDALLIONS: &str = "6 of medallions";

    /// The goal's text: a set goal's own, Custom's `custom`, Random's roll
    /// off `seed`, rotated by `turn` so each gate rolls apart.
    pub fn text(self, custom: &str, seed: u64, turn: u32) -> String {
        match self {
            Self::SixMedallions => Self::SIX_MEDALLIONS.into(),
            Self::StonesAndMedallions => "9 of rewards".into(),
            Self::EveryBoss => "8 of bosses".into(),
            Self::SkulltulaHunt => "item:gold-skulltula-token*50".into(),
            Self::Custom => custom.into(),
            Self::Random => {
                let mut rng = crate::rng::Rng::new(seed.rotate_left(turn));
                rng.pick(&Self::SET).text(custom, seed, turn)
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

/// The goal a gate's pick waits on, and its text. `$goalless` are the
/// picks that wait on none.
macro_rules! gate {
    ($gate:ident, $($goalless:ident)|+) => {
        impl $gate {
            /// The goal this pick waits on, if it waits on one.
            pub fn preset(self) -> Option<GoalPreset> {
                match self {
                    $(Self::$goalless)|+ => None,
                    Self::SixMedallions => Some(GoalPreset::SixMedallions),
                    Self::StonesAndMedallions => Some(GoalPreset::StonesAndMedallions),
                    Self::EveryBoss => Some(GoalPreset::EveryBoss),
                    Self::SkulltulaHunt => Some(GoalPreset::SkulltulaHunt),
                    Self::Custom => Some(GoalPreset::Custom),
                    Self::Random => Some(GoalPreset::Random),
                }
            }

            /// The goal's text, Random rolled off `seed`, if this pick
            /// waits on a goal.
            pub fn goal_text(self, custom: &str, seed: u64) -> Option<String> {
                Some(self.preset()?.text(custom, seed, Self::TURN))
            }
        }
    };
}

gate!(Bridge, Vanilla | Open);
gate!(GanonsBossKey, Keys);

picks! {
    /// How Link wins.
    WinCondition for Setting::WinCondition {
        /// By beating Ganon, as in the game
        #[default]
        DefeatGanon = "defeat-ganon": "Defeat Ganon";
        /// By holding enough Triforce pieces
        TriforceHunt = "triforce-hunt": "Triforce Hunt";
        /// By greeting every dog
        DogHunt = "dog-hunt": "Dog Hunt";
    }
}

picks! {
    /// What raises the rainbow bridge to Ganon's Castle.
    Bridge for Setting::RainbowBridge {
        /// Once Zelda gives the Light Arrows, as in the game
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Up from the start
        Open = "open": "Open";
        /// Once Link holds all six medallions
        SixMedallions = "six-medallions": GoalPreset::SixMedallions.label();
        /// Once Link holds the three stones and the six medallions
        StonesAndMedallions = "stones-and-medallions": GoalPreset::StonesAndMedallions.label();
        /// Once Link has beaten the eight dungeon bosses
        EveryBoss = "every-boss": GoalPreset::EveryBoss.label();
        /// Once Link holds 50 Gold Skulltula tokens
        SkulltulaHunt = "skulltula-hunt": GoalPreset::SkulltulaHunt.label();
        /// Once the `bridge-goal` setting's goal holds
        Custom = "custom": GoalPreset::Custom.label();
        /// One of the four goals above, rolled from the seed
        Random = "random": GoalPreset::Random.label();
    }
}

impl Bridge {
    /// The rotation Random's roll takes, which no other roll uses.
    const TURN: u32 = 53;
    /// What Vanilla's bridge waits on: Zelda's Light Arrows scene, after
    /// the Shadow and Spirit Temples.
    const VANILLA: &str = "beat:bongo-bongo and beat:twinrova";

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

picks! {
    /// How Link gets Ganon's Castle's boss key.
    GanonsBossKey for Setting::GanonsBossKey {
        /// As the small keys deal it
        #[default]
        Keys = "keys": "Keys";
        /// Given once Link holds all six medallions
        SixMedallions = "six-medallions": GoalPreset::SixMedallions.label();
        /// Given once Link holds the three stones and the six medallions
        StonesAndMedallions = "stones-and-medallions": GoalPreset::StonesAndMedallions.label();
        /// Given once Link has beaten the eight dungeon bosses
        EveryBoss = "every-boss": GoalPreset::EveryBoss.label();
        /// Given once Link holds 50 Gold Skulltula tokens
        SkulltulaHunt = "skulltula-hunt": GoalPreset::SkulltulaHunt.label();
        /// Given once the `ganons-boss-key-goal` setting's goal holds
        Custom = "custom": GoalPreset::Custom.label();
        /// One of the four goals above, rolled from the seed
        Random = "random": GoalPreset::Random.label();
    }
}

impl GanonsBossKey {
    /// The rotation Random's roll takes, which no other roll uses.
    const TURN: u32 = 59;
}

picks! {
    /// Whether the six trials in Ganon's Castle stand between Link and the
    /// tower.
    Trials for Setting::GanonsTrials {
        /// Each trial cleared in the castle, as in the game
        #[default]
        AllSix = "all-six": "All Six";
        /// Every barrier down from the start
        Done = "done": "Done";
        /// As many as `ganons-trials-count` says, chosen by the seed
        Number = "number": "Set Number";
        /// From none to all six, rolled from the seed
        Random = "random": "Random";
    }
}
