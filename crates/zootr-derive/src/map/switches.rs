//! Where each switch of the logic stands (draw the logic spec, 7): at what
//! sets its flag, a floor switch or the enemies to beat.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::murmur3;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::Serialize;
use zootr_game::known::MapName;
use zootr_game::placed::{Placement, linked};
use zootr_logic::gates;
use zootr_logic::rules::rooms::Room;

use crate::derive::rooms::counter_locks;

/// Where a switch of the logic stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SwitchSpot {
    /// Its flag's hash, as a rule names it.
    pub hash: u32,
    pub at: [f32; 3],
    /// The floor it's drawn on, by its label. None off a dungeon.
    pub floor: Option<String>,
}

/// Where each switch of map `map`'s `rooms` stands among `placed`, by its
/// hash: at the one of its setters nearest the rest. None for one an event
/// sets, which no placement here does by itself.
pub fn places(
    romfs: &Romfs,
    map: &MapName,
    placed: &[Placement],
    rooms: &[&Room],
) -> Result<HashMap<u32, [f32; 3]>> {
    let mut setters = gates::setters(romfs)?;
    let counters = counter_locks(placed, |h| linked(romfs, map, h, None))?;
    setters.extend((counters.into_iter()).map(|(_, name, foes)| (murmur3(&name), foes)));
    let at: HashMap<u64, [f32; 3]> = (placed.iter())
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect();
    let mark = |f: u32| {
        let by = setters.get(&f)?;
        middle(
            &by.iter()
                .filter_map(|h| at.get(h).copied())
                .collect::<Vec<_>>(),
        )
    };
    Ok((rooms.iter())
        .flat_map(|r| &r.file.flag)
        .filter_map(|f| Some((f.hash, mark(f.hash)?)))
        .collect())
}

/// The one of `points` nearest the rest, so a mark stands at a thing and
/// never between two.
fn middle(points: &[[f32; 3]]) -> Option<[f32; 3]> {
    let far = |p: &[f32; 3]| points.iter().map(|q| dist(*p, *q)).sum::<f32>();
    (points.iter().copied()).min_by(|a, b| far(a).total_cmp(&far(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_stands_at_the_setter_amid_the_rest() {
        let row = [0.0, 4.0, 5.0, 9.0, 60.0].map(|x| [x, 0.0, 0.0]);
        assert_eq!(middle(&row), Some([5.0, 0.0, 0.0]));
        assert_eq!(middle(&[]), None);
    }
}
