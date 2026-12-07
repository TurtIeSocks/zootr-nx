//! The rule files' rides: ways between two maps no exit in the game's data
//! takes, like an owl's flight. Each leaves from its map, or a region of
//! it, and lands on another map's arrival point.

use anyhow::{Context, Result};

use super::regions::spelled;
use super::{Build, Edge, eras_of};

impl Build<'_> {
    /// Each ride's edge, in every era its map has.
    pub(super) fn ride_edges(&self) -> Result<Vec<Edge>> {
        let mut edges = Vec::new();
        for ride in &self.book.rides {
            let start = (self.scan.starts.iter())
                .find(|(node, start)| *node == ride.to && spelled(start) == ride.lands)
                .map(|(_, start)| start)
                .with_context(|| format!("{} has no arrival {}", ride.to, ride.lands))?;
            let from = match &ride.region {
                Some(region) => self.in_region(&ride.from, region)?,
                None => ride.from.clone(),
            };
            let need = self.book.need(&ride.expr, self.ctx)?;
            for era in eras_of(&self.scan.places, &ride.from) {
                edges.push(Edge {
                    from: Some(self.at(&from, era)?),
                    to: self.lands_at(&ride.to, start, era)?,
                    need: need.clone(),
                    words: Some(ride.expr.clone()),
                });
            }
        }
        Ok(edges)
    }
}

#[cfg(test)]
mod tests {
    use crate::known::{item, map};
    use crate::logic::tests::world;
    use crate::rules::Have;
    use crate::world::Era;

    /// Kaepora Gaebora on the trail's summit flies the child to Impa's roof
    /// once Link holds Din's Fire (playtest 2026-12-02, a slot), with his
    /// rides skipped or not.
    #[test]
    fn the_summit_owl_flies_a_child_holding_dins_fire_to_kakariko() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let trail = map::DEATH_MOUNTAIN_TRAIL_CHILD.get();
        // The village's map, whichever of its parts the owl sets him on.
        let kakariko = |(n, era): &(String, Era)| {
            n.split('#').next() == Some(map::KAKARIKO_VILLAGE_CHILD.get()) && *era == Era::Child
        };
        let mut din = Have::default();
        din.add(item::DIN_FIRE.get());
        let flies = |on: &[&str]| {
            let world = world(&romfs, on);
            (world.edges.iter())
                .filter(|e| e.from.is_some_and(|f| world.places[f].0.starts_with(trail)))
                .filter(|e| kakariko(&world.places[e.to]))
                .filter(|e| !e.need.met(&Have::default(), Era::Child))
                .any(|e| e.need.met(&din, Era::Child))
        };
        assert!(flies(&[]));
        assert!(flies(&["skip-owl", "skip-owl=on"]));
    }
}
