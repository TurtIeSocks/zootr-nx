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
            let start = self.start_of(&ride.to, &ride.lands)?;
            let from = match (&ride.region, &ride.leaves) {
                (Some(region), _) => self.in_region(&ride.from, region)?,
                (None, Some(spot)) => {
                    let start = self.start_of(&ride.from, spot)?;
                    self.regions
                        .arrive(&self.rooms.arrive(&ride.from, start)?, start)
                }
                (None, None) => ride.from.clone(),
            };
            let need = self.book.need(&ride.expr, self.ctx)?;
            let lands = eras_of(&self.scan.places, &ride.to);
            // A ride keeps Link's age: none lands an era its map hasn't.
            let eras = eras_of(&self.scan.places, &ride.from);
            for era in eras.into_iter().filter(|e| lands.contains(e)) {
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

    /// `map`'s arrival point spelled `spot`.
    fn start_of(&self, map: &str, spot: &str) -> Result<&str> {
        (self.scan.starts.iter())
            .find(|(node, start)| *node == map && spelled(start) == spot)
            .map(|(_, start)| start.as_str())
            .with_context(|| format!("{map} has no arrival {spot}"))
    }
}

#[cfg(test)]
mod tests {
    use crate::known::{item, map};
    use crate::logic::Edge;
    use crate::logic::tests::world;
    use crate::rules::Have;
    use crate::settings::OWL_ALWAYS_FLIES;
    use crate::world::Era;

    /// Kaepora Gaebora on the trail's summit flies the child to Impa's roof
    /// once Link holds Din's Fire (playtest 2026-12-02, a slot), with his
    /// rides skipped or not, and with nothing under Kaepora Always Flies.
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
        // The owl's ride: the trail's one way down to the village whose
        // rule names Din's Fire.
        let ride = |on: &[&str]| {
            let world = world(&romfs, on);
            let names_din = |e: &&Edge| {
                (e.words.as_ref()).is_some_and(|w| w.to_string().contains(item::DIN_FIRE.get()))
            };
            let rides: Vec<&Edge> = (world.edges.iter())
                .filter(|e| e.from.is_some_and(|f| world.places[f].0.starts_with(trail)))
                .filter(|e| kakariko(&world.places[e.to]))
                .filter(names_din)
                .collect();
            let [ride] = rides[..] else {
                panic!("{} rides with {on:?}", rides.len());
            };
            ride.need.clone()
        };
        let nothing = Have::default();
        for on in [&[][..], &["skip-owl", "skip-owl=on"]] {
            let need = ride(on);
            assert!(need.met(&din, Era::Child) && !need.met(&nothing, Era::Child));
        }
        assert!(ride(&[OWL_ALWAYS_FLIES]).met(&nothing, Era::Child));
    }
}
