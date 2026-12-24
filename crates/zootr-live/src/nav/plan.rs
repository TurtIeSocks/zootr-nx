//! The route to a placement of the map Link is in, without moving him.

use std::fmt;
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::here;
use crate::dev::Dev;
use crate::dev::evidence::called;
use crate::live::Memory;
use crate::target::Picked;
use zootr_derive::nav::route::{self, NoRoute, Route};
use zootr_derive::nav::{Level, kinds};
use zootr_game::checks::xyz;

/// A route to a placement of the map.
#[derive(Debug, Serialize)]
pub struct Plan {
    pub map: String,
    pub name: String,
    /// Its placement's, `None` for a drop no placement made.
    pub hash: Option<u64>,
    pub goal: [f32; 3],
    #[serde(flatten)]
    pub route: Route,
}

/// `e`, when it is no route to the placement `name`, marked as one to a
/// ladder or a climbable wall if that is what it is.
fn climbing(e: anyhow::Error, name: &str) -> anyhow::Error {
    match e.downcast::<NoRoute>() {
        Ok(no) => NoRoute {
            climb: kinds::climbs(name),
            ..no
        }
        .into(),
        Err(e) => e,
    }
}

/// The route from `from` to `picked` in `level`.
pub fn plan_to(level: &Level, from: [f32; 3], picked: &Picked) -> Result<Plan> {
    let goal = picked.placement(level)?;
    let graph = level.graph();
    Ok(Plan {
        map: level.map.to_string(),
        route: route::plan(&graph, from, goal.pose.at).map_err(|e| climbing(e, &goal.name))?,
        hash: goal.hash,
        goal: goal.pose.at,
        name: goal.name,
    })
}

/// The route from where Link is in the running game to `picked` in his map,
/// without moving him.
pub fn read<M: Memory>(dev: &Dev<M>, romfs: &Romfs, game: &Path, picked: &Picked) -> Result<Plan> {
    let goal = |level: &Level| Ok(picked.placement(level)?.pose.at);
    let level = here::routed(dev, romfs, game, goal)?;
    plan_to(&level, dev.link()?, picked)
}

impl fmt::Display for Plan {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(
            f,
            "Route in {} to {} at {}: {} waypoints, {:.1} m",
            self.map,
            called(&self.name, self.hash),
            xyz(self.goal),
            self.route.waypoints.len(),
            self.route.length
        )?;
        for (i, w) in self.route.waypoints.iter().enumerate() {
            let last = i + 1 == self.route.waypoints.len();
            write!(f, "{:>2}  {}  {}", i + 1, xyz(w.at), w.via)?;
            if !last {
                writeln!(f)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;
    use ounce_formats::vec3::flat;

    use super::*;
    use zootr_derive::nav::fixture::{mesh, quad};
    use zootr_derive::nav::graph::{Cross, Via};
    use zootr_game::known::{MapName, map};

    #[test]
    fn no_route_to_a_ladder_or_a_wall_points_to_climb_and_to_a_pot_doesnt() {
        use zootr_derive::nav::fixture::placed;
        let islands = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 0.0),
            quad(10.0, 0.0, 14.0, 4.0, 0.0),
        ]);
        let at = [12.0, 0.0, 2.0];
        let level = Level::new(
            &MapName::of("FakeHill_Child"),
            islands,
            vec![
                placed("Obj_FakeLadder", Some(1), at),
                placed("Land_FakeIvyClimbable_A_01", Some(2), at),
                placed("Obj_FakePot", Some(3), at),
            ],
        );
        let said = |hash| {
            format!(
                "{:#}",
                plan_to(&level, [2.0, 0.0, 2.0], &Picked::Hash(hash)).unwrap_err()
            )
        };
        assert_eq!(said(1), "no route, a climb: `climb` rides it");
        assert_eq!(said(2), "no route, a climb: `climb` rides it");
        assert_eq!(said(3), "no route");
    }

    /// Mido's house chest in Kokiri Forest. The runs D start stands on the
    /// hill by Link's house, which the mesh leaves only by vines (climbing
    /// is not a link yet), so there is no route from it. From the forest
    /// floor the route goes in at Mido's door, whose link the graph has both
    /// ways.
    #[test]
    fn a_route_from_the_forest_floor_goes_in_at_mido_s_door() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
        let level = Level::of(&romfs, game, map::KOKIRI_FOREST_CHILD).unwrap();
        let (chest, door) = (
            Picked::Hash(Check::KFMidosBottomLeftChest.hash()),
            oot_api::Placement::KFMidosHouseChildDoor.hash(),
        );
        let graph = level.graph();
        let door_links = graph.arcs.iter().flatten().filter(
            |a| matches!(a.cross, Cross::Link { via: Via::Door(Some(h)), .. } if h == door),
        );
        assert_eq!(door_links.count(), 2);

        let plan = plan_to(&level, [-31.0, 110.0, -20.0], &chest).unwrap();
        let at = (level.placed)
            .iter()
            .find(|p| p.hash == Some(door))
            .unwrap()
            .pose
            .at;
        let spots: Vec<_> = plan.route.waypoints.iter().map(|w| w.at).collect();
        assert!(
            spots[0][2] > at[2] && spots.last().unwrap()[2] < at[2],
            "{plan}"
        );
        let nearest = spots.iter().map(|&s| flat(s, at)).fold(f32::MAX, f32::min);
        assert!(nearest < 1.5, "{nearest} from the door in {plan}");
        assert!(flat(*spots.last().unwrap(), [-50.3, 112.3, -42.0]) < 1.5);

        // From the ledge above, the way down is the vine wall.
        let down = plan_to(&level, [-32.0, 121.2, -65.2], &chest).unwrap();
        let vias = down.route.waypoints.iter().map(|w| w.via);
        assert!(vias.clone().any(|v| matches!(v, Via::Climb(_))), "{down}");
    }
}
