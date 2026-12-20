//! The clean slate's Lens (the maintainer, 2026-12-19): logic plays a
//! Link who doesn't know where a map's fake walls and holes are.
//!
//! 1. Through a fake wall, or into or out of its doorway's footprint, takes
//!    the Lens.
//! 2. So does stepping onto floor beside a hole, unless he walks along such
//!    floor.
//! 3. So does going down a hole: logic sends no one looking for a hole he
//!    can't see. A hole that lies across his way takes none: he falls in
//!    without it, so a walk onto its rim also leads down it
//!    ([`Lens::with_falls`]).
//! 4. Nor does the only way on from a part ([`Lens::only_ways`]).
//! 5. A fake wall takes it either way: what a part's way in paid lends
//!    nothing to a way back out through one ([`again`]).

use std::collections::{BTreeMap, BTreeSet};

use super::{Needs, ZoneLink, parted};
use crate::map::zones::Floor;
use crate::nav::lens;
use crate::rules::rooms::Via;

/// The word a Link who doesn't know the Well's fake walls and holes takes
/// past each.
pub(super) const LENS: &str = "lens";

/// A floor's fake walls and holes, as its links meet them.
pub(super) struct Lens<'a> {
    floor: &'a Floor,
    /// Its fake walls, by placement hash.
    walled: BTreeSet<u64>,
    /// Its fake walls and holes.
    fakes: BTreeSet<u64>,
}

impl<'a> Lens<'a> {
    pub(super) fn of(floor: &'a Floor) -> Self {
        let (walls, holes) = (&floor.level.fake_walls, &floor.level.holes);
        Self {
            floor,
            walled: walls.iter().filter_map(|w| w.hash).collect(),
            fakes: (walls.iter().chain(holes)).filter_map(|w| w.hash).collect(),
        }
    }

    /// Whether the placement `hash` is a fake wall or a hole.
    pub(super) fn fake(&self, hash: u64) -> bool {
        self.fakes.contains(&hash)
    }

    /// Whether a move goes through a fake wall, its footprint included.
    fn hides(&self, from: usize, to: usize, leave: [f32; 3], land: [f32; 3]) -> bool {
        let door = |z: usize| self.floor.zones[z].doorway;
        let wall = |z: usize| door(z).is_some_and(|h| self.walled.contains(&h));
        lens::across(&self.floor.level.fake_walls, leave, land)
            || (door(from) != door(to) && (wall(from) || wall(to)))
    }

    pub(super) fn hidden(&self, l: &ZoneLink) -> bool {
        self.hides(l.from, l.to, l.leave, l.land)
    }

    fn pit(&self, zone: usize) -> bool {
        self.floor.zones[zone].pit
    }

    /// The Lens's word, where a move takes it: through a fake wall, or
    /// onto floor beside a hole unless walked along it.
    pub(super) fn word(
        &self,
        from: usize,
        to: usize,
        via: Via,
        leave: [f32; 3],
        land: [f32; 3],
    ) -> Option<String> {
        let along = self.pit(from) && matches!(via, Via::Walk | Via::Step);
        (self.hides(from, to, leave, land) || (self.pit(to) && !along)).then(|| LENS.to_owned())
    }

    /// Each rim, a zone of floor beside a hole, with its hole.
    fn rims(&self) -> BTreeMap<usize, usize> {
        let holes = &self.floor.level.holes;
        (self.floor.zones.iter().enumerate())
            .filter(|(_, z)| z.pit)
            .filter_map(|(i, z)| Some((i, lens::hole_beside(holes, z.label)?)))
            .collect()
    }

    /// `links` with the falls. Down a hole takes the Lens. Where the hole
    /// lies across his way ([`across`]) it takes none: he steps onto its
    /// rim and falls in, so the way onto the rim leads down the hole with
    /// no Lens either.
    pub(super) fn with_falls(&self, mut links: Vec<ZoneLink>) -> Vec<ZoneLink> {
        let holes = &self.floor.level.holes;
        let fall = |l: &ZoneLink| l.via == Via::Drop && lens::down(holes, l.leave, l.land);
        let rims = self.rims();
        let mut ways: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for l in links.iter().filter(|l| !lens::down(holes, l.leave, l.land)) {
            ways.entry(l.from).or_default().push(l.to);
        }
        let across = across(&rims, &ways);
        let crossed = |hole: Option<usize>| hole.is_some_and(|h| across.contains(&h));
        for l in links.iter_mut().filter(|l| fall(l)) {
            if !crossed(lens::hole_beside(holes, l.leave)) {
                l.needs.insert(LENS.to_owned());
            }
        }
        let rim = |l: &ZoneLink| {
            crossed(rims.get(&l.to).copied())
                && !self.pit(l.from)
                && matches!(l.via, Via::Walk | Via::Step)
                && !self.hidden(l)
        };
        let falls: Vec<&ZoneLink> = (links.iter())
            .filter(|l| fall(l) && self.pit(l.from))
            .collect();
        let mut seen = BTreeSet::new();
        let fell: Vec<ZoneLink> = (links.iter().filter(|l| rim(l)))
            .flat_map(|on| {
                (falls.iter())
                    .filter(move |f| f.from == on.to)
                    .map(move |f| (on, f))
            })
            .filter_map(|(on, f)| {
                let needs: Needs = (on.needs.iter())
                    .filter(|w| *w != LENS)
                    .chain(&f.needs)
                    .cloned()
                    .collect();
                let new = on.from != f.to && seen.insert((on.from, f.to, needs.clone()));
                new.then_some(ZoneLink {
                    from: on.from,
                    to: f.to,
                    via: Via::Drop,
                    leave: on.leave,
                    land: f.land,
                    by: f.by,
                    needs,
                })
            })
            .collect();
        links.into_iter().chain(fell).collect()
    }

    /// `links` with no Lens on the only way on from where Link stands:
    /// back out of a nook behind a fake wall is the way he came in. Nor on
    /// the way back through one on the only way on from where he starts
    /// (`starts`, by zone): the Well's entrance runs into its fake wall.
    pub(super) fn only_ways(&self, links: &[ZoneLink], starts: &[usize]) -> Vec<ZoneLink> {
        let part = parted(self.floor.zones.len(), links);
        let out = |l: &ZoneLink| part[l.from] != part[l.to];
        let seen = |l: &ZoneLink| !self.hidden(l);
        let open: BTreeSet<usize> = (links.iter())
            .filter(|l| out(l) && seen(l))
            .map(|l| part[l.from])
            .collect();
        let only = |l: &ZoneLink| out(l) && !open.contains(&part[l.from]);
        let front: BTreeSet<(usize, usize)> = (links.iter())
            .filter(|l| only(l) && starts.iter().any(|&s| part[s] == part[l.from]))
            .map(|l| (part[l.to], part[l.from]))
            .collect();
        (links.iter())
            .map(|l| {
                let mut l = l.clone();
                if only(&l) || (!seen(&l) && front.contains(&(part[l.from], part[l.to]))) {
                    l.needs.remove(LENS);
                }
                l
            })
            .collect()
    }
}

/// Where each move of `links` through a fake wall that takes the Lens
/// leaves and lands, for [`again`].
pub(super) fn walled(lens: &Lens, links: &[ZoneLink]) -> Vec<([f32; 3], [f32; 3])> {
    (links.iter())
        .filter(|l| l.needs.contains(LENS) && lens.hidden(l))
        .map(|l| (l.leave, l.land))
        .collect()
}

/// `links` with the Lens again on each move through a fake wall that
/// took it (`walled`), once the words Link holds in a part are dropped:
/// paying it on the way in lends it to no way back out through a wall.
pub(super) fn again(links: &mut [ZoneLink], walled: &[([f32; 3], [f32; 3])]) {
    let through = |l: &&mut ZoneLink| walled.contains(&(l.leave, l.land));
    for l in links.iter_mut().filter(through) {
        l.needs.insert(LENS.to_owned());
    }
}

/// The holes that lie across his way: one with floor beside it that he
/// reaches from another of its `rims` (each rim's hole, by zone) only
/// over a hole, by none of `ways` (the zones each zone's other moves
/// lead to). Dead Hand's room lies under one, between a door and the
/// chest past it.
fn across(rims: &BTreeMap<usize, usize>, ways: &BTreeMap<usize, Vec<usize>>) -> BTreeSet<usize> {
    let reached = |rim: usize| {
        let mut seen = BTreeSet::from([rim]);
        let mut todo = vec![rim];
        while let Some(z) = todo.pop() {
            let next = ways.get(&z).into_iter().flatten();
            todo.extend(next.filter(|&&n| seen.insert(n)));
        }
        seen
    };
    (rims.iter())
        .filter(|&(&rim, hole)| {
            let seen = reached(rim);
            (rims.iter()).any(|(other, h)| h == hole && !seen.contains(other))
        })
        .map(|(_, &hole)| hole)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hole 0 fills the floor between its rims 1 and 2: no way round
    /// joins them. Hole 1 has floor round it, rim 5 to rim 6 through 7.
    #[test]
    fn a_hole_lies_across_his_way_when_no_way_round_joins_its_rims() {
        let rims = BTreeMap::from([(1, 0), (2, 0), (5, 1), (6, 1)]);
        let ways = BTreeMap::from([
            (1, vec![9]),
            (9, vec![1]),
            (5, vec![7]),
            (7, vec![5, 6]),
            (6, vec![7]),
        ]);
        assert_eq!(across(&rims, &ways), BTreeSet::from([0]));
    }

    /// A move through a fake wall takes the Lens whichever way it goes:
    /// the hall's main floor and the west end past its fake wall.
    #[test]
    fn a_fake_wall_takes_the_lens_both_ways() {
        let Some(parts) = super::super::tests::well() else {
            return;
        };
        let zone = |at| parts.zone(at).expect("floor there");
        let (hall, end) = (zone([0.9, 100.0, -15.9]), zone([-13.1, 100.0, -24.9]));
        for (from, to) in [(hall, end), (end, hall)] {
            let walks: Vec<&ZoneLink> = (parts.links.iter())
                .filter(|l| (l.from, l.to, l.via) == (from, to, Via::Walk))
                .collect();
            assert!(!walks.is_empty(), "no walk {from} to {to}");
            for l in walks {
                assert!(l.needs.contains(LENS), "{from} to {to}: {l:?}");
            }
        }
    }

    /// Dead Hand's room lies under a hole that fills the floor between a
    /// door and a chest: he falls in with no Lens, and with no walk onto
    /// its rim first.
    #[test]
    fn the_fall_into_dead_hands_room_takes_no_lens() {
        let Some(parts) = super::super::tests::well() else {
            return;
        };
        let zone = |at| parts.zone(at).expect("floor there");
        let (door, room) = (zone([0.0, 102.2, -94.4]), zone([-1.1, 92.3, -96.8]));
        let fall = |l: &&ZoneLink| (l.from, l.to, l.via) == (door, room, Via::Drop);
        assert!(parts.links.iter().filter(fall).any(|l| l.needs.is_empty()));
    }
}
