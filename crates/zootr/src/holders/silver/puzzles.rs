//! The silver rupee puzzles, read from the logic data, and what each one's
//! count and copies are named.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use oot_api::Area;
use serde::Deserialize;

use crate::checks::ItemCheck;
use crate::copies::MADE;
use crate::known::{MapName, map};
use crate::names::slug;
use crate::settings::SilverRupees;

/// Rupees a puzzle's door asks for.
pub const PER_PUZZLE: usize = 5;
const COUNT: &str = "Rando_Silver_";

/// What this module reads of a dungeon's `place.toml`: its puzzles.
#[derive(Deserialize)]
struct Place {
    #[serde(default, rename = "silver-puzzle")]
    puzzle: Vec<Entry>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    name: String,
    counter: u64,
    rooms: Vec<u32>,
    checks: Vec<u64>,
    /// The room Link comes in from when the set appears, for a set the
    /// room's logic module makes by the door Link came in by.
    #[serde(default, rename = "appears-from")]
    appears_from: Option<u32>,
}

/// One silver rupee puzzle: a counter and the five rupees it links.
#[derive(Debug)]
pub struct Puzzle {
    /// Its dungeon's map, a Banc folder.
    pub map: &'static str,
    pub name: String,
    /// The counter's placement hash.
    pub counter: u64,
    /// The rooms behind its door that Link reaches no other way.
    pub rooms: Vec<u32>,
    /// The checks behind it outside those rooms, by placement hash.
    pub checks: Vec<u64>,
    /// Its rule atom's name, after `silver:`.
    pub slug: String,
    /// The room the set is met from, when the door Link came in by makes
    /// it appear: derive starts its rupees at that door.
    pub appears_from: Option<u32>,
}

impl Puzzle {
    /// Whether `check` lies behind the puzzle's door.
    pub fn behind(&self, check: &ItemCheck) -> bool {
        self.checks.contains(&check.hash)
            || (check.area == self.map && check.room.is_some_and(|r| self.rooms.contains(&r)))
    }
}

/// The maps with silver rupee puzzles, in the order that numbers their
/// puzzles: each with the name its rule atoms take (its pretty name as a
/// slug) and its place's folder under `areas/`, spelled out so the
/// puzzles load without the game's names.
pub const MAPS: [(&MapName, &str, Area); 6] = [
    (
        map::BOTTOM_OF_THE_WELL,
        "bottom-of-the-well",
        Area::BottomOfTheWell,
    ),
    (map::ICE_CAVERN, "ice-cavern", Area::IceCavern),
    (map::SHADOW_TEMPLE, "shadow-temple", Area::ShadowTemple),
    (map::SPIRIT_TEMPLE, "spirit-temple", Area::SpiritTemple),
    (
        map::GERUDO_TRAINING_GROUND,
        "gerudo-training-ground",
        Area::GerudoTrainingGround,
    ),
    (
        map::INSIDE_GANON_CASTLE,
        "inside-ganon-castle",
        Area::InsideGanonsCastle,
    ),
];

/// Every puzzle, one per counter, 17 in all: each dungeon's in
/// [`MAPS`]' order, and in a dungeon in its `place.toml`'s order. A
/// puzzle's number NN (01 to 17) is its place in that order, so moving one
/// renumbers its item.
///
/// A `[[silver-puzzle]]`'s `counter` is the counter's placement hash: its
/// 5 rupees are the counter's links, read from the map rather than
/// written. Its `rooms` are the rooms behind its door Link can reach no
/// other way: every check there, and every exit placed there, needs all 5
/// rupees. A room behind two puzzles is listed under both. Its `checks`
/// are checks behind it outside those rooms, by placement hash: a chest
/// the puzzle makes appear, a gift with no placement, a check in another
/// map past an exit. Every counter stands at its door, so the door is the
/// shutter, gate or net at the counter's own spot. A puzzle that opens
/// only a way round (a shortcut) has no rooms and no checks: what lies
/// past it opens another way too.
pub static PUZZLES: LazyLock<Vec<Puzzle>> =
    LazyLock::new(|| load(zootr_logic::data::BUILT_IN).expect("the dungeons' [[silver-puzzle]]"));

/// The puzzles of each map's place in `tree`, the data tree. Puzzles in
/// any other place are refused.
fn load(tree: &[(&str, &str)]) -> Result<Vec<Puzzle>> {
    let mut places = BTreeMap::new();
    for (path, text) in tree {
        let Some(folder) =
            (path.strip_prefix("areas/")).and_then(|p| p.strip_suffix("/place.toml"))
        else {
            continue;
        };
        let place: Place = toml::from_str(text).with_context(|| path.to_string())?;
        if !place.puzzle.is_empty() {
            ensure!(
                MAPS.iter().any(|(.., f)| f.word() == folder),
                "{path}: no map with silver rupees is {folder}"
            );
            places.insert(folder, place.puzzle);
        }
    }
    let mut out: Vec<Puzzle> = Vec::new();
    for (m, name, folder) in MAPS {
        let map = m.get();
        for e in places.remove(folder.word()).unwrap_or_default() {
            let puzzle = Puzzle {
                map,
                slug: format!("{name}-{}", slug(&e.name)),
                name: e.name,
                counter: e.counter,
                rooms: e.rooms,
                checks: e.checks,
                appears_from: e.appears_from,
            };
            let twice = |p: &Puzzle| p.counter == puzzle.counter || p.slug == puzzle.slug;
            ensure!(!out.iter().any(twice), "{} twice", puzzle.slug);
            out.push(puzzle);
        }
    }
    Ok(out)
}

/// The puzzle whose atom is `silver:<slug>`, by its number from 1.
pub fn by_slug(slug: &str) -> Option<(usize, &'static Puzzle)> {
    numbered().find(|(_, p)| p.slug == slug)
}

/// Each puzzle by its number, from 1.
pub fn numbered() -> impl Iterator<Item = (usize, &'static Puzzle)> {
    PUZZLES.iter().enumerate().map(|(i, p)| (i + 1, p))
}

/// The Int counting puzzle `nn`'s rupees Link holds.
pub fn count(nn: usize) -> String {
    format!("{COUNT}{nn:02}")
}

/// The copy logic counts for puzzle `nn`'s door: one of its five rupees.
pub fn rupee(nn: usize) -> String {
    format!("{MADE}{RUPEE}{nn:02}")
}

/// The pouch holding all of puzzle `nn`'s rupees at once.
pub fn pouch(nn: usize) -> String {
    format!("{MADE}{POUCH}{nn:02}")
}

const RUPEE: &str = "SilverRupee";
const POUCH: &str = "SilverPouch";

/// The puzzle whose rupee or pouch copy `item` is, by its number, and
/// whether it's the pouch.
pub fn copy_of(item: &str) -> Option<(usize, bool)> {
    let rest = item.strip_prefix(MADE)?;
    let (pouch, nn) = match rest.strip_prefix(RUPEE) {
        Some(nn) => (false, nn),
        None => (true, rest.strip_prefix(POUCH)?),
    };
    let two = nn.len() == 2 && nn.bytes().all(|b| b.is_ascii_digit());
    let nn: usize = nn.parse().ok().filter(|_| two)?;
    (1..=PUZZLES.len()).contains(&nn).then_some((nn, pouch))
}

/// What a copy of `puzzle`'s is called: its rupee, or its pouch.
pub fn full_name(puzzle: &Puzzle, is_pouch: bool) -> Result<String> {
    let dungeon = crate::areas::area(puzzle.map)?;
    let what = match is_pouch {
        true => "Silver Rupee Pouch",
        false => "Silver Rupee",
    };
    Ok(format!("{dungeon} {what} ({})", puzzle.name))
}

/// The English name of `item`'s get, if it's a silver copy.
pub fn english_name(item: &str) -> Option<String> {
    let (nn, is_pouch) = copy_of(item)?;
    full_name(&PUZZLES[nn - 1], is_pouch).ok()
}

/// The copies `mode` deals: five rupees a puzzle, or one pouch.
pub fn dealt(mode: SilverRupees) -> Vec<&'static str> {
    static RUPEES: LazyLock<Vec<String>> = LazyLock::new(|| {
        (numbered().flat_map(|(nn, _)| std::iter::repeat_n(rupee(nn), PER_PUZZLE))).collect()
    });
    static POUCHES: LazyLock<Vec<String>> =
        LazyLock::new(|| numbered().map(|(nn, _)| pouch(nn)).collect());
    let copies: &[String] = match mode {
        SilverRupees::Vanilla => &[],
        SilverRupees::Shuffled => &RUPEES,
        SilverRupees::Pouches => &POUCHES,
    };
    copies.iter().map(String::as_str).collect()
}

/// Whether `item` is a silver rupee or pouch copy.
pub fn is_copy(item: &str) -> bool {
    copy_of(item).is_some()
}

#[cfg(test)]
mod tests {
    use oot_api::Placement;

    use super::*;
    use crate::known::actor;
    use crate::names::pretty;

    #[test]
    fn each_map_goes_by_its_pretty_name() {
        needs_names!();
        for (m, name, _) in MAPS {
            assert_eq!(slug(&pretty(m.get())), name);
        }
    }

    #[test]
    fn the_table_numbers_17_puzzles_in_a_fixed_order() {
        assert_eq!(PUZZLES.len(), 17);
        let (first, last) = (&PUZZLES[0], &PUZZLES[16]);
        assert_eq!(
            (first.counter, first.map),
            (
                Placement::BotWBasementSilverRupeeCounter.hash(),
                map::BOTTOM_OF_THE_WELL.get()
            )
        );
        assert_eq!(first.slug, "bottom-of-the-well-basement");
        assert_eq!(
            last.counter,
            Placement::GanonsCastleSpiritTrialSilverRupeeCounter.hash()
        );
        assert_eq!(last.slug, "inside-ganon-castle-spirit-trial-armos-room");
        assert_eq!(
            by_slug("gerudo-training-ground-boulder-room-wolfos-door")
                .unwrap()
                .0,
            10
        );
        assert!(by_slug("fake-temple-basement").is_none());
    }

    #[test]
    fn a_dungeon_or_counter_the_table_cant_place_is_refused() {
        let entry = |counter: u64| {
            format!(
                "[[silver-puzzle]]\nname = \"Fake Room\"\ncounter = {counter}\nrooms = []\nchecks = []\n"
            )
        };
        let at = |folder: &str, text: &str| load(&[(&format!("areas/{folder}/place.toml"), text)]);
        assert!(at("fake-temple", &entry(1)).is_err());
        assert!(at(Area::IceCavern.word(), &entry(1).repeat(2)).is_err());
        assert_eq!(
            at(Area::IceCavern.word(), &entry(1)).unwrap()[0].slug,
            "ice-cavern-fake-room"
        );
        // The castle's folder isn't its puzzles' slug.
        let castle = at(Area::InsideGanonsCastle.word(), &entry(1)).unwrap();
        assert_eq!(castle[0].slug, "inside-ganon-castle-fake-room");
    }

    #[test]
    fn a_copy_names_its_puzzle_and_nothing_else_reads_as_one() {
        needs_names!();
        assert_eq!(rupee(3), "Item_Rando_SilverRupee03");
        assert_eq!(copy_of(&rupee(3)), Some((3, false)));
        assert_eq!(copy_of(&pouch(17)), Some((17, true)));
        for other in [
            "Item_Rando_SilverRupee18",
            "Item_Rando_SilverRupee003",
            "Item_Rando_KeyRing01",
            actor::OBJ_RUPEE_TOKEN_SILVER.get(),
        ] {
            assert!(!is_copy(other), "{other}");
        }
    }
}
