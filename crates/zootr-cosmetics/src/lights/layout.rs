//! Where a town's Christmas lights hang: one file for each map, in
//! `data/lights/`, every point where it is in the world, in meters.

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::{add, bounds, scale};
use serde::Deserialize;

/// A map's lights.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layout {
    /// The layout this one starts from, by its file's name.
    like: Option<String>,
    /// The strings of that one this map does without, by name.
    #[serde(default)]
    without: Vec<String>,
    /// Where poles of our own stand.
    #[serde(default)]
    pub poles: Vec<[f32; 3]>,
    pub topper: Option<Topper>,
    #[serde(default, rename = "string")]
    pub strings: Vec<Line>,
}

/// What tops the tree.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Topper {
    /// Its middle.
    pub at: [f32; 3],
    /// Where its stem starts.
    pub stem: [f32; 3],
}

/// A string of lights.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Line {
    pub name: String,
    /// Points along its wire.
    pub points: Vec<[f32; 3]>,
    /// Whether half its bulbs are out.
    #[serde(default)]
    pub half_out: bool,
    /// The unseen lights that light what it hangs on.
    #[serde(default)]
    pub lights: Vec<Light>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum Light {
    /// Where it is, then the longitude and latitude it points to: at a
    /// latitude of 0, straight down.
    Spot([f32; 5]),
    /// One that shines every way.
    Point([f32; 3]),
}

const FILES: [(&str, &str); 6] = [
    (
        "kakariko-village-child",
        include_str!("../../data/lights/kakariko-village-child.toml"),
    ),
    (
        "kakariko-village-adult",
        include_str!("../../data/lights/kakariko-village-adult.toml"),
    ),
    (
        "market-child",
        include_str!("../../data/lights/market-child.toml"),
    ),
    (
        "market-adult",
        include_str!("../../data/lights/market-adult.toml"),
    ),
    (
        "kokiri-forest",
        include_str!("../../data/lights/kokiri-forest.toml"),
    ),
    (
        "lon-lon-ranch",
        include_str!("../../data/lights/lon-lon-ranch.toml"),
    ),
];

impl Layout {
    /// The layout in the file `name`, the strings and the topper of the one
    /// it's like put in.
    pub fn read(name: &str) -> Result<Self> {
        let (_, text) = (FILES.iter())
            .find(|(n, _)| *n == name)
            .with_context(|| format!("no layout {name}"))?;
        Self::parse(text).with_context(|| name.to_owned())
    }

    fn parse(text: &str) -> Result<Self> {
        let mut own: Self = toml::from_str(text)?;
        let Some(like) = &own.like else {
            ensure!(
                own.without.is_empty(),
                "it does without strings of no other"
            );
            return Ok(own);
        };
        let mut strings = Self::read(like)?;
        for name in &own.without {
            let at = strings.strings.iter().position(|s| s.name == *name);
            strings
                .strings
                .remove(at.with_context(|| format!("{like} has no string {name}"))?);
        }
        strings.strings.append(&mut own.strings);
        own.strings = strings.strings;
        own.topper = own.topper.or(strings.topper);
        Ok(own)
    }

    /// Whether any of its strings lights up what it hangs on.
    pub fn casts(&self) -> bool {
        self.strings.iter().any(|s| !s.lights.is_empty())
    }

    /// The middle of all it hangs.
    pub fn middle(&self) -> [f32; 3] {
        let (lo, hi) = bounds(self.strings.iter().flat_map(|s| s.points.iter().copied()));
        scale(add(lo, hi), 0.5)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const LIKE: &str = "like = \"kakariko-village-child\"\n";

    #[test]
    fn a_layout_like_another_keeps_its_strings_but_those_it_does_without() {
        let child = Layout::read("kakariko-village-child").unwrap();
        let gone = &child.strings[3].name;
        let own = "[[string]]\nname = \"Mine\"\npoints = [[0, 0, 0], [1, 0, 0]]\n";
        let layout = Layout::parse(&format!("{LIKE}without = [\"{gone}\"]\n{own}")).unwrap();
        let names: Vec<_> = layout.strings.iter().map(|s| &s.name).collect();
        assert_eq!(names.len(), child.strings.len());
        assert!(!names.contains(&gone) && names.iter().any(|n| *n == "Mine"));
        assert!(layout.topper.is_some());
        // Its poles are its own: another map's stand by another building.
        assert!(layout.poles.is_empty() && !child.poles.is_empty());
    }

    #[test]
    fn a_layout_does_without_only_what_there_is() {
        let missing = format!("{LIKE}without = [\"No such string\"]");
        let error = Layout::parse(&missing).unwrap_err().to_string();
        assert!(error.contains("No such string"), "{error}");
    }

    #[test]
    fn every_layout_hangs_together() {
        for (name, _) in FILES {
            let layout = Layout::read(name).unwrap();
            let mut names: Vec<_> = layout.strings.iter().map(|s| &s.name).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), layout.strings.len(), "{name}: a name twice");
            for string in &layout.strings {
                assert!(string.points.len() > 1, "{name}: {}", string.name);
            }
            // The game has room for 600 spots and 400 points in a map.
            let lights = layout.strings.iter().flat_map(|s| &s.lights);
            let spots = lights.clone().filter(|l| matches!(l, Light::Spot(_)));
            assert!(lights.clone().count() < 200, "{name}");
            // A lone string lights nothing up.
            let festive = layout.strings.len() > 1;
            assert_eq!(spots.count() > 30, festive, "{name}");
            assert_eq!(layout.casts(), festive, "{name}");
        }
    }

    #[test]
    fn the_adults_market_has_one_string_left_and_its_bulbs_are_half_out() {
        let layout = Layout::read("market-adult").unwrap();
        let [string] = &layout.strings[..] else {
            panic!("{} strings", layout.strings.len());
        };
        assert!(string.half_out && layout.topper.is_none());
        let child = Layout::read("market-child").unwrap();
        assert!(child.strings.len() > 30 && child.strings.iter().all(|s| !s.half_out));
    }

    #[test]
    fn a_buildings_lights_shine_at_it() {
        // One that shines away from its building stands inside it, and lights
        // up a room.
        let child = Layout::read("kakariko-village-child").unwrap();
        fn building(s: &Line) -> Option<&str> {
            let (whose, _) = s.name.split_once(", ")?;
            let built = ["House", "Cow shed", "Cucco hut"];
            built.iter().any(|b| whose.starts_with(b)).then_some(whose)
        }
        let whose: BTreeSet<_> = child.strings.iter().filter_map(building).collect();
        assert_eq!(whose.len(), 8);
        for whose in whose {
            let own = || child.strings.iter().filter(|s| building(s) == Some(whose));
            let (lo, hi) = bounds(own().flat_map(|s| s.points.iter().copied()));
            let middle = scale(add(lo, hi), 0.5);
            for light in own().flat_map(|s| &s.lights) {
                let Light::Spot([x, _, z, longitude, _]) = *light else {
                    continue;
                };
                let (sin, cos) = longitude.to_radians().sin_cos();
                let toward = -sin * (middle[0] - x) - cos * (middle[2] - z);
                assert!(toward > 0.0, "{whose}: {light:?} shines away from it");
            }
        }
    }

    #[test]
    fn the_lights_along_a_front_all_shine_the_same_way() {
        // One that shines the other way lights the street, from inside.
        let layouts = ["market-child", "kokiri-forest", "lon-lon-ranch"];
        let layouts = layouts.map(|name| Layout::read(name).unwrap());
        let round = |s: &&Line| s.name.starts_with("Corner tower") || s.name == "Stall";
        let (rounds, fronts): (Vec<_>, Vec<_>) = (layouts.iter())
            .flat_map(|l| &l.strings)
            .filter(|s| !s.lights.is_empty())
            .partition(round);
        assert_eq!((rounds.len(), fronts.len()), (3, 37 + 16 + 16));
        for front in fronts {
            let ways = front.lights.iter().map(|l| match *l {
                Light::Spot([.., longitude, _]) => longitude.to_radians(),
                Light::Point(_) => panic!("{}: a point on a front", front.name),
            });
            let ways: Vec<f32> = ways.collect();
            for way in &ways {
                assert!((way - ways[0]).cos() > 0.5, "{}: {ways:?}", front.name);
            }
        }
    }
}
