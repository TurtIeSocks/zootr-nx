//! Where a bean's leaf carries Link: from the soil it grows in to each floor
//! he gets off it onto, as derive reads the rides.

use zootr_game::soils::soils;

use super::*;
use crate::derive::rooms::{Off, beans};

/// How far from the floor a soil is placed, in m.
const NEAR: f32 = 2.0;

/// A bean: its word, and where its soil is.
pub type Bean = (String, [f32; 3]);

/// What getting off a leaf by `off` asks, and how far across it is.
fn asks(off: Option<Off>) -> (Option<Ask>, f32) {
    match off {
        None | Some(Off::Step) => (None, 0.0),
        Some(Off::Jump(far) | Off::Leap(far, _)) => (Some(Ask::Jump), far),
        Some(Off::Hover(far)) => (Some(Ask::Hover), far),
    }
}

/// The rides from `map`'s soils over `graph`, onto the faces `on` takes: the
/// beans ([`Ask::Ride`]), and each way off a leaf.
pub fn rides(
    (romfs, map, book): (&Romfs, &MapName, &Book),
    level: &crate::nav::Level,
    graph: &Graph,
    jumps: &Jumps,
    on: impl Fn(usize) -> bool,
) -> Result<(Vec<Bean>, Vec<Step>)> {
    let soils = soils(romfs)?;
    let (mut grown, mut found) = (vec![], vec![]);
    for ride in beans::rides(&soils, map) {
        let Some(soil) = graph.nearest_floor(ride.from, NEAR, &on) else {
            continue;
        };
        let bean = Ask::Ride(grown.len());
        grown.push((book.bean_in(ride.soil), ride.from));
        let (offs, _) = beans::offs(romfs, level, graph, &ride, jumps)?;
        found.extend(offs.into_iter().filter(|o| on(o.0)).map(|(to, way, l)| {
            let (ask, far) = asks(l.map(|l| l.off));
            Step {
                crossing: Crossing {
                    from: soil.face,
                    to,
                    leave: way.0,
                    land: way.1,
                    via: Via::Ride,
                    by: Some(ride.plant),
                },
                asks: std::iter::once(bean).chain(ask).collect(),
                far,
            }
        }));
    }
    Ok((grown, found))
}

#[cfg(test)]
mod tests {
    use super::super::asks::tests::over;
    use super::*;

    #[test]
    fn what_he_gets_off_by_is_asked_for() {
        assert_eq!(asks(Some(Off::Step)), (None, 0.0));
        assert_eq!(asks(Some(Off::Leap(1.5, 2.0))), (Some(Ask::Jump), 1.5));
        assert_eq!(asks(Some(Off::Hover(4.0))), (Some(Ask::Hover), 4.0));
    }

    /// A ride stays one, whatever he gets off the leaf by.
    #[test]
    fn a_ride_he_jumps_off_is_a_ride() {
        let step = Step {
            crossing: over(0, 1, Via::Ride, 1.0, 0.0),
            asks: vec![Ask::Ride(0), Ask::Jump],
            far: 1.0,
        };
        assert_eq!(step.via(), Via::Ride);
    }
}
