//! Where Link carries a Cucco to: from where one stands, over floor he walks
//! with his hands full, and on from where he glides to with it.

use zootr_game::known::{ActorName, actor};
use zootr_game::placed::Placement;

use super::*;

/// The Cuccos he picks up as a child.
const CUCCOS: [&ActorName; 5] = [
    actor::ANIMAL_CUCCO_CATCH_CUCCO,
    actor::ANIMAL_CUCCO_FIND_OUT_CUCCO,
    actor::ANIMAL_CUCCO_GERUDO_VALLEY,
    actor::ANIMAL_CUCCO_HRL_CITY,
    actor::ANIMAL_CUCCO_SAVE_POSITION,
];

/// How far from the floor a Cucco is placed, in m.
const NEAR: f32 = 2.0;

/// The faces of `graph` the Cuccos among `placed` stand on in `state`.
pub fn cuccos(graph: &Graph, placed: &[Placement], state: &impl State) -> Vec<usize> {
    (placed.iter())
        .filter(|p| CUCCOS.iter().any(|c| c.get() == p.name))
        .filter(|p| state.there(p.hash, p.presence.as_ref()))
        .filter_map(|p| Some(graph.nearest_floor(p.pose.at, NEAR, |_| true)?.face))
        .collect()
}

/// Whether he takes `s` with a Cucco over his head: nothing is asked of him,
/// and he needs no hand for it.
fn carries(s: &Step) -> bool {
    s.asks.is_empty() && s.crossing.via != Via::Climb
}

/// Adds to `had`, the faces he's carried one to, those he walks on to from
/// `start`. Returns the ones that are new.
pub fn on(steps: &[Step], out: &[Vec<usize>], had: &mut [bool], start: Vec<usize>) -> Vec<usize> {
    let mut next = start;
    let mut new = vec![];
    while let Some(f) = next.pop() {
        if std::mem::replace(&mut had[f], true) {
            continue;
        }
        new.push(f);
        let ways = out[f].iter().map(|i| &steps[*i]);
        next.extend(ways.filter(|s| carries(s)).map(|s| s.crossing.to));
    }
    new
}

#[cfg(test)]
mod tests {
    use super::super::asks::tests::over;
    use super::*;

    /// Over floor he walks, and no further than what asks something of him or
    /// takes his hands.
    #[test]
    fn he_carries_one_only_where_he_walks() {
        let ways = [
            (0, 1, Via::Walk, vec![]),
            (1, 2, Via::Drop, vec![]),
            (1, 3, Via::Climb, vec![]),
            (2, 4, Via::Swim, vec![Ask::Swim]),
            (2, 5, Via::Jump, vec![Ask::Jump]),
        ];
        let steps = ways.map(|(from, to, via, asks)| Step {
            crossing: over(from, to, via, 1.0, 0.0),
            asks,
            far: 0.0,
        });
        let mut out = vec![vec![]; 6];
        for (i, s) in steps.iter().enumerate() {
            out[s.crossing.from].push(i);
        }
        let mut had = vec![false; 6];
        let mut new = on(&steps, &out, &mut had, vec![0]);
        new.sort_unstable();
        assert_eq!(new, [0, 1, 2]);
        assert!(
            on(&steps, &out, &mut had, vec![1]).is_empty(),
            "had already"
        );
        assert_eq!(on(&steps, &out, &mut had, vec![5]), [5]);
    }
}
