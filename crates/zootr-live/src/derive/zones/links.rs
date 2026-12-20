//! A leaf's links: one per from part, to part and kind of move, its need
//! every way the clean slate found between the two by that kind.

use std::collections::{BTreeMap, BTreeSet};

use crate::map::zone_links::{Parts, ZoneLink, need};
use crate::rules::rooms::{Key, Via};

/// The ways the clean slate found from one written part to another by
/// one kind of move.
pub(super) struct Move<'p> {
    pub from: Key,
    pub to: Key,
    pub via: Via,
    pub ways: Vec<&'p ZoneLink>,
}

/// Each move between two of `parts`' parts `key` letters, in key order.
pub(super) fn moves<'p>(parts: &'p Parts, key: &[Option<Key>]) -> Vec<Move<'p>> {
    let mut by: BTreeMap<(Key, Key, Via), Vec<&ZoneLink>> = BTreeMap::new();
    for l in &parts.links {
        let (a, b) = (parts.part[l.from], parts.part[l.to]);
        if let (Some(ka), Some(kb)) = (key[a], key[b])
            && a != b
        {
            by.entry((ka, kb, l.via)).or_default().push(l);
        }
    }
    (by.into_iter())
        .map(|((from, to, via), ways)| Move {
            from,
            to,
            via,
            ways,
        })
        .collect()
}

impl Move<'_> {
    /// Every way's need joined by `or`, as the clean slate joins them.
    pub fn needs(&self) -> String {
        need(&self.ways.iter().map(|l| l.needs.clone()).collect())
    }

    /// The move in words, with the numbers it has.
    pub fn why(&self) -> String {
        let ways = &self.ways;
        let rise = |l: &&ZoneLink| l.land[1] - l.leave[1];
        let flat = |l: &&ZoneLink| (l.land[0] - l.leave[0]).hypot(l.land[2] - l.leave[2]);
        let rises: Vec<f32> = ways.iter().map(rise).collect();
        let heights: Vec<f32> = rises.iter().map(|r| r.abs()).collect();
        let what = match self.via {
            Via::Drop | Via::Fall => format!("drop {}", span(&heights)),
            Via::Jump | Via::Hover => {
                let mut gap = format!("gap {}", span(&ways.iter().map(flat).collect::<Vec<_>>()));
                let most = |sign: f32| rises.iter().map(|r| r * sign).fold(0.0, f32::max);
                for (sign, word) in [(-1.0, "falling"), (1.0, "rising")] {
                    if most(sign) >= MEASURED {
                        gap = format!("{gap}, {word} up to {:.1} m", most(sign));
                    }
                }
                gap
            }
            Via::Climb | Via::Step => {
                let way = match () {
                    _ if rises.iter().all(|&r| r > 0.0) => " up",
                    _ if rises.iter().all(|&r| r < 0.0) => " down",
                    _ => "",
                };
                format!("{}{way} {}", self.via.word(), span(&heights))
            }
            Via::Hookshot | Via::Longshot => {
                let reach = |l: &&ZoneLink| crate::nav::graph::dist(l.leave, l.land);
                let reach: Vec<f32> = ways.iter().map(reach).collect();
                format!("{} pull {}", self.via.word(), span(&reach))
            }
            Via::Door => "through a door".into(),
            Via::Crawl => "through a crawl".into(),
            Via::Ride => "a bean plant's ride".into(),
            Via::Event => "a scene moves him".into(),
            other => other.word().into(),
        };
        match ways.len() {
            1 => what,
            n => format!("{what}, {n} ways"),
        }
    }
}

/// Under this, in m, a jump's rise or fall goes unsaid.
const MEASURED: f32 = 0.5;

/// `values` as "1.8 m", or "1.8 to 2.6 m".
fn span(values: &[f32]) -> String {
    let lo = values.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = values.iter().copied().fold(0.0, f32::max);
    match format!("{lo:.1}") == format!("{hi:.1}") {
        true => format!("{hi:.1} m"),
        false => format!("{lo:.1} to {hi:.1} m"),
    }
}

/// What cuts part `k` off from the rest: each kind of move into it and
/// out of it, with its need.
pub(super) fn cut_off(moves: &[Move], k: Key) -> String {
    let side = |into: bool| {
        let ends = |m: &&Move| if into { m.to == k } else { m.from == k };
        let words: BTreeSet<String> = (moves.iter().filter(ends))
            .map(|m| format!("{} ({})", m.via.word(), m.needs()))
            .collect();
        match words.is_empty() {
            true => "nothing".to_owned(),
            false => Vec::from_iter(words).join(", "),
        }
    };
    format!("zones: in by {}; out by {}", side(true), side(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::zone_links::Needs;

    fn way(via: Via, leave: [f32; 3], land: [f32; 3], needs: &[&str]) -> ZoneLink {
        ZoneLink {
            from: 0,
            to: 1,
            via,
            leave,
            land,
            by: None,
            needs: needs.iter().map(|w| (*w).to_owned()).collect::<Needs>(),
        }
    }

    /// Two drops and a jump between the same two parts: the drops are one
    /// link, their heights in its why, and the jump one of its own.
    #[test]
    fn a_move_is_one_link_a_kind_with_its_numbers() {
        let drops = [
            way(Via::Drop, [0.0, 3.0, 0.0], [1.0, 1.2, 0.0], &[]),
            way(Via::Drop, [0.0, 3.0, 0.0], [1.0, 0.4, 0.0], &["lens"]),
        ];
        let jump = way(Via::Jump, [0.0, 3.0, 0.0], [3.0, 2.0, 4.0], &["hover-jump"]);
        let drop = Move {
            from: Key(0),
            to: Key(1),
            via: Via::Drop,
            ways: drops.iter().collect(),
        };
        assert_eq!(drop.needs(), "always");
        assert_eq!(drop.why(), "drop 1.8 to 2.6 m, 2 ways");
        let leap = Move {
            via: Via::Jump,
            ways: vec![&jump],
            ..drop
        };
        assert_eq!(leap.needs(), "hover-jump");
        assert_eq!(leap.why(), "gap 5.0 m, falling up to 1.0 m");
        let off = cut_off(&[leap], Key(1));
        assert_eq!(off, "zones: in by jump (hover-jump); out by nothing");
    }
}
