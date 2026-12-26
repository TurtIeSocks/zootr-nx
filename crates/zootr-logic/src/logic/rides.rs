//! The rule files' rides: ways between two maps no exit in the game's data
//! takes, like an owl's flight. Each leaves from its map, or a region of
//! it, and lands on another map's arrival point.

use anyhow::{Context, Result};

use super::regions::spelled;
use super::{Build, Edge, WarpEdge, eras_of};

impl Build<'_> {
    /// Each ride's edge, in every era its map has, and which are an owl's.
    pub(super) fn ride_edges(&self) -> Result<(Vec<Edge>, Vec<WarpEdge>)> {
        let (mut edges, mut owls) = (Vec::new(), Vec::new());
        for ride in &self.book.rides {
            let start = self.arrival_named(&ride.to, &ride.lands)?;
            let from = match (&ride.region, &ride.leaves) {
                (Some(region), _) => self.in_region(&ride.from, region)?,
                (None, Some(spot)) => {
                    let start = self.arrival_named(&ride.from, spot)?;
                    self.rooms.arrive(&ride.from, start)?
                }
                (None, None) => ride.from.clone(),
            };
            let need = self.book.need(&ride.expr, self.ctx)?;
            // An owl whose landing rolled lands there instead.
            let rolled = ride.owl.as_deref().and_then(|o| self.ctx.warps.owl(o));
            let (to, start) = match rolled {
                Some(at) => (at.map.as_str(), at.spot.as_str()),
                None => (ride.to.as_str(), start),
            };
            let lands = eras_of(&self.scan.places, to);
            // A ride keeps Link's age: none lands an era its map hasn't.
            let eras = eras_of(&self.scan.places, &ride.from);
            for era in eras.into_iter().filter(|e| lands.contains(e)) {
                owls.extend(ride.owl.iter().map(|owl| WarpEdge {
                    warp: owl.clone(),
                    edge: edges.len(),
                }));
                edges.push(Edge {
                    from: Some(self.at(&from, era)?),
                    to: self.lands_at(to, start, era)?,
                    need: need.clone(),
                    words: Some(ride.expr.clone()),
                });
            }
        }
        Ok((edges, owls))
    }

    /// `map`'s arrival point spelled `spot`.
    fn arrival_named(&self, map: &str, spot: &str) -> Result<&str> {
        (self.scan.starts.iter())
            .find(|(node, start)| *node == map && spelled(start) == spot)
            .map(|(_, start)| start.as_str())
            .with_context(|| format!("{map} has no arrival {spot}"))
    }
}
