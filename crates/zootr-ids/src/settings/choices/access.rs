//! The Access panel's choices: which doors lead where.

use super::{Forces, NOTHING};
use crate::settings::{At, Setting, picks};

picks! {
    /// Which dungeon doors lead to another dungeon.
    DungeonEntrances for Setting::ShuffleDungeonEntrances {
        /// Every door leads where it always does
        #[default]
        Off = "off": "Off";
        /// The eleven dungeons swap doors
        On = "on": "On";
        /// The eleven dungeons and Ganon's Castle swap doors
        OnGanon = "on-ganon": "On, with Ganon's Castle";
    }
}

impl DungeonEntrances {
    /// Any door can lead adult Link to the Deku Tree, so its debris goes.
    pub(in crate::settings) fn forces(self) -> Forces {
        match self {
            Self::Off => NOTHING,
            Self::On | Self::OnGanon => (&[At::On(Setting::AdultDekuTree)], &[]),
        }
    }
}

picks! {
    /// Whether the boss doors lead to each other's rooms.
    BossEntrances for Setting::ShuffleBossEntrances {
        /// Every boss door leads to its own boss
        #[default]
        Off = "off": "Off";
        /// The eight boss doors swap rooms
        On = "on": "On";
    }
}

impl BossEntrances {
    /// As [`DungeonEntrances::forces`]: adult Link may need Gohma's door.
    pub(in crate::settings) fn forces(self) -> Forces {
        match self {
            Self::Off => NOTHING,
            Self::On => (&[At::On(Setting::AdultDekuTree)], &[]),
        }
    }
}
