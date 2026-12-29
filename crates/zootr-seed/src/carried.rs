//! What Link carries on a seed, as the Items tab draws it: his items, his
//! hearts, counted off the checks that gave them, each gate's goal, and the
//! dogs he has found.

use anyhow::Result;
use ounce_formats::Save;
use ounce_romfs::Romfs;
use zootr_edits::inventory::{Cell, Inventory};
use zootr_game::gamedata::GameData;
use zootr_game::savefile::{self, Change};
use zootr_logic::goals::{GoalLine, Strip};

use crate::colors::Colors;
use crate::dog_list::{DogLine, DogList};
use crate::generate::Report;
use crate::hearts::{self, Hearts};
use crate::tracker::{self, Flag};

/// What Link carries, kept current by [`Carried::change`].
pub struct Carried {
    inv: Inventory,
    hearts: Hearts,
    strip: Strip,
    dogs: DogList,
}

impl Carried {
    /// What `save` holds on the seed `report` tells of, made in `colors`. With no save Link
    /// has nothing yet, and with no report the game is the vanilla one.
    pub fn new(
        romfs: &Romfs,
        gd: &GameData,
        report: Option<&Report>,
        colors: &Colors,
        save: Option<&Save>,
    ) -> Result<Self> {
        let mut inv = Inventory::new(romfs)?;
        let (spots, start) =
            report.map_or((&[][..], &[][..]), |r| (&r.spots[..], &r.start.items[..]));
        let hearts = Hearts::new(gd, &hearts::vanilla(romfs)?, spots, start)?;
        inv.set_rings(romfs, report.map_or(&[][..], |r| &r.key_rings[..]))?;
        let goals = report.map_or(&[][..], |r| &r.goals[..]);
        let strip = Strip::new(inv.gamedata(), goals);
        let dogs = report.map(|r| DogList::new(r, colors)).transpose()?;
        let mut built = Self {
            inv,
            hearts,
            strip,
            dogs: dogs.unwrap_or_default(),
        };
        match save {
            Some(save) => built.fill(tracker::in_save(save), savefile::in_save(save)),
            None => _ = built.inv.set_counts(built.hearts.counts()),
        }
        Ok(built)
    }

    /// Takes what Link has from a save or a running game: its flags and
    /// its one-word values.
    pub fn fill(&mut self, flag: impl Fn(Flag) -> bool, value: impl Fn(u32) -> Option<u32>) {
        self.inv.load(&value);
        self.strip.load(&value);
        self.dogs.load(&value);
        self.hearts.load(flag, &value);
        self.inv.set_counts(self.hearts.counts());
    }

    /// Takes one change the watcher saw. True when the grid changed.
    pub fn change(&mut self, change: &Change) -> bool {
        let held = self.inv.change(change);
        let counted = self.hearts.change(change) && self.inv.set_counts(self.hearts.counts());
        let goals = self.strip.change(change);
        let dogs = self.dogs.change(change);
        held || counted || goals || dogs
    }

    /// The grid's cells.
    pub fn cells(&self) -> Vec<Cell> {
        self.inv.cells()
    }

    /// Each gate's goal and how far Link is.
    pub fn goals(&self) -> Vec<GoalLine> {
        self.strip.lines()
    }

    /// Each dog of a seed that lists them.
    pub fn dogs(&self) -> Vec<DogLine> {
        self.dogs.lines()
    }
}
