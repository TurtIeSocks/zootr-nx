//! Overworld regions as places of their own (total entrance shuffle spec,
//! "Overworld regions"). A map splits where an obstacle stands between two
//! of its arrival points. The part no `[[region]]` names keeps the map's
//! place, so its rules and names don't change; each region is a place
//! `{node}#{region}` in every era's copy of the map.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};

use super::{Edge, Place};
use crate::entrances::{folder, kebab};
use crate::rules::{Book, Ctx, RegionRule};
use crate::world::Era;

/// Each regioned map's regions, by its folder.
#[derive(Default)]
pub(super) struct RegionPlaces<'a> {
    maps: BTreeMap<String, Vec<&'a RegionRule>>,
}

impl<'a> RegionPlaces<'a> {
    /// The places of `book`'s regions, in the maps `places` has. Fails on
    /// a region whose map has no place.
    pub fn new(book: &'a Book, places: &BTreeSet<Place>) -> Result<Self> {
        let folders: BTreeSet<&str> = places.iter().map(|(n, _)| folder(n)).collect();
        let mut out = Self::default();
        for region in &book.regions {
            let map = (folders.iter())
                .find(|f| kebab(f) == region.map)
                .with_context(|| {
                    format!("region {}'s map {} has no place", region.name, region.map)
                })?;
            out.maps.entry((*map).to_owned()).or_default().push(region);
        }
        Ok(out)
    }

    /// The place of `region` in map `node`: the node itself for the map's
    /// own region.
    fn place(node: &str, region: &str) -> String {
        format!("{node}#{region}")
    }

    /// The region of `node`'s map holding the arrival point `start`.
    fn holding(&self, node: &str, start: &str) -> Option<&'a RegionRule> {
        let regions = self.maps.get(folder(node))?;
        regions
            .iter()
            .copied()
            .find(|r| r.arrivals.iter().any(|a| a == start))
    }

    /// Where an arrival at `node`'s start position `start` lands.
    pub fn arrive(&self, node: &str, start: &str) -> String {
        match self.holding(node, start) {
            Some(r) => Self::place(node, &r.name),
            None => node.to_owned(),
        }
    }

    /// Where an exit placed as `name` in `node` leaves from: the region
    /// of the arrival named after it, which stands beside it.
    pub fn leave(&self, node: &str, name: Option<&str>) -> String {
        name.map_or_else(|| node.to_owned(), |n| self.arrive(node, n))
    }

    /// The place of a check in `node` that its rule puts in `region`.
    pub fn check(&self, node: &str, region: &str) -> Result<String> {
        let regions = self.maps.get(folder(node));
        let here = regions.is_some_and(|rs| rs.iter().any(|r| r.name == region));
        ensure!(here, "region {region} isn't in {node}'s map");
        Ok(Self::place(node, region))
    }

    /// The place each region adds, with the map node it stands in.
    pub fn added<'b>(
        &'b self,
        places: &'b BTreeSet<Place>,
    ) -> impl Iterator<Item = (String, &'b str)> {
        let nodes: BTreeSet<&str> = places.iter().map(|(n, _)| n.as_str()).collect();
        nodes.into_iter().flat_map(move |node| {
            let regions = self.maps.get(folder(node)).into_iter().flatten();
            regions.map(move |r| (Self::place(node, &r.name), node))
        })
    }

    /// Every region link, in each era's copy of its map.
    pub fn edges(
        &self,
        book: &Book,
        ctx: &Ctx,
        places: &BTreeSet<Place>,
        at: &impl Fn(&str, Era) -> Result<usize>,
    ) -> Result<Vec<Edge>> {
        let mut edges = Vec::new();
        for (node, era) in places {
            for region in self.maps.get(folder(node)).into_iter().flatten() {
                for link in &region.link {
                    let to = match link.to == region.map {
                        true => node.clone(),
                        false => Self::place(node, &link.to),
                    };
                    edges.push(Edge {
                        from: Some(at(&Self::place(node, &region.name), *era)?),
                        to: at(&to, *era)?,
                        need: book.need(&link.expr, ctx)?,
                    });
                }
            }
        }
        Ok(edges)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(regions: &str) -> Book {
        Book::from_files(&[("abilities.toml", ""), ("a.toml", regions)]).unwrap()
    }

    const VALE: &str = r#"
[[region]]
name = "fake-vale-far-side"
map = "fake-vale"
arrivals = ["FakeVale_FromFakeHill"]

[[region.link]]
to = "fake-vale"
needs = "adult"
"#;

    fn places() -> BTreeSet<Place> {
        BTreeSet::from([
            ("FakeVale_Child".into(), Era::Child),
            ("FakeVale_Adult".into(), Era::Adult),
            ("FakeField_Child".into(), Era::Child),
        ])
    }

    #[test]
    fn an_arrival_lands_in_its_region_and_its_exit_leaves_from_there() {
        let book = book(VALE);
        let places = places();
        let regions = RegionPlaces::new(&book, &places).unwrap();
        let far = "FakeVale_Adult#fake-vale-far-side";
        assert_eq!(
            regions.arrive("FakeVale_Adult", "FakeVale_FromFakeHill"),
            far
        );
        assert_eq!(
            regions.leave("FakeVale_Adult", Some("FakeVale_FromFakeHill")),
            far
        );
        // Every other arrival, and an unnamed exit, keep the map's place.
        assert_eq!(
            regions.arrive("FakeVale_Adult", "FakeVale_FromFakeField"),
            "FakeVale_Adult"
        );
        assert_eq!(regions.leave("FakeVale_Adult", None), "FakeVale_Adult");
        assert_eq!(
            regions.arrive("FakeField_Child", "FakeVale_FromFakeHill"),
            "FakeField_Child"
        );
        let added: Vec<_> = regions.added(&places).collect();
        assert_eq!(
            added,
            [
                (
                    "FakeVale_Adult#fake-vale-far-side".to_owned(),
                    "FakeVale_Adult"
                ),
                (
                    "FakeVale_Child#fake-vale-far-side".to_owned(),
                    "FakeVale_Child"
                ),
            ]
        );
        assert_eq!(
            regions
                .check("FakeVale_Child", "fake-vale-far-side")
                .unwrap(),
            "FakeVale_Child#fake-vale-far-side"
        );
        assert!(
            regions
                .check("FakeField_Child", "fake-vale-far-side")
                .is_err()
        );
    }

    #[test]
    fn a_link_joins_the_region_to_its_map_in_each_era() {
        let book = book(VALE);
        let places = places();
        let regions = RegionPlaces::new(&book, &places).unwrap();
        let mut all: Vec<Place> = places.iter().cloned().collect();
        all.extend(
            regions
                .added(&places)
                .map(|(p, n)| (p, places.iter().find(|x| x.0 == n).unwrap().1)),
        );
        let at = |node: &str, era: Era| {
            all.iter()
                .position(|p| p.0 == node && p.1 == era)
                .with_context(|| format!("{node}"))
        };
        let ctx = Ctx::for_checks();
        let edges = regions.edges(&book, &ctx, &places, &at).unwrap();
        let named: Vec<(&str, &str)> = (edges.iter())
            .map(|e| (all[e.from.unwrap()].0.as_str(), all[e.to].0.as_str()))
            .collect();
        assert_eq!(
            named,
            [
                ("FakeVale_Adult#fake-vale-far-side", "FakeVale_Adult"),
                ("FakeVale_Child#fake-vale-far-side", "FakeVale_Child"),
            ]
        );
    }

    #[test]
    fn regions_must_name_a_map_and_link_within_it() {
        let lonely = VALE.replace("\"fake-vale\"", "\"fake-nowhere\"");
        assert!(RegionPlaces::new(&book(&lonely), &places()).is_err());
        let astray = VALE.replace("to = \"fake-vale\"", "to = \"fake-field\"");
        let files = [("abilities.toml", ""), ("a.toml", astray.as_str())];
        assert!(Book::from_files(&files).is_err());
        let twice = format!("{VALE}{VALE}");
        let files = [("abilities.toml", ""), ("a.toml", twice.as_str())];
        assert!(Book::from_files(&files).is_err());
    }
}
