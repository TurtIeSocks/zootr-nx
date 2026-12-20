//! A leaf's links: one per from part, to part and kind of move, its need
//! every way the clean slate found between the two by that kind. Your
//! spot link stands in for the moves between its parts by its `via`, or
//! adds one, as it does in today's derive: `needs = "never"` only removes.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, ensure};

use super::hand::Hand;
use super::rooms::Node;
use crate::map::zone_links::{ZoneLink, need};
use crate::rules::rooms::{SpotLink, Via};

/// The ways the clean slate found from one written part to another by
/// one kind of move.
pub(super) struct Move<'p> {
    pub from: Node,
    pub to: Node,
    pub via: Via,
    pub ways: Vec<&'p ZoneLink>,
    /// Your spot link that stands for it, in place of any ways.
    pub hand: Option<&'p SpotLink>,
}

/// Each move by `links` between two of the parts `key` letters (`part`
/// gives each zone's), in room and key order, with `hand`'s links laid
/// over them.
pub(super) fn moves<'p>(
    links: &'p [ZoneLink],
    part: &[usize],
    key: &[Option<Node>],
    hand: &[Hand<'p>],
) -> Result<Vec<Move<'p>>> {
    let mut by: BTreeMap<(Node, Node, Via), Move> = BTreeMap::new();
    for l in links {
        let (a, b) = (part[l.from], part[l.to]);
        if let (Some(from), Some(to)) = (key[a], key[b])
            && a != b
        {
            let way = Move {
                from,
                to,
                via: l.via,
                ways: vec![],
                hand: None,
            };
            by.entry((from, to, l.via)).or_insert(way).ways.push(l);
        }
    }
    for h in hand {
        let (Some(from), Some(to)) = (key[h.from], key[h.to]) else {
            continue;
        };
        let via = h.link.via;
        let took = by.remove(&(from, to, via)).is_some();
        ensure!(
            took || !h.never(),
            "{}: needs \"never\", but derive has no move there by {} to remove",
            h.link.origin,
            via.word()
        );
        if !h.never() {
            let link = Some(h.link);
            let way = Move {
                from,
                to,
                via,
                ways: vec![],
                hand: link,
            };
            by.insert((from, to, via), way);
        }
    }
    Ok(by.into_values().collect())
}

impl Move<'_> {
    /// Every way's need joined by `or`, as the clean slate joins them, or
    /// your link's.
    pub fn needs(&self) -> String {
        match self.hand {
            Some(l) => l.needs.clone(),
            None => need(&self.ways.iter().map(|l| l.needs.clone()).collect()),
        }
    }

    /// Whether it's a guess: only your link can say so.
    pub fn guess(&self) -> bool {
        self.hand.is_some_and(|l| l.guess)
    }

    /// The move in words, with the numbers it has, or your link's why as
    /// today's derive writes it.
    pub fn why(&self) -> String {
        if let Some(l) = self.hand {
            return format!("confirmed: {}", l.why);
        }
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
/// out of it, with its need. One no way in `reached` is written only for
/// your pin in it.
pub(super) fn cut_off(moves: &[Move], k: Node, reached: bool) -> String {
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
    match reached {
        true => format!("zones: in by {}; out by {}", side(true), side(false)),
        false => format!(
            "zones: no move derive knows leads in from a way in, kept for your pin; out by {}",
            side(false)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::zone_links::Needs;
    use crate::rules::rooms::Key;

    /// Part `k` of room 1.
    fn at(k: u16) -> Node {
        Node {
            room: 1,
            key: Key(k),
        }
    }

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
            from: at(0),
            to: at(1),
            via: Via::Drop,
            ways: drops.iter().collect(),
            hand: None,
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
        let off = cut_off(&[leap], at(1), true);
        assert_eq!(off, "zones: in by jump (hover-jump); out by nothing");
        let pinned = cut_off(&[], at(1), false);
        assert!(
            pinned.starts_with("zones: no move derive knows leads in"),
            "{pinned}"
        );
    }

    /// Your spot link stands in for the moves between its parts by its
    /// via, adds one where there's none, and one that needs `never` only
    /// removes.
    #[test]
    fn your_spot_link_takes_the_place_of_the_moves_by_its_via() {
        let links = [
            way(Via::Drop, [0.0, 3.0, 0.0], [1.0, 1.2, 0.0], &[]),
            ZoneLink {
                to: 2,
                ..way(Via::Jump, [0.0, 3.0, 0.0], [3.0, 3.0, 0.0], &[])
            },
        ];
        let part = [0, 1, 2];
        let key = [Some(at(0)), Some(at(1)), Some(at(2))];
        let climb = super::super::hand::fake("1,0,1", "2,0,1", "climb", "drop");
        let pull = super::super::hand::fake("1,0,1", "3,0,1", "hookshot", "hookshot");
        let cut = super::super::hand::fake("1,0,1", "3,0,1", "never", "jump");
        let hand = |link, to| Hand { from: 0, to, link };
        let laid = moves(
            &links,
            &part,
            &key,
            &[hand(&climb, 1), hand(&pull, 2), hand(&cut, 2)],
        )
        .unwrap();
        let words: Vec<(Node, &str, String, String)> = (laid.iter())
            .map(|m| (m.to, m.via.word(), m.needs(), m.why()))
            .collect();
        assert_eq!(
            words,
            [
                (at(1), "drop", "climb".into(), "confirmed: fake".into()),
                (
                    at(2),
                    "hookshot",
                    "hookshot".into(),
                    "confirmed: fake".into()
                ),
            ]
        );
        let again = moves(&links, &part, &key, &[hand(&cut, 2), hand(&cut, 2)]);
        let err = format!("{:#}", again.err().expect("a second removal finds nothing"));
        assert!(err.contains("no move there by jump"), "{err}");
    }
}
