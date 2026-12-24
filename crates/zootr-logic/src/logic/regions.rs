//! Overworld regions as places of their own (total entrance shuffle spec,
//! "Overworld regions"). A map splits where an obstacle stands between two
//! of its arrival points. The map's own region, named after it, keeps the
//! map's place, so its rules and names don't change; each other region is
//! a place `{node}#{region}` in every era's copy of the map.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};

use super::{Edge, Place};
use crate::entrances::{folder, kebab};
use crate::rules::{Book, Ctx, RegionRule};
use crate::vocab;
use crate::world::Era;

/// A start position as rule files spell it, game ids kept out of them:
/// `FakeVale_FromFakeHill` as `fake-vale-from-fake-hill`, and
/// `FakeVale_FakeHillSide_before` as `fake-vale-fake-hill-side-before`.
pub fn spelled(start: &str) -> String {
    start.split('_').map(kebab).collect::<Vec<_>>().join("-")
}

/// A map's place word without its age: `gerudo-valley` of any copy.
pub(crate) fn bare_map(word: &str) -> &str {
    (["-adult-alternative", "-adult", "-child"].iter())
        .find_map(|age| word.strip_suffix(age))
        .unwrap_or(word)
}

/// The word rule files name `node`'s map by: its place word without the
/// era, `gerudo-valley` for either copy of Gerudo Valley. A made-up node
/// with no place word goes by its folder in kebab case.
pub(crate) fn map_word(node: &str) -> String {
    match vocab::Place::from_name(node).map(vocab::Place::word) {
        Some(word) => bare_map(word).to_owned(),
        None => kebab(folder(node)),
    }
}

/// The map node a place stands in: a room or a region of it, or itself.
pub fn map_of(place: &str) -> &str {
    place.split_once('#').map_or(place, |(map, _)| map)
}

/// A region's place split into its map node and its region, or `None`
/// for any other place. A dungeon room's place, `{node}#{room:02}`, starts
/// its part with a digit, and a region's with a letter.
pub fn split(place: &str) -> Option<(&str, &str)> {
    let (node, region) = place.split_once('#')?;
    region
        .starts_with(|c: char| c.is_ascii_lowercase())
        .then_some((node, region))
}

/// The overworld area a place stands in, as `logic sample` names it: its
/// map's Banc folder in kebab case, `kokiri-forest` for either Kokiri
/// Forest map and every region in them.
pub fn area(place: &str) -> String {
    kebab(folder(map_of(place)))
}

/// Each regioned map's regions, by its folder.
#[derive(Default)]
pub(super) struct RegionPlaces<'a> {
    maps: BTreeMap<String, Vec<&'a RegionRule>>,
}

impl<'a> RegionPlaces<'a> {
    /// The places of `book`'s regions, in the maps `places` has. `starts`
    /// are the arrival points each map node has, as `(node, start)`. Fails
    /// on a region whose map has no place, or an arrival its map hasn't.
    pub fn new<'s>(
        book: &'a Book,
        places: &BTreeSet<Place>,
        starts: impl IntoIterator<Item = (&'s str, &'s str)>,
    ) -> Result<Self> {
        let words: BTreeMap<String, &str> = places
            .iter()
            .map(|(n, _)| (map_word(n), folder(n)))
            .collect();
        // A live area's map files place its checks and arrivals instead.
        let live: BTreeSet<&str> = (book.rooms.iter())
            .filter(|r| r.live)
            .map(|r| r.folder.as_str())
            .collect();
        let mut out = Self::default();
        for region in &book.regions {
            let map = (words.get(region.map.as_str())).with_context(|| {
                format!("region {}'s map {} has no place", region.name, region.map)
            })?;
            if live.contains(crate::rules::rooms::folder(map).as_str()) {
                continue;
            }
            out.maps.entry((*map).to_owned()).or_default().push(region);
        }
        let mut known: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        for (node, start) in starts {
            known
                .entry(folder(node))
                .or_default()
                .insert(spelled(start));
        }
        for (map, regions) in &out.maps {
            for region in regions {
                for arrival in &region.arrivals {
                    let there = known.get(map.as_str()).is_some_and(|k| k.contains(arrival));
                    ensure!(
                        there,
                        "region {}'s arrival {arrival} isn't one of {map}'s",
                        region.name
                    );
                }
            }
        }
        Ok(out)
    }

    /// The place of `region` in map `node`: the node itself for the map's
    /// own region.
    fn place(node: &str, region: &RegionRule) -> String {
        Self::named(node, &region.name, &region.map)
    }

    /// [`Self::place`] of the region called `name` in `map`.
    fn named(node: &str, name: &str, map: &str) -> String {
        match name == map {
            true => node.to_owned(),
            false => format!("{node}#{name}"),
        }
    }

    /// The region of `node`'s map holding the arrival point `start`.
    fn holding(&self, node: &str, start: &str) -> Option<&'a RegionRule> {
        let regions = self.maps.get(folder(node))?;
        regions
            .iter()
            .copied()
            .find(|r| r.arrivals.contains(&spelled(start)))
    }

    /// Where an arrival at `node`'s start position `start` lands.
    pub fn arrive(&self, node: &str, start: &str) -> String {
        match self.holding(node, start) {
            Some(r) => Self::place(node, r),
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
        let regions = self.maps.get(folder(node)).into_iter().flatten();
        let r = (regions.copied().find(|r| r.name == region))
            .with_context(|| format!("region {region} isn't in {node}'s map"))?;
        Ok(Self::place(node, r))
    }

    /// The place each region adds, with the map node it stands in.
    pub fn added<'b>(
        &'b self,
        places: &'b BTreeSet<Place>,
    ) -> impl Iterator<Item = (String, &'b str)> {
        let nodes: BTreeSet<&str> = places.iter().map(|(n, _)| n.as_str()).collect();
        nodes.into_iter().flat_map(move |node| {
            let regions = self.maps.get(folder(node)).into_iter().flatten();
            let others = regions.filter(|r| r.name != r.map);
            others.map(move |r| (Self::place(node, r), node))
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
                    let to = Self::named(node, &link.to, &region.map);
                    edges.push(Edge {
                        from: Some(at(&Self::place(node, region), *era)?),
                        to: at(&to, *era)?,
                        need: book.need(&link.expr, ctx)?,
                        words: Some(link.expr.clone()),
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
        Book::from_files(&[("player/abilities.toml", ""), ("a.toml", regions)]).unwrap()
    }

    const VALE: &str = r#"
[[region]]
name = "fake-vale-far-side"
map = "fake-vale"
arrivals = ["fake-vale-from-fake-hill"]

[[region.link]]
to = "fake-vale"
needs = "adult"

[[region]]
name = "fake-vale"
map = "fake-vale"

[[region.link]]
to = "fake-vale-far-side"
needs = "child"
"#;

    const STARTS: [(&str, &str); 2] = [
        ("FakeVale_Adult", "FakeVale_FromFakeHill"),
        ("FakeVale_Adult", "FakeVale_FromFakeField"),
    ];

    fn places() -> BTreeSet<Place> {
        BTreeSet::from([
            ("FakeVale_Child".into(), Era::Child),
            ("FakeVale_Adult".into(), Era::Adult),
            ("FakeField_Child".into(), Era::Child),
        ])
    }

    #[test]
    fn a_place_is_in_its_maps_area_in_either_era() {
        for place in [
            "FakeVale_Child",
            "FakeVale_Adult#fake-ledge",
            "FakeVale_Adult_Alternative",
        ] {
            assert_eq!(area(place), "fake-vale", "{place}");
        }
    }

    #[test]
    fn an_arrival_lands_in_its_region_and_its_exit_leaves_from_there() {
        let book = book(VALE);
        let places = places();
        let regions = RegionPlaces::new(&book, &places, STARTS).unwrap();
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
        assert_eq!(split(far), Some(("FakeVale_Adult", "fake-vale-far-side")));
        assert_eq!(
            spelled("FakeVale_FakeHillSide_before"),
            "fake-vale-fake-hill-side-before"
        );
        assert_eq!(split("FakeTemple#03"), None, "a room isn't a region");
        assert_eq!(split("FakeVale_Adult"), None);
    }

    #[test]
    fn a_link_joins_the_region_to_its_map_in_each_era() {
        let book = book(VALE);
        let places = places();
        let regions = RegionPlaces::new(&book, &places, STARTS).unwrap();
        let mut all: Vec<Place> = places.iter().cloned().collect();
        all.extend(
            regions
                .added(&places)
                .map(|(p, n)| (p, places.iter().find(|x| x.0 == n).unwrap().1)),
        );
        let at = |node: &str, era: Era| {
            all.iter()
                .position(|p| p.0 == node && p.1 == era)
                .with_context(|| node.to_string())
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
                ("FakeVale_Adult", "FakeVale_Adult#fake-vale-far-side"),
                ("FakeVale_Child#fake-vale-far-side", "FakeVale_Child"),
                ("FakeVale_Child", "FakeVale_Child#fake-vale-far-side"),
            ]
        );
    }

    #[test]
    fn regions_must_name_a_map_and_link_within_it() {
        let lonely = VALE.replace("\"fake-vale\"", "\"fake-nowhere\"");
        assert!(RegionPlaces::new(&book(&lonely), &places(), STARTS).is_err());
        let astray = VALE.replace("to = \"fake-vale\"", "to = \"fake-field\"");
        let files = [("player/abilities.toml", ""), ("a.toml", astray.as_str())];
        assert!(Book::from_files(&files).is_err());
        let claims = VALE.replace(
            "name = \"fake-vale\"\nmap = \"fake-vale\"",
            "name = \"fake-vale\"\nmap = \"fake-vale\"\narrivals = [\"fake-vale-from-fake-field\"]",
        );
        let files = [("player/abilities.toml", ""), ("a.toml", claims.as_str())];
        assert!(
            Book::from_files(&files).is_err(),
            "the map's own region claims no arrival"
        );
        let typo = VALE.replace("from-fake-hill", "from-fake-hil");
        assert!(RegionPlaces::new(&book(&typo), &places(), STARTS).is_err());
        let twice = format!("{VALE}{VALE}");
        let files = [("player/abilities.toml", ""), ("a.toml", twice.as_str())];
        assert!(Book::from_files(&files).is_err());
    }
}
