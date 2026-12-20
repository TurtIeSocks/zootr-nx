//! What stands in a link's way: obstacles that open a way, enemies beaten
//! and doors locked, each a [`Gate`] a move off needs the word of.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3};

use crate::keys::doors;
use crate::map::zones::{counters, locked};
use crate::nav::Level;
use crate::nav::climb::Climb;
use crate::rules::Book;
use crate::rules::kinds::Sets;
use crate::warp::{Placement, linked};
use zootr::damage::breaks::BLADE;

/// An obstacle that opens a way (its kind's `sets = "opens"`): a move
/// setting off within [`GATE_REACH`] of it needs what it needs.
pub(super) struct Gate {
    /// Its placement, by hash.
    pub(super) hash: Option<u64>,
    pub(super) at: [f32; 3],
    pub(super) needs: String,
}

/// How far from an obstacle, across and up or down, a move sets off past
/// it, in m: a crawl hole's rock stands half a metre from its anchor, a
/// grotto's cover over its mouth.
const GATE_REACH: f32 = 2.0;
const GATE_RISE: f32 = 1.5;

/// Each of `placed` whose kind `sets` what it does with a need: an
/// obstacle that opens a way, an enemy beaten. A kind settled by its name
/// alone (`guess`) is left out until play settles it.
pub(super) fn gates(book: &Book, placed: &[Placement], sets: Sets) -> Vec<Gate> {
    let needs = kind_needs(book, sets, false);
    (placed.iter())
        .filter_map(|p| {
            let needs = needs.get(&murmur3(p.name.as_bytes()))?;
            Some(Gate {
                hash: p.hash,
                at: p.pose.at,
                needs: (*needs).to_owned(),
            })
        })
        .collect()
}

/// A gate for each small-key door of `level`: its shutter ([`locked`]),
/// which the key for its own lock opens ([`doors::word`]).
pub(super) fn keyed(level: &Level) -> Vec<Gate> {
    let door = doors::doors(&level.placed);
    (locked(level).into_iter())
        .filter_map(|(body, locks)| {
            let lock = locks.first()?;
            Some(Gate {
                hash: Some(body),
                at: lock.pose.at,
                needs: doors::word(*door.get(&lock.hash?)?),
            })
        })
        .collect()
}

/// A gate for each enemy an enemy counter of `placed` names, at the
/// counter: it seals its doorway until they're beaten ([`counters`]).
/// A guessed kill counts here: the counter names its enemies, so the
/// wall is no guess, only the word.
pub(super) fn counted(
    romfs: &Romfs,
    map: &str,
    book: &Book,
    placed: &[Placement],
) -> Result<Vec<Gate>> {
    let needs = kind_needs(book, Sets::Defeat, true);
    let need = |foe: u64| {
        let foe = placed.iter().find(|p| p.hash == Some(foe))?;
        needs.get(&murmur3(foe.name.as_bytes())).copied()
    };
    let mut out = vec![];
    for p in counters(placed) {
        let Some(hash) = p.hash else {
            continue;
        };
        let named = linked(romfs, map, hash, None)?;
        out.extend(named.into_iter().filter_map(need).map(|needs| Gate {
            hash: Some(hash),
            at: p.pose.at,
            needs: needs.to_owned(),
        }));
    }
    Ok(out)
}

/// The need of each kind (by name hash) that `sets`, where it has one and
/// the book doesn't guess it, unless `guessed` takes a guess too.
pub(super) fn kind_needs(book: &Book, sets: Sets, guessed: bool) -> BTreeMap<u32, &str> {
    (book.kinds.iter())
        .filter(|k| k.sets == sets && (guessed || !k.guess) && k.needs != "always")
        .map(|k| (k.hash, k.needs.as_str()))
        .collect()
}

/// What climbing up `c` takes past the enemies on it, `foes`: each one it
/// holds is killed from the floor at its foot before Link climbs into it,
/// by its kind's `-far` word (where the book has one) once it hangs past
/// a blade's reach over the foot.
pub(super) fn up_past(c: &Climb, foes: &[Gate], book: &Book) -> Vec<String> {
    (foes.iter())
        .filter(|f| c.holds(f.at))
        .map(|f| {
            let far = format!("{}-far", f.needs);
            let high = f.at[1] - c.foot[1] > BLADE;
            match high && book.ability_origin(&far).is_some() {
                true => far,
                false => f.needs.clone(),
            }
        })
        .collect()
}

/// Whether a move from `leave` to `land` goes past `gate`: its way,
/// flat, passes within [`GATE_REACH`] of it, at its height give or take
/// [`GATE_RISE`]. A jump that sets off further from a cracked wall still
/// lands through it.
pub(super) fn past(gate: &Gate, leave: [f32; 3], land: [f32; 3]) -> bool {
    passes(gate.at, leave, land)
}

/// Whether a move from `leave` to `land` goes past what stands at `at`,
/// as it goes past a gate there ([`past`]).
pub fn passes(at: [f32; 3], leave: [f32; 3], land: [f32; 3]) -> bool {
    let (dx, dz) = (land[0] - leave[0], land[2] - leave[2]);
    let long = dx * dx + dz * dz;
    let t = match long > 0.0 {
        true => (((at[0] - leave[0]) * dx + (at[2] - leave[2]) * dz) / long).clamp(0.0, 1.0),
        false => 0.0,
    };
    let across = (at[0] - leave[0] - t * dx).hypot(at[2] - leave[2] - t * dz);
    let (lo, hi) = (leave[1].min(land[1]), leave[1].max(land[1]));
    across <= GATE_REACH && (lo - GATE_RISE..=hi + GATE_RISE).contains(&at[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_landing_through_a_gate_goes_past_it_and_one_wide_of_it_does_not() {
        let wall = Gate {
            hash: None,
            at: [0.0, 0.0, 0.0],
            needs: "smash".into(),
        };
        // Sets off 2.3 m out and lands 1.3 m past it, as by the trail's
        // cracked wall.
        assert!(past(&wall, [-2.2, 0.0, 0.5], [-0.6, 0.6, 1.1]));
        assert!(!past(&wall, [-3.0, 0.0, 3.0], [3.0, 0.0, 3.0]));
        assert!(
            !past(&wall, [-1.0, 5.0, 0.0], [1.0, 5.0, 0.0]),
            "far over it"
        );
    }
}
