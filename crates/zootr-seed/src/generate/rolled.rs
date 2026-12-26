//! A seed's new game with what the seed rolled or was handed: what its
//! settings alone don't say.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;

use crate::audio::{self, Audio};
use crate::colors::Colors;
use crate::course::Course;
use crate::entrances::{Entrances, SpawnPins, WarpPins};
use crate::foreign::Foreign;
use crate::hints::Hint;
use crate::made::Items;
use crate::rules::Ctx;
use crate::settings::NewGame;

/// A [`NewGame`] and what the seed adds to it. It reads as its new game, so
/// what needs only the settings takes it as one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rolled {
    pub new_game: NewGame,
    /// Where each exit leads, and where Link starts and lands.
    pub entrances: Entrances,
    /// Exits pinned as `EXIT=TARGET` (a dungeon door by its dungeon's id):
    /// an Archipelago seed's, a stored report's in a frozen rebuild, or by
    /// hand for a test.
    pub door_pins: Vec<String>,
    /// Each age's start an Archipelago seed carries, when starts shuffle.
    pub spawn_pins: Option<SpawnPins>,
    /// Where each warp song and owl lands, from a seed's report replayed.
    pub warp_pins: Option<WarpPins>,
    /// The copies standing in for other players' items, in an AP seed, and
    /// the disguised traps.
    pub foreign: Vec<Foreign>,
    /// Every slot's name by number, in an AP seed, for received items'
    /// notices.
    pub players: BTreeMap<u32, String>,
    /// The stones' hints AP picked, in an AP seed that has them: the seed
    /// picks none of its own.
    pub given_hints: Option<Vec<Hint>>,
    /// Where each item a dedicated hint asks for waits, in an AP seed: in
    /// any world, as AP placed it.
    pub given_dedicated: Option<Vec<Hint>>,
    /// The colors the seed paints.
    pub colors: Colors,
    /// The season the world is in.
    pub season: crate::season::Season,
    /// Whether the towns hang Christmas lights.
    pub christmas_lights: bool,
    /// The songs the seed plays.
    pub audio: Audio,
    /// Where its custom songs come from.
    pub music: audio::custom::Sources,
    /// The mods laid over the seed, top first.
    pub overlays: Vec<PathBuf>,
    /// A test course's ladder or gaps of blocks, built in the Iron Knuckle's
    /// arena.
    pub course: Option<Course>,
}

impl Rolled {
    /// What the rules read as on this seed, its doors leading where they
    /// rolled.
    pub fn ctx(&self) -> Ctx {
        Ctx::new(&self.new_game, &self.entrances)
    }

    /// What this seed's items are built from.
    pub(super) fn items(&self) -> Items<'_> {
        Items::new(&self.new_game, &self.foreign)
    }
}

impl From<NewGame> for Rolled {
    /// `new_game` with nothing rolled: each shuffled door leads nowhere.
    fn from(new_game: NewGame) -> Self {
        Self {
            new_game,
            ..Self::default()
        }
    }
}

impl Deref for Rolled {
    type Target = NewGame;

    fn deref(&self) -> &NewGame {
        &self.new_game
    }
}

impl DerefMut for Rolled {
    fn deref_mut(&mut self) -> &mut NewGame {
        &mut self.new_game
    }
}
