//! Floor that runs on under a zone: a level below it, and none of its own.

use std::collections::{BTreeMap, BTreeSet};

use super::{LEVEL, area_of};
use crate::nav::graph::Graph;

/// How far over a floor another is, in m, when Link walks between them.
const ROOM: f32 = 2.0;
/// How much of a piece of floor lies under a zone's own when it's a level
/// below it, as a share of it: a third and more in Zora's River, where the
/// others have under a tenth.
const HIDDEN: f32 = 0.2;

/// Whether a zone's spot `at` is on a floor under face `home`: `home` is then
/// what's over the zone, a roof or a ledge. A spot drawn with no height may
/// be on no floor at all, and tells nothing.
pub fn roofed(graph: &Graph, home: usize, at: [f32; 3]) -> bool {
    let [x, y, z] = at;
    let mut floors = graph.faces_over(x, z);
    y < graph.centers[home][1] - ROOM
        && floors.any(|f| (graph.mesh.height_on(f, x, z)).is_some_and(|h| (h - y).abs() <= LEVEL))
}

/// The pieces of `mine` that run on under face `home`'s, a level below it: a
/// path under a ledge is walked to from where nothing's over it, so a zone's
/// outline has the end of it.
pub fn below(
    graph: &Graph,
    piece: &[usize],
    home: usize,
    mine: impl Fn(usize) -> bool,
) -> BTreeSet<usize> {
    let under = |f: usize| {
        let [x, y, z] = graph.centers[f];
        (graph.faces_over(x, z).filter(|g| piece[*g] == piece[home]))
            .filter_map(|g| graph.mesh.height_on(g, x, z))
            .any(|h| h > y + ROOM)
    };
    let mut shares: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
    for (f, &p) in piece.iter().enumerate() {
        if p != piece[home] && mine(f) {
            let (all, hidden) = shares.entry(p).or_default();
            let area = area_of(graph, f);
            *all += area;
            *hidden += if under(f) { area } else { 0.0 };
        }
    }
    (shares.into_iter())
        .filter(|(_, (all, hidden))| *hidden > all * HIDDEN)
        .map(|(p, _)| p)
        .collect()
}

/// Gives the faces `below` a zone to the one he walks on to them from, none
/// where there's none, so getting down there from it is a drop into that one.
pub fn give_away(
    of: &mut [Option<usize>],
    below: impl Fn(usize) -> bool,
    walks: &[(usize, usize)],
) {
    let mut left: BTreeSet<usize> = (0..of.len()).filter(|f| below(*f)).collect();
    left.iter().for_each(|f| of[*f] = None);
    loop {
        let on: Vec<(usize, usize)> = (walks.iter().copied())
            .filter(|(from, to)| left.contains(to) && of[*from].is_some())
            .collect();
        if on.is_empty() {
            break;
        }
        for (from, to) in on {
            if left.remove(&to) {
                of[to] = of[from];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::zone;
    use super::super::{Level, mains};
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;

    /// Zora's River's path runs in under Upper Grass Platform, whose outline
    /// has the end of it: played on 2026-12-28, he walks under it. The floor
    /// beside the ledge is still the zone's.
    #[test]
    fn a_path_under_a_ledge_is_none_of_it() {
        let floors = [
            quad(0.0, 0.0, 4.0, 4.0, 6.0),
            quad(1.0, 0.0, 6.0, 4.0, 0.0),
            quad(4.0, 5.0, 6.0, 9.0, 0.0),
        ];
        let floors = mesh(&floors);
        let graph = Graph::build(&floors, &[], step_up());
        let mut place = zone([0.0, 0.0, 6.0, 9.0], 6.0);
        place.at = [2.0, 6.0, 2.0];
        place.zone.1 = Level::Near(6.0);
        let dry = (&[false; 3][..], &[false; 3][..], false);
        let to = mains(&graph, &[Some(0); 3], &[0, 1, 2], dry, 0, &place, 9);
        assert_eq!(to, [0, 1, 2]);
        assert_eq!(below(&graph, &[0, 1, 2], 0, |_| true), [1].into());
    }

    /// The spot of Gerudo Fortress's 1 Torch Jail is on its cell's floor, with
    /// the roof 19 m over it. Upper Grass Platform's is on none, 17 m under
    /// its grass.
    #[test]
    fn a_zone_under_a_roof_is_told_by_its_spot() {
        let floors = [
            quad(0.0, 0.0, 4.0, 4.0, 19.0),
            quad(1.0, 0.0, 6.0, 4.0, 0.0),
        ];
        let floors = mesh(&floors);
        let graph = Graph::build(&floors, &[], step_up());
        let roofed = |y| roofed(&graph, 0, [2.0, y, 2.0]);
        assert_eq!([0.2, 5.0, 19.0].map(roofed), [true, false, false]);
    }

    /// The path goes to the zone he walks in from, its far end by the near
    /// one, so off the ledge he drops into that zone.
    #[test]
    fn a_path_below_goes_to_the_zone_he_walks_in_from() {
        let mut of = [Some(0), Some(0), Some(0), Some(1), Some(0)];
        give_away(&mut of, |f| [1, 2, 4].contains(&f), &[(3, 2), (2, 1)]);
        assert_eq!(of, [Some(0), Some(1), Some(1), Some(1), None]);
    }
}
