//! Barren hints: a stone names an area where nothing Link needs is hidden.
//! See `docs/superpowers/specs/2026-12-12-barren-hints-design.md`.
//!
//! An area is a pause-map area, as the game's `LocationArea` volumes name
//! it at a check's position (`Regions::at`), not the Banc folder: Lake
//! Hylia and Lon Lon Ranch stand apart from Hyrule Field.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use anyhow::Result;
use ounce_formats::Romfs;

use super::{Hint, Kind, Place, STONES, article, choose};
use crate::generate::Spot;
use crate::map::regions::Regions;
use crate::per_dump::PerDump;
use crate::rng::Rng;
use crate::text;

/// The stream the barren areas are drawn from, apart from `choose`'s.
const DRAW: u64 = u64::from_le_bytes(*b"barren!!");
/// The stream the two kinds of hint are shuffled together from.
const JOIN: u64 = u64::from_le_bytes(*b"foolish!");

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
/// reason for an area to be hinted. `areas` is each spot's area ([`areas`]);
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

/// The hints a seed's stones read with `count` of them barren: the
/// barren areas are drawn first, then item hints that never name one of
/// them ([`choose`], less the spots whose printed area is a drawn one),
/// the two lists joined and shuffled by `seed`, and each stone given a
/// hint that isn't its own area ([`assign`]). The item hints give up
/// their tail so the stones stay at [`STONES`]. `area_name` is an area's
/// name as hints print it.
pub fn mixed(
    romfs: &Romfs,
    spots: &[Spot],
    wanted: &BTreeSet<&str>,
    named: &BTreeSet<&str>,
    count: usize,
    seed: u64,
    area_name: impl Fn(&str) -> String,
) -> Result<Vec<Hint>> {
    let areas = areas(romfs, spots)?;
    let drawn = pick(&candidates(spots, &areas), count, seed);
    if drawn.is_empty() {
        return Ok(choose(spots, wanted, named, seed));
    }
    let said: BTreeSet<String> = (drawn.iter())
        .filter_map(|h| match &h.place {
            Place::Area(area) => Some(area_name(area)),
            Place::Words(_) => None,
        })
        .collect();
    let rest: Vec<Spot> = (spots.iter())
        .filter(|s| !said.contains(&s.area_name))
        .cloned()
        .collect();
    let mut hints = choose(&rest, wanted, named, seed);
    hints.truncate(STONES.saturating_sub(drawn.len()));
    hints.extend(drawn);
    Rng::new(seed ^ JOIN).shuffle(&mut hints);
    let stones = stone_areas(romfs, &super::names(romfs)?)?;
    assign(&mut hints, &stones);
    Ok(hints)
}

/// Move the barren hints among `hints`' places, as the stones take them
/// (stone `i` reads hint `i % hints.len()`), until no stone reads a barren
/// hint naming the area it stands in: Link is there already. A barren hint
/// keeps its place when it can, and the item hints keep their order in the
/// rest. `stones` is each stone's area, in the stones' order. A clash no
/// arrangement mends stays.
pub fn assign(hints: &mut [Hint], stones: &[Option<String>]) {
    let len = hints.len();
    let barren: Vec<(usize, &str)> = (hints.iter().enumerate())
        .filter_map(|(at, h)| match (&h.kind, &h.place) {
            (Kind::Barren, Place::Area(area)) => Some((at, area.as_str())),
            _ => None,
        })
        .collect();
    let clash = |at: usize, area: &str| {
        (at..stones.len())
            .step_by(len)
            .any(|s| stones[s].as_deref() == Some(area))
    };
    // Each place's barren hint, by its index in `barren`, matched so no
    // barren hint takes a place of its own area.
    let mut held: Vec<Option<usize>> = vec![None; len];
    let mut loose = Vec::new();
    for b in 0..barren.len() {
        if !fit(b, &barren, &clash, &mut held, &mut vec![false; len]) {
            loose.push(b);
        }
    }
    // A hint no place suits takes the first place left.
    for b in loose {
        if let Some(free) = held.iter().position(Option::is_none) {
            held[free] = Some(b);
        }
    }
    let moves = |h: &Hint| matches!((&h.kind, &h.place), (Kind::Barren, Place::Area(_)));
    let mut items = hints.iter().filter(|h| !moves(h)).cloned();
    let placed: Vec<Hint> = (held.iter())
        .map(|b| match b {
            Some(b) => hints[barren[*b].0].clone(),
            None => items.next().expect("a place for each item hint"),
        })
        .collect();
    hints.clone_from_slice(&placed);
}

/// Place barren hint `b` (of `barren`, each its place and area) in a place
/// that suits it, moving another barren hint on when it must. `held` is
/// each place's barren hint so far, `seen` the places this try has been to.
fn fit(
    b: usize,
    barren: &[(usize, &str)],
    clash: &impl Fn(usize, &str) -> bool,
    held: &mut Vec<Option<usize>>,
    seen: &mut Vec<bool>,
) -> bool {
    let (from, area) = barren[b];
    let len = held.len();
    for at in (0..len).map(|d| (from + d) % len) {
        if seen[at] || clash(at, area) {
            continue;
        }
        seen[at] = true;
        let moved = match held[at] {
            None => true,
            Some(other) => fit(other, barren, clash, held, seen),
        };
        if moved {
            held[at] = Some(b);
            return true;
        }
    }
    false
}

/// The pause-map area of each stone in `names`, the stones' order: where
/// it stands, or `None` for a stone no map places.
pub fn stone_areas(romfs: &Romfs, names: &[String]) -> Result<Vec<Option<String>>> {
    let regions = every(romfs)?;
    let pins = crate::map::pins::stones(romfs, &HashMap::new())?;
    Ok(names
        .iter()
        .map(|name| {
            let pin = pins.iter().find(|p| p.name == *name)?;
            let at = stands(pin.room.as_deref(), pin.at);
            Some(area_at(&regions, &pin.map, at, &pin.area))
        })
        .collect())
}

/// The pause-map area of each of `spots`, by hash: the area the game's
/// volumes name at the spot's place on its map ([`Regions::at`]), else the
/// map's widest, else the Banc folder, which a spot no map places keeps.
pub fn areas(romfs: &Romfs, spots: &[Spot]) -> Result<HashMap<u64, String>> {
    let regions = every(romfs)?;
    let folders: HashMap<u64, &str> = spots.iter().map(|s| (s.hash, s.area.as_str())).collect();
    let mut out: HashMap<u64, String> = HashMap::new();
    for pin in crate::map::pins::pins_on(romfs, &HashMap::new(), spots)? {
        let folder = folders.get(&pin.hash).copied().unwrap_or_default();
        let at = stands(pin.room.as_deref(), pin.at);
        let area = area_at(&regions, &pin.map, at, folder);
        for hash in std::iter::once(pin.hash).chain(pin.also) {
            out.entry(hash).or_insert_with(|| area.clone());
        }
    }
    for s in spots {
        out.entry(s.hash).or_insert_with(|| s.area.clone());
    }
    Ok(out)
}

/// Where something stands for the area it's in: a room plan's checks and
/// stones count at its badge, as the map draws it: a grotto's under the
/// surface at its mouth, a room's past its picture's edge where the walk
/// out of it comes onto the picture.
fn stands(room: Option<&str>, at: [f32; 3]) -> [f32; 3] {
    use crate::map::past;
    let door = room.and_then(|id| {
        let grottos = crate::map::grottos::grottos().ok()?;
        let mouth = (grottos.pins.iter().find(|g| g.id == id)).map(|g| g.at);
        mouth.or_else(|| {
            (past::past().ok()?.iter())
                .find(|p| past::room_id(&p.map, p.room) == id)
                .map(|p| p.at)
        })
    });
    door.unwrap_or(at)
}

/// The area at `at` on `map`, or `folder` for a map with no area volume.
fn area_at(regions: &HashMap<String, Regions>, map: &str, at: [f32; 3], folder: &str) -> String {
    (regions.get(map))
        .and_then(|r| r.at(at).or_else(|| r.main()))
        .unwrap_or(folder)
        .to_owned()
}

/// Every map's areas, single-area maps too, read once per dump.
fn every(romfs: &Romfs) -> Result<Arc<HashMap<String, Regions>>> {
    static EVERY: PerDump<Arc<HashMap<String, Regions>>> = PerDump::new();
    EVERY.get(romfs, || Ok(Arc::new(Regions::every(romfs)?)))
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
    use crate::known::item;

    fn spot(hash: u64, area: &str, item: &str) -> Spot {
        Spot {
            hash,
            area: area.into(),
            item: item.into(),
            ..Default::default()
        }
    }

    fn wanted() -> BTreeSet<&'static str> {
        BTreeSet::from([item::HOOKSHOT.get()])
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
    fn a_stone_never_names_its_own_barren_area() {
        let barren = |area: &str| Hint {
            kind: Kind::Barren,
            place: Place::Area(area.into()),
            item: String::new(),
            hash: None,
        };
        let item = Hint {
            kind: Kind::Item,
            place: Place::Area("FakeHill".into()),
            item: "Item_FakeHook".into(),
            hash: Some(1),
        };
        let hill = Some("FakeHill".to_owned());
        let lake = Some("FakeLake".to_owned());
        let stones = [hill.clone(), lake.clone(), hill, lake, None, None];
        let mut hints = vec![barren("FakeHill"), barren("FakeLake"), item.clone()];
        assign(&mut hints, &stones);
        let clashes = |hints: &[Hint]| {
            (stones.iter().zip(hints.iter().cycle()))
                .filter(|(s, h)| {
                    h.kind == Kind::Barren
                        && matches!(&h.place, Place::Area(a) if s.as_ref() == Some(a))
                })
                .count()
        };
        assert_eq!(clashes(&hints), 0);
        assert_eq!(hints.len(), 3);
        assert!(hints.contains(&item));
        // An item hint never clashes, even naming the stone's own area.
        let mut only = vec![item.clone()];
        assign(&mut only, &stones);
        assert_eq!(only, [item]);
        // A lone barren hint every stone clashes with stays put.
        let lone = vec![barren("FakeHill")];
        let mut same = lone.clone();
        assign(&mut same, &[Some("FakeHill".into())]);
        assert_eq!(same, lone);
    }

    #[test]
    fn an_item_hint_never_names_a_barren_area() {
        // Item picks drop the spots whose printed area equals a drawn one.
        let named = BTreeSet::new();
        let spot = |hash, area: &str, name: &str| Spot {
            area_name: name.into(),
            ..spot(hash, area, item::HOOKSHOT.get())
        };
        let spots: Vec<Spot> = (0..60)
            .map(|h| match h % 2 {
                0 => spot(h, "FakeField", "Fake Field"),
                _ => spot(h, "FakeHill", "Fake Hill"),
            })
            .collect();
        let said: BTreeSet<String> = BTreeSet::from(["Fake Field".to_owned()]);
        let rest: Vec<Spot> = (spots.iter())
            .filter(|s| !said.contains(&s.area_name))
            .cloned()
            .collect();
        let hints = choose(&rest, &wanted(), &named, 7);
        assert_eq!(hints.len(), 30);
        assert!(
            hints
                .iter()
                .all(|h| h.place == Place::Area("FakeHill".into()))
        );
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

    /// A seed of the randomizer favorite, its stones reading hints with
    /// `barren` of them barren, and the items its rules name.
    fn seeded(
        romfs: &Romfs,
        name: &str,
        barren: u32,
    ) -> (crate::generate::Report, BTreeSet<String>, scratch::Scratch) {
        use crate::generate::shuffle;
        use crate::progress::Run;
        use crate::settings::{BARREN_HINTS, NewGame};
        let mut settings = crate::settings::favorites::randomizer();
        settings.insert("hints".into(), "always".into());
        settings.insert(BARREN_HINTS.into(), barren.into());
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let dir = scratch::dir(name);
        let fixed = crate::shuffle::Fixed::new();
        let report = shuffle(romfs, &dir, 7, &fixed, &new_game, &Run::silent()).unwrap();
        let checks = crate::checks::dealt(romfs, &new_game).unwrap();
        let (book, ctx) = (
            crate::rules::Book::load().unwrap(),
            crate::rules::Ctx::new(&new_game),
        );
        let world = crate::logic::World::build(romfs, &book, &ctx, &checks).unwrap();
        let wanted = world.items().into_iter().map(str::to_owned).collect();
        (report, wanted, dir)
    }

    fn refs(wanted: &BTreeSet<String>) -> BTreeSet<&str> {
        wanted.iter().map(String::as_str).collect()
    }

    #[test]
    fn a_barren_area_holds_nothing_on_the_way_of_the_hero() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (report, ..) = seeded(&romfs, "barren-holds", 10);
        assert!(
            report.spots.iter().any(|s| s.hero),
            "the Way is on the spots"
        );
        let areas = areas(&romfs, &report.spots).unwrap();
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
    fn barren_areas_are_pause_map_areas() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spots = crate::map::pins::every_check(&romfs).unwrap();
        let areas = areas(&romfs, &spots).unwrap();
        let named = |s: &Spot, prefix: &str| {
            crate::check_names::of(s.hash).is_some_and(|n| n.starts_with(prefix))
        };
        let lake: Vec<&Spot> = spots.iter().filter(|s| named(s, "LH ")).collect();
        let ranch: Vec<&Spot> = spots.iter().filter(|s| named(s, "LLR ")).collect();
        assert!(
            lake.len() > 10 && ranch.len() > 5,
            "{} {}",
            lake.len(),
            ranch.len()
        );
        // The folder holds all three, and the pause map tells them apart.
        assert!(lake.iter().chain(&ranch).all(|s| s.area == "HyruleField"));
        assert!(lake.iter().all(|s| areas[&s.hash] == "LakeHylia"));
        assert!(ranch.iter().all(|s| areas[&s.hash] == "LonLonRanch"));
        let field = spots.iter().filter(|s| named(s, "HF "));
        assert!(field.clone().count() > 10);
        assert!(
            field
                .filter(|s| s.area == "HyruleField")
                .all(|s| areas[&s.hash] != "LakeHylia")
        );
        // Every check has an area, and the game's text names each one.
        let names = crate::names::Names::load(&romfs, []).unwrap();
        for s in &spots {
            let area = areas
                .get(&s.hash)
                .unwrap_or_else(|| panic!("{s:?} has no area"));
            assert!(names.knows_area(area), "{area} has no text name");
        }
    }

    #[test]
    fn barren_stones_read_their_area_and_never_stand_in_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (report, _, dir) = seeded(&romfs, "barren-stones", 10);
        assert_eq!(report.stones.len(), STONES);
        let barren: Vec<_> = (report.stones.iter())
            .filter(|s| s.kind == Kind::Barren)
            .collect();
        assert!(
            barren.len() >= 10,
            "ten areas drawn, taking at least ten stones"
        );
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
        let at = stone_areas(&romfs, &names).unwrap();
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
    fn zero_barren_hints_leave_the_stones_as_today() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (report, wanted, _) = seeded(&romfs, "barren-zero", 0);
        assert_eq!(report.stones.len(), STONES);
        assert!(report.stones.iter().all(|s| s.kind == Kind::Item));
        // A report keeps a kind only for a barren hint.
        let json = serde_json::to_value(&report.stones).unwrap();
        assert!(
            json.as_array()
                .unwrap()
                .iter()
                .all(|s| s.get("kind").is_none())
        );
        // The stones read what `choose` always chose.
        let on = &crate::settings::NewGame::from_settings(
            &crate::settings::favorites::randomizer(),
            &[],
        )
        .unwrap()
        .on;
        let dedicated = crate::hints::dedicated(&report.spots, on, None, &[]);
        let chosen = choose(
            &report.spots,
            &refs(&wanted),
            &crate::hints::named(&dedicated),
            7,
        );
        assert!(!chosen.is_empty());
        let read: Vec<Option<u64>> = report.stones.iter().map(|s| s.hash).collect();
        let want: Vec<Option<u64>> = chosen.iter().cycle().take(STONES).map(|h| h.hash).collect();
        assert_eq!(read, want);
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
