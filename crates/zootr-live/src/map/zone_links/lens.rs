//! The clean slate's Lens (the maintainer, 2026-12-19): logic plays a
//! Link who doesn't know where a map's fake walls and holes are.
//!
//! 1. Through a fake wall, or into or out of its doorway's footprint, takes
//!    the Lens.
//! 2. So does stepping onto floor beside a hole, unless he walks along such
//!    floor.
//! 3. Down a hole takes none: he falls in without it, so a walk onto a
//!    hole's rim also leads down it ([`Lens::with_falls`]).
//! 4. Nor does the only way on from a part ([`Lens::only_ways`]).

use std::collections::BTreeSet;

use super::{Needs, ZoneLink, parted};
use crate::map::zones::Floor;
use crate::nav::lens;
use crate::rules::rooms::Via;

/// The word a Link who doesn't know the Well's fake walls and holes takes
/// past each.
const LENS: &str = "lens";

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
    /// Down a hole is no such way: without the Lens he falls in all the
    /// same (Dead Hand's room).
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

    /// `links` with the falls: without the Lens he steps onto a hole's rim
    /// and falls in, so the way onto it leads down the hole with no Lens
    /// (Dead Hand's room).
    pub(super) fn with_falls(&self, links: Vec<ZoneLink>) -> Vec<ZoneLink> {
        let holes = &self.floor.level.holes;
        let rim = |l: &ZoneLink| {
            self.pit(l.to)
                && !self.pit(l.from)
                && matches!(l.via, Via::Walk | Via::Step)
                && !self.hidden(l)
        };
        let falls: Vec<&ZoneLink> = (links.iter())
            .filter(|l| {
                l.via == Via::Drop && self.pit(l.from) && lens::down(holes, l.leave, l.land)
            })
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
