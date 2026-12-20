//! The clean slate's writer (shippable logic spec, "Step 2 in detail"):
//! a place whose `place.toml` says `zones = true` has its derived files
//! written from [`crate::map::zone_links::Parts`], in place of today's
//! rooms. Every other place stays with today's derive.

use std::fmt::Write as _;

use anyhow::{Context, Result};

use super::rooms::{Derived, Scope};
use crate::rules::rooms::{Place, tree};

/// Whether `scope` is written from zones: its place in `places` says so.
pub fn writes(scope: &Scope, places: &[Place]) -> bool {
    scope.place(places).is_some_and(|p| p.zones)
}

/// The derived files of `scope`, an area whose place derives from zones.
pub fn derive(scope: &Scope, places: &[Place]) -> Result<Derived> {
    anyhow::ensure!(
        scope.is_area(),
        "{}: the zones writer writes an area's maps, not a dungeon's rooms",
        scope.label
    );
    let place = scope
        .place(places)
        .with_context(|| format!("{}: no place holds it", scope.label))?;
    let mut files = vec![];
    for (map, room) in &scope.maps {
        let leaf = place
            .map_leaf(map)
            .with_context(|| format!("{}: no leaf for {map}", place.folder))?;
        let room = room.context("an area's map is one room")?;
        let mut spots = tree::header("spots");
        writeln!(spots, "room = {room}")?;
        files.push((format!("{leaf}/spots{}", tree::DERIVED), spots));
    }
    files.sort_by(|(a, _), (b, _)| std::path::Path::new(a).cmp(std::path::Path::new(b)));
    Ok(Derived {
        place: place.path(),
        files,
        ..Derived::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up area of one map, its place derived from zones or not.
    fn fake_hill(zones: bool) -> (Scope, Place) {
        let scope = Scope {
            node: "FakeHill".into(),
            label: "Fake Hill".into(),
            maps: vec![("FakeHill_Child".into(), Some(1))],
            boss: None,
        };
        let place = Place {
            folder: "fake-hill".into(),
            name: "Fake Hill".into(),
            derived: true,
            drawn: false,
            zones,
            rooms: None,
            maps: vec![("map-child".into(), "FakeHill_Child".into())],
            water: None,
            keys: vec![],
            origin: Default::default(),
        };
        (scope, place)
    }

    /// A place that says `zones` goes to the zones writer, and every other
    /// scope, one no place holds too, to today's.
    #[test]
    fn a_zones_place_takes_the_zones_writer_and_every_other_todays() {
        let (scope, zoned) = fake_hill(true);
        assert!(writes(&scope, &[zoned]));
        let (scope, plain) = fake_hill(false);
        assert!(!writes(&scope, std::slice::from_ref(&plain)));
        assert!(!writes(&scope, &[]));
    }

    /// Each of a zones area's maps gets its baseline spots, its room
    /// number in it, at its leaf.
    #[test]
    fn a_zones_area_writes_each_maps_spots_at_its_leaf() {
        let (scope, place) = fake_hill(true);
        let derived = derive(&scope, &[place]).unwrap();
        assert_eq!(derived.place, "areas/fake-hill");
        let [(path, text)] = &derived.files[..] else {
            panic!("{:?}", derived.files);
        };
        assert_eq!(path, "areas/fake-hill/map-child/spots.derived.toml");
        assert!(text.ends_with("\nroom = 1\n"), "{text}");
    }
}
