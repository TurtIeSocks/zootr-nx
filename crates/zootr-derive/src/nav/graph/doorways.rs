//! Doors linked by their doorways: a lockable door's link runs between the
//! floors either side of its doorway, not of its hinge.

use super::{Cross, DOOR_REACH, Graph, Snap, Via};
use zootr_game::placed::Placement;
use zootr_game::warp::{self, Side};

/// How far above or below a doorway the floor either side of it lies at
/// most, in m.
const DOOR_RISE: f32 = 1.0;

impl Graph<'_> {
    /// The graph with the link through each of `doors` in place of the one
    /// it has: posed by the middle of their doorways, so each side's floor
    /// is the one under a spot `off` m from it, or the nearest to it.
    pub fn with_doorways(mut self, doors: &[Placement], off: f32) -> Self {
        let posed = |h: u64| doors.iter().any(|p| p.hash == Some(h));
        for out in &mut self.arcs {
            out.retain(
                |arc| !matches!(arc.cross, Cross::Link { via: Via::Door(Some(h)), .. } if posed(h)),
            );
        }
        for door in doors {
            let [x, y, z] = door.pose.at;
            let side = |side| {
                let [sx, _, sz] = warp::landing_at(&door.pose, side, 1.0);
                let ahead = |q: [f32; 3]| (q[0] - x) * (sx - x) + (q[2] - z) * (sz - z);
                let spot = [x + (sx - x) * off, y, z + (sz - z) * off];
                let under = self.floor(spot, DOOR_RISE).map(|g| Snap {
                    face: g.face,
                    at: [spot[0], g.height, spot[2]],
                });
                under.or_else(|| self.nearest(spot, DOOR_REACH, |_, q| ahead(q) > 0.0))
            };
            if let (Some(front), Some(back)) = (side(Side::Front), side(Side::Back))
                && front.face != back.face
            {
                let via = Via::Door(door.hash);
                self.link(front.face, back.face, via, front.at, back.at);
                self.link(back.face, front.face, via, back.at, front.at);
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::super::step_up;
    use super::super::tests::{door, links};
    use super::*;
    use crate::nav::fixture::{mesh, quad};

    #[test]
    fn a_doorways_link_takes_the_place_of_its_doors_own() {
        needs_names!();
        // Posed by its hinge, the door links the far room to the near one's
        // side. Its doorway lies between two floors nearer by.
        let m = mesh(&[
            quad(0.0, -3.0, 2.0, 0.0, 0.0),
            quad(0.0, 3.5, 2.0, 7.0, 0.0),
            quad(0.0, 0.2, 2.0, 2.0, 0.0),
        ]);
        let g = Graph::build(&m, &[door([1.0, 0.0, 2.8])], step_up());
        assert!(links(&g, 2).contains(&(1, Via::Door(Some(7)))));
        let g = g.with_doorways(&[door([1.0, 0.0, 0.1])], 0.7);
        assert!(links(&g, 0).contains(&(2, Via::Door(Some(7)))));
        assert!(links(&g, 2).contains(&(0, Via::Door(Some(7)))));
        assert!(!links(&g, 2).contains(&(1, Via::Door(Some(7)))));
    }
}
