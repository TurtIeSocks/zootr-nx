//! What the next seed would deal, counted, without dealing it: the app's
//! live count beside the settings.

use std::collections::HashSet;

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::Serialize;

use crate::ice_traps;
use crate::logic::{Data, World, held};
use crate::rules::{Book, Ctx};
use crate::settings::Settings;
use crate::shuffle::{self, Fixed};
use crate::{fill, holders::roster, start_edits};

/// How many checks a draft's settings deal, and what the pool puts in them.
/// The same numbers a seed's summary gives once it's dealt.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Preview {
    /// Every check the settings deal, one per hash: what a seed's summary
    /// counts as its checks.
    pub checks: usize,
    /// Of `checks`, how many the shuffle deals out. The rest keep the item
    /// the vanilla game has there.
    pub shuffled: usize,
    /// Of `shuffled`, how many hold something other than junk.
    pub real: usize,
}

/// `settings` with `fixed` pinned: its dealt checks, how many of them the
/// shuffle moves, and how many of those hold more than a rupee, a heart or
/// an ammo pack.
pub fn preview(romfs: &Romfs, settings: &Settings, fixed: &Fixed) -> Result<Preview> {
    let mut new_game = start_edits::new_game(settings)?;
    let checks = roster::dealt(romfs, &new_game)?;
    let book = Book::built_in()?;
    shuffle::make_room(romfs, book, &checks, fixed, &mut new_game)?;
    // A seed's fill reads logic, and throws out the checks no item reaches
    // on its seed: each keeps its own item, as a kept check does. Doors
    // stay vanilla here, which is how `probe seeds` counts them.
    let left = match new_game.fills() {
        false => HashSet::new(),
        true => {
            let data = &mut Data::read(romfs, &checks)?;
            let ctx = Ctx::unrolled(&new_game);
            let world = World::from_data(data, book, &ctx, &checks)?;
            let deal = shuffle::deal(&checks, fixed, &new_game)?;
            fill::impossible(&world, &checks, &deal, &held::start(&new_game))
        }
    };
    let deal = shuffle::deal_keeping(&checks, fixed, &new_game, &left)?;
    let junk = (deal.items.iter())
        .map(|i| Ok(ice_traps::is_trap(i) || ice_traps::is_junk(romfs, i)?))
        .collect::<Result<Vec<bool>>>()?
        .iter()
        .filter(|j| **j)
        .count();
    Ok(Preview {
        checks: deal.placed.len() + deal.free.len(),
        shuffled: deal.free.len(),
        real: deal.items.len() - junk,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Logic, Setting};

    /// Chests shuffled with no fill to read logic: the deal's own numbers,
    /// and no world to build for them.
    fn shuffled() -> Settings {
        Settings::from([
            (Setting::Chests, true.into()),
            (Setting::Logic, Logic::NoLogic.into()),
        ])
    }

    #[test]
    fn the_count_splits_the_checks_it_deals() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let got = preview(&romfs, &shuffled(), &Fixed::new()).unwrap();
        assert!(got.checks > 0, "chests shuffled deal checks");
        assert!(got.shuffled > 0 && got.shuffled <= got.checks, "{got:?}");
        assert!(got.real > 0 && got.real <= got.shuffled, "{got:?}");
    }

    #[test]
    fn a_shuffle_off_leaves_its_checks_unshuffled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let base = preview(&romfs, &shuffled(), &Fixed::new()).unwrap();
        let mut off = shuffled();
        off.set(Setting::Chests, false);
        let off = preview(&romfs, &off, &Fixed::new()).unwrap();
        assert!(off.shuffled < base.shuffled, "{off:?} vs {base:?}");
        assert!(off.real < base.real, "{off:?} vs {base:?}");
    }
}
