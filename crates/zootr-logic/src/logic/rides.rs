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
                edges.push(Edge {
                    from: Some(self.at(&from, era)?),
                    to: self.lands_at(to, start, era)?,
                    need: need.clone(),
                    words: Some(ride.expr.clone()),
                });
            }
        }
        Ok(edges)
    }

    /// `map`'s arrival point spelled `spot`.
    fn arrival_named(&self, map: &str, spot: &str) -> Result<&str> {
        (self.scan.starts.iter())
            .find(|(node, start)| *node == map && spelled(start) == spot)
            .map(|(_, start)| start.as_str())
            .with_context(|| format!("{map} has no arrival {spot}"))
    }
}

#[cfg(test)]
mod tests {
    use crate::entrances::Warps;
    use crate::known::{item, map};
    use crate::logic::regions::map_of;
    use crate::logic::tests::world;
    use crate::logic::{Edge, World};
    use crate::rng::Rng;
    use crate::rules::Ctx;
    use crate::rules::Have;

    use crate::settings::Skip;
    use crate::settings::{At, NewGame, Setting};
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
            map_of(n) == map::KAKARIKO_VILLAGE_CHILD.get() && *era == Era::Child
        };
        let mut din = Have::default();
        din.add(item::DIN_FIRE.get());
        // The owl's ride: the trail's one way down to the village whose
        // rule names Din's Fire.
        let ride = |on: &[At]| {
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
        for on in [&[][..], &[At::On(Setting::Skip(Skip::Owl))]] {
            let need = ride(on);
            assert!(need.met(&din, Era::Child) && !need.met(&nothing, Era::Child));
        }
        assert!(ride(&[At::On(Setting::OwlAlwaysFlies)]).met(&nothing, Era::Child));
    }

    /// A world on `on` whose warps roll from seed 7, with them.
    fn rolled(romfs: &ounce_romfs::Romfs, on: &[Setting]) -> (World, Warps) {
        let pool = crate::entrances::fixture::pool(romfs);
        let both = crate::entrances::Shuffle {
            songs: true,
            owls: true,
            ..Default::default()
        };
        let warps = Warps::roll(&pool, &mut Rng::new(7), &both, None);
        let new_game = NewGame {
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let mut doors = crate::entrances::Entrances::default();
        doors.warps = warps.clone();
        let checks = crate::holders::roster::dealt(romfs, &new_game).unwrap();
        let book = crate::rules::Book::built_in().unwrap();
        let world = World::build(romfs, book, &Ctx::new(&new_game, &doors), &checks).unwrap();
        (world, warps)
    }

    /// Rides out of `from`'s map into `to`'s for a child, by a rule that
    /// names `word`.
    fn rides<'a>(world: &'a World, from: &str, to: &str, word: &str) -> Vec<&'a Edge> {
        let child = |at: usize, map: &str| {
            let (node, era) = &world.places[at];
            map_of(node) == map && *era == Era::Child
        };
        let names = |e: &&Edge| (e.words.as_ref()).is_some_and(|w| w.to_string().contains(word));
        (world.edges.iter())
            .filter(|e| e.from.is_some_and(|f| child(f, from)) && child(e.to, to))
            .filter(names)
            .collect()
    }

    #[test]
    fn each_owl_flies_where_his_landing_rolled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (shuffled, warps) = rolled(&romfs, &[Setting::ShuffleOwlDrops]);
        let trail = map::DEATH_MOUNTAIN_TRAIL_CHILD.get();
        let field = map::HYRULE_FIELD_CHILD.get();
        let summit = warps.owl("summit").unwrap();
        let lake = warps.owl("lake").unwrap();
        let din = item::DIN_FIRE.get();
        assert_eq!(
            rides(&shuffled, trail, &summit.map, din).len(),
            1,
            "{summit:?}"
        );
        assert_eq!(
            rides(&shuffled, field, &lake.map, Setting::ShuffleOwlDrops.word()).len(),
            1,
            "{lake:?}"
        );
        // Off, the lake owl's ride needs a setting that isn't on.
        let vanilla = world(&romfs, &[]);
        let kakariko = map::KAKARIKO_VILLAGE_CHILD.get();
        assert_eq!(rides(&vanilla, trail, kakariko, din).len(), 1);
        let lake_ride = rides(&vanilla, field, field, Setting::ShuffleOwlDrops.word());
        assert!(
            lake_ride
                .iter()
                .all(|e| !e.need.met(&Have::default(), Era::Child))
        );
    }

    #[test]
    fn each_warp_song_lands_where_it_rolled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (world, warps) = rolled(&romfs, &[Setting::ShuffleWarpSongs]);
        let lands = |map: &str, era: Era| {
            (world.edges.iter()).any(|e| {
                let (node, at) = &world.places[e.to];
                e.from.is_none() && map_of(node) == map && *at == era
            })
        };
        for landing in warps.songs.values() {
            for era in Era::BOTH {
                let to = landing.of(era);
                assert!(lands(&to.map, era), "{era} to {to:?}");
            }
        }
        // No song lands on the meadow's pad, unless one rolled it.
        let meadow = map::SACRED_FOREST_MEADOW_CHILD.get();
        let rolled_there = warps.songs.values().any(|l| l.child.map == meadow);
        assert!(rolled_there || !lands(meadow, Era::Child));
    }
}
