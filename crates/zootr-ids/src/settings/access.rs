//! The choices of what stands open from the start, and what the story waits
//! on after it.

use super::{Words, picks};

picks! {
    /// When Jabu-Jabu waits in the adult fountain.
    AdultJabu for Setting::AdultJabuJabu {
        /// Never: the adult fountain has no Jabu
        #[default]
        Off = "off": "Off";
        /// From the start
        Always = "always": "Always";
        /// Once the Water sage is done, after Morpha
        AfterMorpha = "after-morpha": "After Morpha";
    }
}

picks! {
    /// Who still blocks child Link's way in Kokiri Forest.
    OpenForest for Setting::OpenForest {
        /// Mido and the Kokiri at the exit both block, as in the game
        #[default]
        Closed = "closed": "Closed";
        /// The exit is clear, and Mido still wants the sword and the shield
        ExitOnly = "exit-only": "Exit Only";
        /// Neither blocks
        Open = "open": "Open";
    }
}

picks! {
    /// Whether the Door of Time stands open from the start.
    DoorOfTime for Setting::DoorOfTime {
        /// Opened by the gifts in the moat, once Link has the three stones
        #[default]
        Closed = "closed": "Closed";
        /// Opened by the Song of Time alone, on any ocarina, with no stones
        Song = "song": "Song";
        /// Open from the start
        Open = "open": "Open";
    }
}

picks! {
    /// What brings Zelda's escape over the drawbridge, whose gifts open a
    /// Closed Door of Time.
    ChildStory for Setting::ChildStoryNeeds {
        /// Gohma, King Dodongo and Barinade beaten
        #[default]
        Bosses = "bosses": "Bosses";
        /// The three Spiritual Stones held, wherever they were
        Stones = "stones": "Stones";
    }
}

picks! {
    /// What brings the scenes that follow the adult temples: Sheik's Prelude
    /// of Light, burning Kakariko and its Nocturne, and Zelda's Light Arrows.
    AdultStory for Setting::AdultStoryNeeds {
        /// Each scene's temple bosses beaten
        #[default]
        Bosses = "bosses": "Bosses";
        /// Those temples' medallions held, wherever they were
        Medallions = "medallions": "Medallions";
    }
}

/// Whether a new game with `on` starts past Rauru's scene, his gift given
/// in the opening: any [`DoorOfTime`] pick but Closed.
pub fn past_rauru(on: &Words) -> bool {
    on.has(DoorOfTime::Song) || on.has(DoorOfTime::Open)
}

picks! {
    /// How the Gerudo Fortress carpenters start.
    GerudoFortress for Setting::GerudoFortress {
        /// Link frees all four, as in the game
        #[default]
        Normal = "normal": "Normal";
        /// Freeing any one frees all four
        Fast = "fast": "Fast";
        /// All four free from the start
        Freed = "freed": "Freed";
    }
}

/// The Gerudo Fortress's cells, each with a carpenter.
pub const CELLS: usize = 4;

/// The cell Gerudo Fortress Fast leaves jailed, as Ship does: the 1 Torch
/// Jail, the one off the fortress floor.
const ONE_TORCH_JAIL: usize = 1;

impl GerudoFortress {
    /// Whether cell `n`, counting from 1, starts jailed.
    pub fn jails(self, n: usize) -> bool {
        match self {
            Self::Normal => true,
            Self::Fast => n == ONE_TORCH_JAIL,
            Self::Freed => false,
        }
    }

    /// How many cells start jailed: the thief checks and keys it keeps in
    /// the pool.
    pub fn jailed(self) -> usize {
        (1..=CELLS).filter(|&n| self.jails(n)).count()
    }
}
