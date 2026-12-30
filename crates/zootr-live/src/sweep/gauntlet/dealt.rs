//! What a round deals: each cell's item at its holder, and at every other
//! holder Link could take in its place.

use anyhow::Result;
use ounce_romfs::Romfs;

use super::grid::Cell;
use super::{Pin, pins, plando};
use crate::sweep::mates::Mates;
use zootr_seed::generate::Extras;

/// The plando that deals `cells`.
pub(super) fn dealt(romfs: &Romfs, cells: &[Cell]) -> Result<Extras> {
    let mates = Mates::find(romfs)?;
    Ok(plando(&stocked(&pins(cells), |hash| mates.of(hash))))
}

/// `pins`, each one's item also in every holder `mates` names for its own.
fn stocked(pins: &[Pin], mates: impl Fn(u64) -> Vec<u64>) -> Vec<Pin> {
    let mut all: Vec<Pin> = pins.to_vec();
    for &(holder, kind) in pins {
        for mate in mates(holder) {
            if all.iter().all(|&(held, _)| held != mate) {
                all.push((mate, kind));
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_goes_to_every_mate_no_other_cell_holds() {
        let mates = |hash| match hash {
            3 => vec![1, 3, 9],
            _ => vec![],
        };
        assert_eq!(stocked(&[(9, 4), (3, 5)], mates), [(9, 4), (3, 5), (1, 5)]);
    }
}
