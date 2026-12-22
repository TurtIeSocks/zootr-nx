//! The choices of what stands open from the start: the Area Access ones
//! that pick one of several values.

use clap::ValueEnum;

/// When Jabu-Jabu waits in the adult fountain.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum AdultJabu {
    /// Never: the adult fountain has no Jabu
    #[default]
    Off,
    /// From the start
    Always,
    /// Once the Water sage is done, after Morpha
    AfterMorpha,
}

impl AdultJabu {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Always => "Always",
            Self::AfterMorpha => "After Morpha",
        }
    }
}

/// Who still blocks child Link's way in Kokiri Forest.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum OpenForest {
    /// Mido and the Kokiri at the exit both block, as in the game
    #[default]
    Closed,
    /// The exit is clear, and Mido still wants the sword and the shield
    ExitOnly,
    /// Neither blocks
    Open,
}

impl OpenForest {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Closed => "Closed",
            Self::ExitOnly => "Exit Only",
            Self::Open => "Open",
        }
    }
}

/// Whether the Door of Time stands open from the start.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum DoorOfTime {
    /// Opened as in the game, with the stones, the Ocarina of Time and its song
    #[default]
    Closed,
    /// Open from the start
    Open,
}

impl DoorOfTime {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Closed => "Closed",
            Self::Open => "Open",
        }
    }
}

/// How the Gerudo Fortress carpenters start.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum GerudoFortress {
    /// Link frees all four, as in the game
    #[default]
    Normal,
    /// Freeing any one frees all four
    Fast,
    /// All four free from the start
    Freed,
}

impl GerudoFortress {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Fast => "Fast",
            Self::Freed => "Freed",
        }
    }
}
