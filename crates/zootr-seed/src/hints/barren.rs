//! Barren hints: a stone names an area where nothing Link needs is hidden.
//! See `docs/superpowers/specs/2026-12-12-barren-hints-design.md`.
//!
//! An area is a pause-map area, as the game's `LocationArea` volumes name
//! it at a check's position ([`super::area`]), not the Banc folder: Lake
//! Hylia and Lon Lon Ranch stand apart from Hyrule Field.

use std::collections::{BTreeMap, HashMap};

use super::{Hint, Kind, Place, article};
use crate::generate::Spot;
use crate::rng::Rng;
use crate::text;

/// The stream the barren areas are drawn from, apart from the items'.
const DRAW: u64 = u64::from_le_bytes(*b"barren!!");

/// What one pause-map area holds, over the spots a hint can speak of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Every spot there, the unshuffled ones too.
    pub spots: usize,
    /// The spots that went through the shuffle: not `kept`.
    pub shuffled: usize,
    /// The spots on the Way of the Hero.
    pub needed: usize,
}

impl Tally {
    /// Nothing there is needed, and some of it took part in the shuffle.
    pub fn barren(&self) -> bool {
        self.needed == 0 && self.shuffled > 0
    }
}

/// Every pause-map area `spots` stand in, with what it holds. A spot
/// that's `impossible` or `given` is left out. A `kept` spot counts as
/// holding what it holds, as vanilla locations do in Ship, but is no
/// reason for an area to be hinted. `areas` is each spot's area ([`area::of_spots`]);
/// a spot is needed when it's on the Way of the Hero (`Spot.hero`).
pub fn tallies(spots: &[Spot], areas: &HashMap<u64, String>) -> BTreeMap<String, Tally> {
    let mut out: BTreeMap<String, Tally> = BTreeMap::new();
    for s in spots.iter().filter(|s| !s.impossible && !s.given) {
        let area = areas.get(&s.hash).unwrap_or(&s.area);
        let tally = out.entry(area.clone()).or_default();
        tally.spots += 1;
        tally.shuffled += usize::from(!s.kept);
        tally.needed += usize::from(s.hero);
    }
    out
}

/// A barren area a hint can name, with its weight in the draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub area: String,
    /// Its shuffled spots: a busy area is likelier, as in Ship.
    pub weight: usize,
}

/// The barren areas of `spots`, by area key.
pub fn candidates(spots: &[Spot], areas: &HashMap<u64, String>) -> Vec<Candidate> {
    (tallies(spots, areas).into_iter())
        .filter(|(_, t)| t.barren())
        .map(|(area, t)| Candidate {
            area,
            weight: t.shuffled,
        })
        .collect()
}

/// Up to `count` of `candidates`, each area once, drawn by weight and
/// `seed`. Fewer candidates than `count` give as many as there are.
pub fn pick(candidates: &[Candidate], count: usize, seed: u64) -> Vec<Hint> {
    let mut left: Vec<&Candidate> = candidates.iter().collect();
    let mut rng = Rng::new(seed ^ DRAW);
    let mut out = Vec::new();
    while out.len() < count && !left.is_empty() {
        let total: u64 = left.iter().map(|c| c.weight as u64).sum();
        let mut at = rng.below(total);
        let drawn = left.iter().position(|c| {
            let weight = c.weight as u64;
            let hit = at < weight;
            at = at.saturating_sub(weight);
            hit
        });
        let c = left.remove(drawn.unwrap_or_default());
        out.push(Hint {
            kind: Kind::Barren,
            place: Place::Area(c.area.clone()),
            item: String::new(),
            hash: None,
        });
    }
    out
}

/// A barren stone's line, for the archive `rel`: a sentence in English
/// naming area `label` with its article, the area's name and a dash
/// otherwise (the item frame with nothing to say).
pub fn line(rel: &str, label: &str, area: &str) -> String {
    match text::is_english(rel) {
        true => format!(
            "They say that {}\nhides nothing you need.",
            subject(label, area)
        ),
        false => format!("{area}:\n-"),
    }
}

/// Area `label`, named `name`, as the subject of a sentence.
fn subject(label: &str, name: &str) -> String {
    match name.strip_prefix("Inside ") {
        Some(rest) => format!("inside {rest}"),
        None => format!("{}{name}", article(label)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::pick::tests::seeded;
    use crate::hints::{STONES, area};
    use crate::known::item;
    use crate::settings::Setting;

    use std::collections::BTreeSet;

    fn spot(hash: u64, area: &str, item: &str) -> Spot {
        Spot {
            hash,
            area: area.into(),
            item: item.into(),
            ..Default::default()
        }
    }

    /// Spots of three fake areas: the first has a spot on the Way of the
    /// Hero, the second none, the third none and never shuffled.
    fn spots() -> Vec<Spot> {
        let mut spots = vec![
            spot(1, "FakeHill", item::HOOKSHOT.get()),
            spot(2, "FakeHill", "Item_FakeJunk"),
            spot(3, "FakeLake", "Item_FakeJunk"),
            spot(4, "FakeLake", "Item_FakeJunk"),
            spot(5, "FakeLake", "Item_FakeJunk"),
            spot(6, "FakeCave", "Item_FakeJunk"),
        ];
        spots[0].hero = true;
        spots[5].kept = true;
        spots
    }

    #[test]
    fn an_area_is_barren_when_no_spot_is_on_the_way_of_the_hero_and_one_was_shuffled() {
        let spots = spots();
        let none = HashMap::new();
        let got = candidates(&spots, &none);
        // The hill has a spot on the Way; the cave never took part.
        assert_eq!(
            got,
            [Candidate {
                area: "FakeLake".into(),
                weight: 3
            }]
        );
        // A kept spot on the Way still keeps its area from being barren, as
        // a vanilla location does in Ship. What an item is makes no
        // difference: only the Way counts.
        let mut spots = spots;
        spots[5].hero = true;
        spots[0].item = "Item_FakeJunk".into();
        spots[3].item = item::HOOKSHOT.get().into();
        spots[2].area = "FakeCave".into();
        let got = candidates(&spots, &none);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].area, "FakeLake");
        // Spots out of the shuffle or given in the opening don't count.
        spots[0].given = true;
        spots[3].impossible = true;
        let got: Vec<_> = candidates(&spots, &none)
            .into_iter()
            .map(|c| (c.area, c.weight))
            .collect();
        assert_eq!(
            got,
            [("FakeHill".to_owned(), 1), ("FakeLake".to_owned(), 1)]
        );
    }

    #[test]
    fn an_area_comes_from_its_spots_own_position_not_its_folder() {
        let spots = spots();
        let areas = HashMap::from([(3, "FakeFarm".to_owned()), (4, "FakeFarm".to_owned())]);
        let got: Vec<_> = candidates(&spots, &areas)
            .into_iter()
            .map(|c| (c.area, c.weight))
            .collect();
        assert_eq!(
            got,
            [("FakeFarm".to_owned(), 2), ("FakeLake".to_owned(), 1)]
        );
    }

    #[test]
    fn barren_hints_are_distinct_areas_and_follow_the_seed() {
        let areas: Vec<Candidate> = (0..12)
            .map(|i| Candidate {
                area: format!("FakeArea{i}"),
                weight: 1 + i % 4,
            })
            .collect();
        let hints = pick(&areas, 5, 7);
        assert_eq!(hints.len(), 5);
        assert!(hints.iter().all(|h| h.kind == Kind::Barren));
        assert!(hints.iter().all(|h| h.item.is_empty() && h.hash.is_none()));
        let named: BTreeSet<String> = (hints.iter()).map(|h| format!("{:?}", h.place)).collect();
        assert_eq!(named.len(), 5, "no area twice");
        assert_eq!(hints, pick(&areas, 5, 7));
        assert_ne!(hints, pick(&areas, 5, 8));
        // Fewer candidates than the count: as many as there are.
        assert_eq!(pick(&areas[..3], 5, 7).len(), 3);
        assert!(pick(&[], 5, 7).is_empty());
        assert!(pick(&areas, 0, 7).is_empty());
    }

    #[test]
    fn a_busy_area_is_drawn_first_more_often() {
        let areas = [
            Candidate {
                area: "FakeBusy".into(),
                weight: 9,
            },
            Candidate {
                area: "FakeQuiet".into(),
                weight: 1,
            },
        ];
        let first = |seed| pick(&areas, 1, seed)[0].place.clone();
        let busy = (0..200)
            .filter(|s| first(*s) == Place::Area("FakeBusy".into()))
            .count();
        assert!((150..200).contains(&busy), "{busy} of 200");
    }

    #[test]
    fn a_barren_line_names_its_area_and_says_nothing_else() {
        assert_eq!(
            line("Mals/USen.Product.110.sarc.zs", "FakeHill", "Fake Hill"),
            "They say that Fake Hill\nhides nothing you need."
        );
        assert_eq!(
            line("Mals/USen.Product.110.sarc.zs", "FireTemple", "Fire Temple"),
            "They say that the Fire Temple\nhides nothing you need."
        );
        assert_eq!(
            line(
                "Mals/USen.Product.110.sarc.zs",
                "InsideTheDekuTree",
                "Great Deku Tree"
            ),
            "They say that the Great Deku Tree\nhides nothing you need."
        );
        assert_eq!(
            line(
                "Mals/USen.Product.110.sarc.zs",
                "InsideGanonCastle",
                "Inside Ganondorf's Castle"
            ),
            "They say that inside Ganondorf's Castle\nhides nothing you need."
        );
        assert_eq!(
            line(
                "Mals/EUfr.Product.110.sarc.zs",
                "FireTemple",
                "Temple du Feu"
            ),
            "Temple du Feu:\n-"
        );
    }

    #[test]
    fn a_barren_area_holds_nothing_on_the_way_of_the_hero() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (report, _dir) = seeded(&romfs, "barren-holds", &[(Setting::BarrenHints, 10.into())]);
        assert!(
            report.spots.iter().any(|s| s.hero),
            "the Way is on the spots"
        );
        let areas = area::of_spots(&romfs, &report.spots).unwrap();
        let all = candidates(&report.spots, &areas);
        assert!(all.len() >= 5, "a handful on the favorite: {all:?}");
        for c in &all {
            let spots: Vec<&Spot> = (report.spots.iter())
                .filter(|s| !s.impossible && !s.given && areas[&s.hash] == c.area)
                .collect();
            assert!(spots.iter().all(|s| !s.hero), "{c:?}");
            assert_eq!(spots.iter().filter(|s| !s.kept).count(), c.weight, "{c:?}");
        }
        // The stones name the first ten of them, each once.
        let barren: Vec<&str> = (report.stones.iter())
            .filter(|s| s.kind == Kind::Barren)
            .map(|s| s.area.as_str())
            .collect();
        let distinct: BTreeSet<&str> = barren.iter().copied().collect();
        assert!(!distinct.is_empty());
        assert!(distinct.iter().all(|a| all.iter().any(|c| c.area == *a)));
        assert!(
            report
                .stones
                .iter()
                .all(|s| (s.kind == Kind::Barren) == (s.item.is_empty() && s.hash.is_none()))
        );
    }

    #[test]
    fn barren_stones_read_their_area_and_never_stand_in_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (report, dir) = seeded(
            &romfs,
            "barren-stones",
            &[(Setting::BarrenHints, 10.into())],
        );
        assert_eq!(report.stones.len(), STONES);
        let barren: Vec<_> = (report.stones.iter())
            .filter(|s| s.kind == Kind::Barren)
            .collect();
        assert!(barren.len() == 10, "ten areas drawn, a stone each");
        // Item hints never name a barren area.
        let said: BTreeSet<&str> = barren.iter().map(|s| s.area_name.as_str()).collect();
        let items = report.stones.iter().filter(|s| s.kind == Kind::Item);
        assert!(items.clone().count() > 0);
        assert!(
            items.clone().all(|s| !said.contains(s.area_name.as_str())),
            "{said:?}"
        );
        assert!(
            items
                .clone()
                .all(|s| s.hash.is_some() && !s.item.is_empty())
        );
        // No stone names the area it stands in.
        let names: Vec<String> = report.stones.iter().map(|s| s.name.clone()).collect();
        let at = area::of_stones(&romfs, &names).unwrap();
        for (s, here) in report.stones.iter().zip(&at) {
            assert!(
                s.kind == Kind::Item || here.as_deref() != Some(s.area.as_str()),
                "{s:?}"
            );
        }
        // The archive says so.
        let rel = crate::names::TEXT;
        let raw = std::fs::read(dir.join("romfs").join(rel)).unwrap();
        let data = romfs.dicts().decompress(rel, &raw).unwrap();
        let sarc = roead::sarc::Sarc::new(&data).unwrap();
        let lines =
            ounce_formats::messages(sarc.get_data("EventFlowMsg/GossipStone.msbt").unwrap())
                .unwrap();
        let says: Vec<&String> = (lines.iter())
            .filter(|(l, _)| l.starts_with("GOSSIP_") && !l.contains("Rumor"))
            .map(|(_, t)| t)
            .filter(|t| t.ends_with("hides nothing you need."))
            .collect();
        assert_eq!(says.len(), barren.len());
    }

    #[test]
    fn every_barren_line_fits_two_lines() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rels = text::archives(&romfs).unwrap();
        assert_eq!(rels.len(), 16);
        for rel in rels {
            let data = romfs.read(&rel).unwrap();
            let sarc = roead::sarc::Sarc::new(&data).unwrap();
            let get = |path: &str| sarc.get_data(path).unwrap();
            let msbt = ounce_formats::Msbt::parse(get("EventFlowMsg/GossipStone.msbt")).unwrap();
            let areas = ounce_formats::messages(get(crate::names::AREAS)).unwrap();
            assert!(areas.len() >= 36, "{rel}: {} areas", areas.len());
            for (label, name) in areas.iter().filter(|(_, n)| !n.is_empty()) {
                let parts = crate::hints::paged(&msbt, &line(&rel, label, name));
                let ounce_formats::Part::Text(page) = &parts[0] else {
                    panic!("{rel} {label}: no text")
                };
                assert_eq!(parts.len(), 1, "{rel} {label}: {name} turns the page");
                assert!(page.lines().count() <= 2, "{rel} {label}: {page}");
                assert!(
                    page.lines()
                        .all(|l| l.chars().count() <= crate::hints::WIDEST),
                    "{rel} {label}: {page}"
                );
            }
        }
    }
}
