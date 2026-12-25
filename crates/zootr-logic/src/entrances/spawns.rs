//! Spawn shuffle (spawn shuffle spec): where each age starts. A new file
//! boots at its age's start, and Warp (N64) takes Link back to it. Ship's
//! Shuffle Overworld Spawns, on the arrival points logic knows: exits'
//! arrivals, warp song pads, owl landings and the vanilla starts, on the
//! overworld's maps.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::{Kind, Table, folder, shared_area};
use crate::area_volumes::Regions;
use crate::known::{AreaName, MapName, Name, field, map};
use crate::logic::{Reach, WARP_SONGS};
use crate::names::Names;
use crate::rng::Rng;
use crate::rules::Book;
use crate::world::{self, Era, NO_START_POS, eras_of};

/// Where one age starts: a map, its arrival point, and what the warp and
/// the spoiler call it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub map: String,
    pub spot: String,
    /// Lands as a warp song does, on a spot no exit uses. Else as through
    /// an exit.
    pub warp: bool,
    /// "Link's house", or the area's name.
    pub name: String,
}

impl Start {
    /// As `MAP/SPOT`, the way `--spawn` names one.
    pub fn spawn(&self) -> String {
        format!("{}/{}", self.map, self.spot)
    }

    /// As a world outside the app names it, `map/spot` kebab-cased, so no
    /// internal id shows.
    pub fn public(&self) -> String {
        let kebab = |id: &str| super::kebab(&id.replace('_', ""));
        format!("{}/{}", kebab(&self.map), kebab(&self.spot))
    }

    /// Its map's area, either era's copy.
    pub fn area(&self) -> AreaName {
        AreaName::of(folder(&self.map))
    }

    /// The event a map change boots on arrival here: the warp songs' for a
    /// warp's spot, else the one an exit boots, as the dev teleport does.
    pub fn boot(&self) -> &'static crate::known::Name {
        match self.warp {
            true => crate::known::scene::OCARINA_WARP_ARRIVE,
            false => crate::known::scene::SY_BANC_CHANGE_ARRIVE,
        }
    }
}

/// Each age's start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spawns {
    pub child: Start,
    pub adult: Start,
}

/// Each age's start an Archipelago world rolled, by [`Start::public`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnPins {
    pub child: String,
    pub adult: String,
}

/// The fewest areas, and checks, Link reaches from a start a roll keeps,
/// with what he starts with and nothing found on the way. Fewer, and the
/// fill has to hand him his way out first (an ocarina and a warp song at
/// the crater or the Colossus).
pub const LEAVE_AREAS: usize = 3;
pub const LEAVE_CHECKS: usize = 10;

/// Whether a roll keeps a start Link reaches this much from.
pub fn leaves(reach: &Reach) -> bool {
    reach.areas.len() >= LEAVE_AREAS && reach.checks >= LEAVE_CHECKS
}

/// The vanilla starts: Link's bed, and the Prelude of Light's arrival in
/// the Temple of Time, as Ship's adult start.
const VANILLA: [(&str, &MapName, &Name); 2] = [
    (
        "Link's house",
        map::KOKIRI_FOREST_CHILD,
        field::RETURN_FROM_DREAM_WORLD,
    ),
    (
        "the Temple of Time",
        map::MARKET_ADULT,
        field::LIGHT_PRELUDE,
    ),
];

impl Default for Spawns {
    fn default() -> Self {
        let [child, adult] = VANILLA.map(|(name, map, spot)| Start {
            map: map.to_string(),
            spot: spot.to_string(),
            warp: true,
            name: name.into(),
        });
        Self { child, adult }
    }
}

impl Spawns {
    pub fn of(&self, era: Era) -> &Start {
        match era {
            Era::Child => &self.child,
            Era::Adult => &self.adult,
        }
    }

    pub fn is_vanilla(&self) -> bool {
        *self == Self::default()
    }

    /// Each age's start as an Archipelago seed carries it.
    pub fn pins(&self) -> SpawnPins {
        SpawnPins {
            child: self.child.public(),
            adult: self.adult.public(),
        }
    }
}

/// The starts a spawn can roll, each with the age it serves and the area
/// it lands in, by the game's own map: the field's map holds Lake Hylia
/// and Lon Lon Ranch too.
pub struct Pool {
    starts: Vec<(Era, Start)>,
    regions: StartRegions,
}

/// The areas of starts on maps of several, by map then spot.
type StartRegions = HashMap<String, HashMap<String, String>>;

/// The area `start` lands in: its region on a map of several, else its
/// map's area.
fn region_of<'a>(regions: &'a StartRegions, start: &'a Start) -> &'a str {
    let region = regions.get(&start.map).and_then(|m| m.get(&start.spot));
    region.map_or_else(|| folder(&start.map), String::as_str)
}

impl Pool {
    /// Every arrival point on an overworld map that an exit lands at, a
    /// warp song or an owl lands at, or a vanilla start is, for each age
    /// whose map it is. Never a dungeon's, a boss's or a minigame's.
    pub fn read(romfs: &Romfs, table: &Table, book: &Book) -> Result<Self> {
        // Each age's overworld maps: where its copy of an overworld exit
        // leads. Ganon's Castle's grounds are adult's alone, though their
        // map has no era.
        let overworld: BTreeSet<(Era, MapName)> = (table.of_kind(Kind::Overworld))
            .flat_map(|i| Era::BOTH.map(|era| Some((era, table.exit(i).map(era)?))))
            .flatten()
            .collect();
        let exits = world::exits(romfs)?;
        let mut arrivals: BTreeSet<(Era, MapName, &str, bool)> = (exits.iter())
            .filter(|e| e.to_start != NO_START_POS)
            .map(|e| (e.era, e.to, e.to_start.as_str(), false))
            .collect();
        let rides = (book.rides.iter()).map(|r| (r.to.as_str(), r.lands.as_str()));
        let rides: BTreeSet<_> = rides.collect();
        // The bed is no flow's map change: the opening wakes Link there.
        let vanilla = VANILLA.iter().map(|(_, m, s)| (**m, s.get()));
        let destinations = crate::world::destinations(romfs)?;
        let warps = (destinations.iter())
            .filter_map(|d| d.split_once('/'))
            .filter(|&(map, spot)| {
                let song = WARP_SONGS.iter().any(|s| s.get() == spot);
                song || rides.contains(&(map, crate::logic::regions::spelled(spot).as_str()))
            })
            .map(|(map, spot)| (MapName::of(map), spot));
        for (map, spot) in vanilla.chain(warps) {
            for era in eras_of(&map) {
                arrivals.insert((era, map, spot, true));
            }
        }
        let names = Names::load(romfs, std::iter::empty())?;
        let lands = crate::logic::landings(book, &exits)?;
        let mut out: Vec<(Era, Start)> = Vec::new();
        for (era, map, spot, warp) in arrivals {
            // An exit's arrival that's also a warp's lands as through the exit.
            let taken = out
                .iter()
                .any(|(e, s)| *e == era && s.map == map && s.spot == spot);
            // A child exit can land on an adult map (the fortress): never a
            // start for the age whose map it isn't.
            let own = eras_of(&map).contains(&era);
            // Nor a spot its live area map doesn't have.
            if !overworld.contains(&(era, map)) || !own || taken || !lands(&map, spot) {
                continue;
            }
            let start = Start {
                map: map.get().into(),
                spot: spot.into(),
                warp,
                name: String::new(),
            };
            out.push((era, start));
        }
        let regions = regions_of(romfs, &out)?;
        for (_, start) in &mut out {
            let region = region_of(&regions, start).to_owned();
            start.name = name_of(start, &region, &names);
        }
        Ok(Self {
            starts: out,
            regions,
        })
    }

    /// The area `start` lands in, as [`region_of`] finds it.
    pub fn region<'a>(&'a self, start: &'a Start) -> &'a str {
        region_of(&self.regions, start)
    }

    /// Each age's start, at random, among those `keep` keeps by index in
    /// [`Pool::starts`]: its own age's, in an area the other's isn't, as
    /// Ship keeps two one-way entrances out of one scene. Each region is as
    /// likely as another, then each start in it, so an area with many ways
    /// in comes up no more often than one with a single way. An age `keep`
    /// leaves no start keeps its vanilla one.
    pub fn roll(&self, rng: &mut Rng, keep: &dyn Fn(usize) -> bool) -> Spawns {
        let pick = |era: Era, rng: &mut Rng, not: Option<&str>| {
            let kept = (self.starts.iter().enumerate())
                .filter(|(i, (e, s))| *e == era && Some(folder(&s.map)) != not && keep(*i))
                .map(|(_, (_, s))| s);
            let picked = self.pick(rng, kept, |s| s).cloned();
            picked.unwrap_or_else(|| Spawns::default().of(era).clone())
        };
        let child = pick(Era::Child, rng, None);
        let adult = pick(Era::Adult, rng, Some(folder(&child.map)));
        Spawns { child, adult }
    }

    /// One of `of` at random, none where it's empty: each region as likely
    /// as another, then each in it, by the start `start` gives.
    pub(super) fn pick<'a, T>(
        &'a self,
        rng: &mut Rng,
        of: impl Iterator<Item = &'a T>,
        start: impl Fn(&T) -> &Start,
    ) -> Option<&'a T> {
        let mut by_region: BTreeMap<&str, Vec<&T>> = BTreeMap::new();
        for t in of {
            by_region.entry(self.region(start(t))).or_default().push(t);
        }
        let regions: Vec<Vec<&T>> = by_region.into_values().collect();
        if regions.is_empty() {
            return None;
        }
        let of = rng.pick(&regions);
        Some(*rng.pick(of))
    }

    /// How far Link goes from each start ([`Pool::starts`]' order) on
    /// `new_game`'s settings and `entrances`, with what he starts with: `None`
    /// for one that lands nowhere.
    pub fn reaches(
        &self,
        data: &mut crate::logic::Data,
        book: &Book,
        checks: &[crate::checks::ItemCheck],
        new_game: &crate::settings::NewGame,
        entrances: &super::Entrances,
    ) -> Result<Vec<Option<Reach>>> {
        let ctx = crate::rules::Ctx {
            landing: self.starts.clone(),
            ..crate::rules::Ctx::new(new_game, entrances)
        };
        let world = crate::logic::World::from_data(data, book, &ctx, checks)?;
        Ok(world.start_reaches(&crate::logic::held::start(new_game)))
    }

    /// The starts `pins` names, each its age's from this pool.
    pub fn pinned(&self, pins: &SpawnPins) -> Result<Spawns> {
        let of = |era: Era, spawn: &str| {
            let found = (self.starts.iter()).find(|(e, s)| *e == era && s.public() == spawn);
            let found = found.with_context(|| format!("no {era} start {spawn} to pin"))?;
            Ok::<_, anyhow::Error>(found.1.clone())
        };
        Ok(Spawns {
            child: of(Era::Child, &pins.child)?,
            adult: of(Era::Adult, &pins.adult)?,
        })
    }

    /// Every start a roll picks from, each with its age.
    pub fn starts(&self) -> &[(Era, Start)] {
        &self.starts
    }

    /// Each age's start with the longest names, the most the table holds.
    #[cfg(any(test, feature = "fixture"))]
    pub fn longest(&self) -> Spawns {
        let of = |era: Era| {
            let starts = self.starts.iter().filter(|(e, _)| *e == era);
            let longest = starts.max_by_key(|(_, s)| s.map.len() + s.spot.len());
            longest.expect("a start for each age").1.clone()
        };
        Spawns {
            child: of(Era::Child),
            adult: of(Era::Adult),
        }
    }
}

/// Each start's region, on the maps that hold more than one, by where its
/// spot stands.
fn regions_of(romfs: &Romfs, starts: &[(Era, Start)]) -> Result<StartRegions> {
    let maps: BTreeSet<&str> = starts.iter().map(|(_, s)| s.map.as_str()).collect();
    let mut out = StartRegions::new();
    for map in maps {
        let plain = MapName::of(crate::world::plain_map(map));
        let Some(regions) = Regions::of_map(romfs, &plain)? else {
            continue;
        };
        let placed = crate::placed::placements_in(romfs, &MapName::of(map))?;
        for (_, s) in starts.iter().filter(|(_, s)| s.map == map) {
            let at = placed
                .iter()
                .find(|p| p.label.as_deref() == Some(s.spot.as_str()));
            let region = at.and_then(|p| regions.at(p.pose.at)).or(regions.main());
            if let Some(region) = region {
                let spots = out.entry(s.map.clone()).or_default();
                spots.insert(s.spot.clone(), region.to_owned());
            }
        }
    }
    Ok(out)
}

/// What the warp's prompt and the spoiler call `start`: a vanilla start
/// by its own name, wherever it stands in either era, else its region's
/// (Lake Hylia, not the field whose map holds it).
fn name_of(start: &Start, region: &str, names: &Names) -> String {
    let vanilla =
        (VANILLA.iter()).find(|(_, m, s)| s.get() == start.spot && shared_area(m) == start.area());
    match vanilla {
        Some((name, ..)) => (*name).into(),
        None => names.area(region),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::entrances::fixture::pool;
    use crate::known::{ItemName, Name};
    use crate::settings::{Setting, StartingAge};

    fn has_map(pool: &Pool, era: Era, map: &str) -> bool {
        pool.starts().iter().any(|(e, s)| *e == era && s.map == map)
    }

    #[test]
    fn the_vanilla_spawns_are_the_bed_and_the_temple() {
        let s = Spawns::default();
        assert!(s.is_vanilla());
        assert_eq!(s.of(Era::Child).map, map::KOKIRI_FOREST_CHILD.get());
        assert_eq!(s.of(Era::Adult).spot, field::LIGHT_PRELUDE.get());
        assert_eq!(s.child.name, "Link's house");
        assert_eq!(s.adult.name, "the Temple of Time");
    }

    #[test]
    fn the_pool_holds_the_vanilla_starts_and_no_dungeon() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        let has = |era, s: &Start| pool.starts().iter().any(|(e, p)| *e == era && p == s);
        let vanilla = Spawns::default();
        assert!(has(Era::Child, &vanilla.child), "the bed");
        assert!(has(Era::Adult, &vanilla.adult), "the Temple");
        let grounds = map::GANON_CASTLE.get();
        assert!(
            !has_map(&pool, Era::Child, grounds),
            "child at Ganon's Castle"
        );
        assert!(
            has_map(&pool, Era::Adult, grounds),
            "adult at Ganon's Castle"
        );
        for (era, s) in pool.starts() {
            assert!(eras_of(&s.map).contains(era), "{era} {}", s.spawn());
            assert!(!s.name.is_empty(), "{}", s.spawn());
            assert!(Dungeon::holding(&s.map).is_none(), "{}", s.spawn());
        }
        // Both eras have a choice wide enough to need rolling.
        for era in Era::BOTH {
            let n = pool.starts().iter().filter(|(e, _)| *e == era).count();
            assert!(n > 20, "{era}: {n}");
        }
    }

    /// A roll keeps only the starts `keep` does, and an age it leaves none
    /// starts where the vanilla game does.
    #[test]
    fn an_age_with_no_start_kept_rolls_its_vanilla_one() {
        let start = |map: &str| Start {
            map: map.into(),
            spot: "FakeSpot".into(),
            warp: true,
            name: map.into(),
        };
        let pool = Pool {
            starts: vec![
                (Era::Child, start("FakeHill_Child")),
                (Era::Adult, start("FakeLake_Adult")),
            ],
            regions: HashMap::new(),
        };
        let rng = &mut Rng::new(0);
        let kept = pool.roll(rng, &|_| true);
        assert_eq!(
            (kept.child, kept.adult),
            (start("FakeHill_Child"), start("FakeLake_Adult"))
        );
        assert_eq!(pool.roll(rng, &|_| false), Spawns::default());
        let child_only = pool.roll(rng, &|i| i == 0);
        assert_eq!(child_only.child, start("FakeHill_Child"));
        assert_eq!(child_only.adult, Spawns::default().adult);
    }

    /// The crater's warp pad and the Colossus leave Link one way out each
    /// (an ocarina and a warp song) and nothing to find before it: a roll
    /// keeps neither until he starts with that way out. The Temple of
    /// Time's is kept either way.
    #[test]
    fn the_crater_and_the_colossus_start_link_only_once_he_can_warp_out() {
        use crate::known::item::{MELODY_LIGHT_PRELUDE, OCARINA_FAIRY};
        use crate::settings::{NewGame, favorites};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        let book = Book::built_in().unwrap();
        let settings = favorites::randomizer_and([(Setting::ShuffleSpawns, true.into())].into());
        let doors = crate::entrances::Entrances::default();
        let kept = |give: &[&ItemName]| {
            let new_game = NewGame {
                give: give.iter().map(|&&n| n).collect(),
                ..NewGame::from_settings(&settings).unwrap()
            };
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let mut data = crate::logic::Data::read(&romfs, &checks).unwrap();
            let reaches = pool
                .reaches(&mut data, book, &checks, &new_game, &doors)
                .unwrap();
            let kept = |era: Era, spot: &Name| {
                let at = pool
                    .starts()
                    .iter()
                    .position(|(e, s)| *e == era && s.spot == spot.get());
                leaves(
                    reaches[at.expect("a start there")]
                        .as_ref()
                        .expect("it lands"),
                )
            };
            [
                kept(Era::Child, field::FIRE_BOLERO),
                kept(Era::Adult, field::SPIRIT_REQUIEM),
                kept(Era::Adult, field::LIGHT_PRELUDE),
            ]
        };
        assert_eq!(kept(&[]), [false, false, true]);
        assert_eq!(
            kept(&[OCARINA_FAIRY, MELODY_LIGHT_PRELUDE]),
            [true, true, true]
        );
    }

    /// Adult Mido shuts the Sacred Forest Meadow and the woods' far end
    /// off from the rest of the forest, and an adult start leaves him
    /// there: a roll keeps no start past him until he stands aside, by
    /// the Open Forest (Adult) preset or by Saria's Song in Link's start.
    #[test]
    fn a_start_past_adult_mido_waits_for_him_to_stand_aside() {
        use crate::known::item::{MELODY_SARIA_SONG, OCARINA_FAIRY};

        use crate::settings::{NewGame, favorites};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        let book = Book::built_in().unwrap();
        let past: Vec<usize> = (pool.starts().iter().enumerate())
            .filter(|(_, (era, s))| {
                *era == Era::Adult
                    && (s.map == map::SACRED_FOREST_MEADOW_ADULT.get()
                        || s.spot == field::LOST_WOOD_FRONT_OF_SACRED_FOREST_MEADOW.get())
            })
            .map(|(i, _)| i)
            .collect();
        assert_eq!(past.len(), 4, "the meadow's three and the woods' far end");
        let doors = crate::entrances::Entrances::default();
        let kept = |open: bool, give: &[&ItemName]| {
            let settings = favorites::randomizer_and(
                [
                    (Setting::ShuffleSpawns, true.into()),
                    (Setting::StartingAge, StartingAge::Adult.into()),
                    (Setting::OpenForestAdult, open.into()),
                ]
                .into(),
            );
            let new_game = NewGame {
                give: give.iter().map(|&&n| n).collect(),
                ..NewGame::from_settings(&settings).unwrap()
            };
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let mut data = crate::logic::Data::read(&romfs, &checks).unwrap();
            let reaches = pool
                .reaches(&mut data, book, &checks, &new_game, &doors)
                .unwrap();
            (past.iter())
                .filter(|&&i| reaches[i].as_ref().is_some_and(leaves))
                .count()
        };
        assert_eq!(kept(false, &[]), 0);
        assert_eq!(kept(true, &[]), 4);
        assert_eq!(kept(false, &[OCARINA_FAIRY, MELODY_SARIA_SONG]), 4);
    }

    #[test]
    fn a_roll_gives_each_age_its_own_era_in_two_areas() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        for seed in 0..200 {
            let spawns = pool.roll(&mut Rng::new(seed), &|_| true);
            assert_ne!(spawns.child.area(), spawns.adult.area(), "seed {seed}");
            for era in Era::BOTH {
                let s = spawns.of(era);
                assert!(pool.starts().contains(&(era, s.clone())), "{seed}");
            }
            assert_eq!(spawns, pool.roll(&mut Rng::new(seed), &|_| true));
            // As an Archipelago seed carries them.
            assert_eq!(pool.pinned(&spawns.pins()).unwrap(), spawns);
        }
    }

    /// Adult's Zora's Domain is frozen at the start: its way in from the
    /// lake stands under the ice and locks Link in. Child's pool is water.
    #[test]
    fn the_frozen_domains_way_in_from_the_lake_is_no_adult_start() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        let from_lake = |era, map: &MapName| {
            (pool.starts().iter()).any(|(e, s)| {
                *e == era
                    && s.map == map.get()
                    && s.spot == field::ZORA_DOMAIN_FROM_LAKE_HYLIA.get()
            })
        };
        assert!(!from_lake(Era::Adult, map::ZORA_DOMAIN_ADULT), "adult");
        assert!(from_lake(Era::Child, map::ZORA_DOMAIN_CHILD), "child");
    }

    #[test]
    fn lake_hylia_is_a_region_of_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        let lake = (pool.starts().iter())
            .find(|(_, s)| s.spot == field::OUTSIDE_OF_WATER_TEMPLE.get())
            .expect("the Water Temple's door is a start");
        assert_eq!(pool.region(&lake.1), "LakeHylia");
        assert_eq!(lake.1.name, "Lake Hylia");
    }

    #[test]
    fn a_region_with_many_ways_in_rolls_as_often_as_any() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        let regions: BTreeSet<&str> = (pool.starts().iter())
            .filter(|(e, _)| *e == Era::Child)
            .map(|(_, s)| pool.region(s))
            .collect();
        let rolls = 4000;
        let field = (0..rolls)
            .map(|seed| pool.roll(&mut Rng::new(seed), &|_| true).child)
            .filter(|s| pool.region(s) == "HyruleField")
            .count();
        // The field has the most ways in; by start it rolled 16%, by region
        // it rolls one in as many regions as there are.
        let fair = rolls as f64 / regions.len() as f64;
        assert!(
            (field as f64 - fair).abs() < fair * 0.25,
            "{field} of {rolls}, fair {fair:.0}"
        );
    }
}
