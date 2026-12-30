//! What a round deals: each cell's item at its holder, and at every other
//! holder Link could take in its place.

use anyhow::Result;
use ounce_romfs::Romfs;

use super::grid::Cell;
use super::{Pin, pins, plando};
use zootr_edits::fairies::{self, Fairy};
use zootr_edits::fish::{self, Fish};
use zootr_seed::generate::Extras;

/// How far apart fairies fly and still take each other's "Touch": a fairy
/// fountain's ring, or Desert Colossus's oasis.
const FLOCK: f32 = 15.0;

/// The holders Link could take in place of another.
pub(super) struct Mates {
    fairies: Vec<Fairy>,
    fish: Vec<Fish>,
}

impl Mates {
    pub(super) fn find(romfs: &Romfs) -> Result<Self> {
        Ok(Self {
            fairies: fairies::find(romfs)?,
            fish: fish::find(romfs)?,
        })
    }

    /// Those of the holder `hash`, itself among them. None for one Link
    /// takes for sure.
    pub(super) fn of(&self, hash: u64) -> Vec<u64> {
        [flock(&self.fairies, hash), pond(&self.fish, hash)].concat()
    }
}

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

/// The fairies that fly by the fairy `hash`: Link can't choose which one he
/// touches. None for one a song calls, which comes alone.
fn flock(fairies: &[Fairy], hash: u64) -> Vec<u64> {
    let Some(of) = fairies.iter().find(|f| f.hash == hash && !f.is_called()) else {
        return vec![];
    };
    let near = |f: &&Fairy| {
        let apart = (of.pos.iter().zip(f.pos)).map(|(a, b)| (a - b).powi(2));
        f.file == of.file && !f.is_called() && apart.sum::<f32>().sqrt() < FLOCK
    };
    fairies.iter().filter(near).map(|f| f.hash).collect()
}

/// The fish that swim with the fish `hash`: Link can't choose which one
/// bites.
fn pond(fish: &[Fish], hash: u64) -> Vec<u64> {
    let of = fish.iter().find(|f| f.hash == hash);
    let with = |f: &&Fish| of.is_some_and(|of| f.file == of.file);
    fish.iter().filter(with).map(|f| f.hash).collect()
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

    #[test]
    fn a_fountains_fairies_flock_and_a_called_one_comes_alone() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let fairies = fairies::find(&romfs).unwrap();
        let of = |f: &Fairy| flock(&fairies, f.hash);
        for f in &fairies {
            match f.is_called() {
                true => assert!(of(f).is_empty()),
                false => assert!(of(f).contains(&f.hash)),
            }
        }
        let ring = fairies.iter().find(|f| f.respawns()).unwrap();
        assert_eq!(of(ring).len(), 8, "a fairy fountain's ring");
    }

    #[test]
    fn a_fish_swims_with_its_own_eras() {
        let fish = |file: &str, hash| Fish {
            actor: "FakeBass".into(),
            file: file.into(),
            hash,
            check: hash,
            pos: [0.0; 3],
        };
        let all = [
            fish("FakeChild", 1),
            fish("FakeAdult", 2),
            fish("FakeChild", 3),
        ];
        assert_eq!(pond(&all, 3), [1, 3]);
        assert!(pond(&all, 9).is_empty());
    }
}
