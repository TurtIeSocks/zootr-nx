//! A dump that's open, with what it's asked most as methods.

use std::collections::BTreeSet;
use std::ops::Deref;
use std::path::Path;

use anyhow::Result;
use ounce_formats::Flowchart;
use ounce_romfs::Romfs;

use super::prepare;
use crate::checks::{self, ItemCheck};
use crate::flows;
use crate::gamedata::GameData;
use crate::items::{self, Item};
use crate::known::{ItemName, MapName};
use crate::placed::Map;
use crate::progress::Run;
use crate::world::{self, Exit};

/// A dump that's open. It's its [`Romfs`] too: `game.read(..)` works, and
/// `&game` goes to any function that takes a `&Romfs`.
#[derive(Clone)]
pub struct Game(Romfs);

impl Game {
    /// The dump at `path`: a `.nup`, a folder with one as `oot.nup`, or an
    /// extracted romfs. [`prepare`] opens one with a release to pick or with
    /// its progress told, and [`Game::from`] takes what it gives.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        prepare(path.as_ref(), None, &Run::silent()).map(Self)
    }

    /// `name` as something Link can own, `None` when it isn't.
    pub fn item(&self, name: &ItemName) -> Result<Option<Item>> {
        items::get(self, name)
    }

    /// Everything Link can own, by actor name.
    pub fn items(&self) -> Result<Vec<Item>> {
        items::scan(self)
    }

    /// A map, its files read once. One there isn't places nothing.
    pub fn map(&self, name: &MapName) -> Result<Map> {
        Map::open(self, name)
    }

    /// The flow `name`: a talk, a gift, a cutscene's events. `None` when its
    /// file only holds a timeline, and an error when it has no file, like a
    /// name only the game's event table has.
    pub fn flow(&self, name: &str) -> Result<Option<Flowchart>> {
        flows::load(self, name)
    }

    /// The table of what a save holds. [`GameData::named`] has its names too,
    /// and takes a while.
    pub fn gamedata(&self) -> Result<GameData> {
        GameData::load(self)
    }

    /// Every check a placed actor makes in the game as it shipped, with its
    /// item: a chest, say. A placement that names no item (grass, a sign, a
    /// person) isn't here.
    pub fn checks(&self) -> Result<Vec<ItemCheck>> {
        checks::scan(self)
    }

    /// Every way out of a map, once each.
    pub fn exits(&self) -> Result<BTreeSet<Exit>> {
        world::exits(self)
    }
}

impl From<Romfs> for Game {
    fn from(romfs: Romfs) -> Self {
        Self(romfs)
    }
}

impl Deref for Game {
    type Target = Romfs;

    fn deref(&self) -> &Romfs {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DEV_DUMP, dev_dump};
    use crate::known::{flow, item, map};

    #[test]
    fn an_open_dump_answers_for_itself() {
        // Opened here first: a process has one, and its names.
        if dev_dump().is_none() {
            return;
        }
        let game = Game::open(DEV_DUMP).unwrap();
        let bomb = game.item(item::BOMB).unwrap().unwrap();
        assert_eq!(bomb.item, *item::BOMB);
        assert!(game.items().unwrap().iter().any(|i| i.item == bomb.item));

        let forest = game.map(map::KOKIRI_FOREST_CHILD).unwrap();
        let placed: Vec<_> = forest.placements().iter().filter_map(|p| p.hash).collect();
        let checks = game.checks().unwrap();
        assert!(checks.iter().any(|c| placed.contains(&c.hash)));
        assert!((game.exits().unwrap().iter()).any(|e| e.from == *forest.name()));

        assert!(game.flow(flow::GET_STONE_OF_FIRE).unwrap().is_some());
        assert!(game.gamedata().is_ok());
        // Its files, and a function that takes them.
        assert!(game.read(crate::gamedata::PATH).is_ok());
        assert_eq!(
            crate::placed::area_of(&game, forest.name()).unwrap(),
            forest.folder().unwrap()
        );
    }
}
