//! Entrance hints: a stone says where a shuffled way leads. See
//! `docs/superpowers/specs/2026-12-12-entrance-hints-design.md`.
//!
//! A way stands beside the arrival point its way back lands at, so all
//! three areas a hint names are an arrival's: where the way stands, where
//! it led in the game, and where it leads in this seed.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use super::area::Arrivals;
use super::{Hint, Kind, Place, phrase, subject};
use crate::entrances::{Entrances, Exit, Kind as ExitKind, Role, Shuffle, Table};
use crate::known::MapName;
use crate::rng::Rng;
use crate::settings::NewGame;
use crate::text;
use crate::world::Era;

/// The stream the ways are drawn from, apart from the other hints'.
const DRAW: u64 = u64::from_le_bytes(*b"doorways");

/// A way out of an area and where it leads: the ways by their rows in the
/// spoiler and the tracker ([`Exit::row`]), the areas by the pause map's key.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Way {
    pub exit: String,
    /// The way whose arrival it takes.
    pub target: String,
    /// The way back it tells as well, with its target: none once ways
    /// decouple.
    pub back: Option<(String, String)>,
    /// Where it stands.
    pub from: String,
    /// Where it led in the game.
    pub vanilla: String,
    /// Where it leads in this seed.
    pub to: String,
}

/// The two areas a hint names a way by: where it stands and where it led.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub from: String,
    pub vanilla: String,
}

/// Each way a hint could tell of, by its place in `table`: the dungeons'
/// front doors and the ways between overworld areas, the water of one only when
/// it leads apart from its land. None for one whose ends differ by Link's
/// age, which no line says truly for both.
pub fn named(table: &Table, arrivals: &Arrivals, water_apart: bool) -> Vec<(usize, Option<Named>)> {
    (0..table.exits().len())
        .filter(|&i| {
            let kind = table.exit(i).kind;
            matches!(kind, ExitKind::Overworld | ExitKind::Dungeon(Role::Into(_)))
                || (water_apart && kind == ExitKind::Water)
        })
        .map(|i| {
            let exit = table.exit(i);
            let ends = exit.pair.and_then(|back| {
                Some(Named {
                    from: lands(table.exit(back), arrivals, Exit::leads)?,
                    vanilla: lands(exit, arrivals, Exit::leads)?,
                })
            });
            (i, ends)
        })
        .collect()
}

/// The area both ages land in by `at`, or none when they differ. A spot an
/// age's map doesn't have (the child's Gerudo Fortress) says nothing while
/// the other age's has it.
pub fn lands<'a>(
    exit: &'a Exit,
    arrivals: &Arrivals,
    at: impl Fn(&'a Exit, Era) -> Option<(MapName, &'a str)>,
) -> Option<String> {
    let mut spots: Vec<_> = (Era::BOTH.into_iter())
        .filter_map(|era| at(exit, era))
        .collect();
    if spots.iter().any(|s| arrivals.placed(*s)) {
        spots.retain(|s| arrivals.placed(*s));
    }
    let mut areas = spots.into_iter().map(|spot| arrivals.area(spot));
    let first = areas.next()?;
    areas.all(|a| a == first).then_some(first)
}

/// The entrance hints of a seed playing `new_game` with `entrances`: none while the setting
/// is 0 or nothing shuffles. `area_name` is an area's name as hints print it.
pub fn drawn(
    romfs: &Romfs,
    table: &Table,
    new_game: &NewGame,
    entrances: &Entrances,
    seed: u64,
    area_name: impl Fn(&str) -> String,
) -> Result<Vec<Hint>> {
    let shuffle = Shuffle::laid(new_game, entrances);
    if new_game.entrance_hints == 0 || !shuffle.any() {
        return Ok(vec![]);
    }
    let arrivals = Arrivals::read(romfs)?;
    let ways = hintable(table, entrances, &shuffle, &arrivals, area_name)?;
    Ok(pick(&ways, new_game.entrance_hints, seed))
}

/// The ways of this seed a hint can tell of: moved to another area, between
/// areas both ages agree on, and the only way named by its two areas.
/// `area_name` is an area's name as hints print it.
fn hintable(
    table: &Table,
    entrances: &Entrances,
    shuffle: &Shuffle,
    arrivals: &Arrivals,
    area_name: impl Fn(&str) -> String,
) -> Result<Vec<Way>> {
    let named = named(table, arrivals, shuffle.water_apart);
    let printed = |n: &Named| (area_name(&n.from), area_name(&n.vanilla));
    let mut uses: BTreeMap<(String, String), usize> = BTreeMap::new();
    for n in named.iter().filter_map(|(_, n)| n.as_ref()) {
        *uses.entry(printed(n)).or_default() += 1;
    }
    let mut out = Vec::new();
    for (i, ends) in named {
        let Some(ends) = ends.filter(|n| uses[&printed(n)] == 1) else {
            continue;
        };
        let exit = table.exit(i);
        let target = entrances.target(&exit.id);
        if target == exit.id {
            continue;
        }
        let target = table.exit(table.index(target).context("a target not in the table")?);
        let Some(to) = lands(target, arrivals, |t, era| t.lands_at(era, era)) else {
            continue;
        };
        // Moved to another door of the same area: the line would read as
        // though nothing moved.
        if area_name(&to) == area_name(&ends.vanilla) {
            continue;
        }
        let row = |i: usize| table.exit(i).row().to_owned();
        out.push(Way {
            exit: exit.row().to_owned(),
            target: target.row().to_owned(),
            back: (target.pair.zip(exit.pair))
                .filter(|_| !shuffle.decoupled)
                .map(|(back, to)| (row(back), row(to))),
            from: ends.from,
            vanilla: ends.vanilla,
            to,
        });
    }
    Ok(out)
}

/// Up to `count` of `ways`, drawn by `seed`: never one a drawn hint already
/// tells of as its way back. Fewer ways than `count` give as many as there
/// are.
pub fn pick(ways: &[Way], count: usize, seed: u64) -> Vec<Hint> {
    let mut left: Vec<&Way> = ways.iter().collect();
    Rng::new(seed ^ DRAW).shuffle(&mut left);
    let mut told = BTreeSet::new();
    (left.into_iter())
        .filter(|w| {
            let new = told.insert(w.exit.as_str());
            told.extend(w.back.as_ref().map(|(back, _)| back.as_str()));
            new
        })
        .take(count)
        .map(|w| Hint {
            kind: Kind::Door,
            place: Place::Way(w.clone()),
            item: None,
            hash: None,
        })
        .collect()
}

/// A way's line, for the archive `rel`: a sentence in English over two
/// pages, the three areas alone otherwise. Each area is its key and its
/// name.
pub fn line(rel: &str, from: (&str, &str), vanilla: (&str, &str), to: (&str, &str)) -> String {
    match text::is_english(rel) {
        true => format!(
            "They say the way from {}\n{}\n\nnow leads {}.",
            subject(rel, from.0, from.1),
            toward(vanilla),
            toward(to)
        ),
        false => format!("{}\n{}:\n\n{}", from.1, vanilla.1, to.1),
    }
}

/// `to the Lost Woods`, or `into Jabu-Jabu's Belly` for an area whose name
/// says "Inside" already.
fn toward((label, name): (&str, &str)) -> String {
    phrase(label, name, "to", "into")
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::area;
    use crate::names::{AREAS, Names};
    use crate::settings::DungeonEntrances;

    /// A way `exit` told with no way back, out of `from`.
    pub(in crate::hints) fn way(exit: &str, from: &str) -> Way {
        Way {
            exit: exit.into(),
            target: "fake-target".into(),
            back: None,
            from: from.into(),
            vanilla: "FakeVanilla".into(),
            to: "FakeTo".into(),
        }
    }

    fn exits(hints: &[Hint]) -> Vec<&str> {
        (hints.iter())
            .map(|h| match &h.place {
                Place::Way(w) => w.exit.as_str(),
                place => panic!("{place:?} is no way"),
            })
            .collect()
    }

    /// A rolled layout of every shuffled way, with its table and names.
    fn rolled(shuffle: Shuffle, seed: u64) -> Option<(Table, Entrances, Arrivals, Names)> {
        let romfs = dev_dump()?;
        let table = Table::read(&romfs).unwrap();
        let rolled = Entrances::roll(&table, shuffle, &[], &mut Rng::new(seed)).unwrap();
        let arrivals = Arrivals::read(&romfs).unwrap();
        Some((table, rolled, arrivals, Names::load(&romfs, []).unwrap()))
    }

    const BOTH: Shuffle = Shuffle {
        dungeons: DungeonEntrances::OnGanon,
        overworld: true,
        mixed: false,
        decoupled: false,
        spawns: false,
        bosses: false,
        interiors: false,
        grottos: false,
        songs: false,
        owls: false,
        water_apart: false,
    };

    #[test]
    fn the_draw_follows_the_seed_and_stops_at_the_count() {
        let ways: Vec<Way> = (0..8).map(|i| way(&format!("fake-{i}"), "A")).collect();
        let drawn = pick(&ways, 3, 7);
        assert_eq!(drawn.len(), 3);
        assert_eq!(drawn, pick(&ways, 3, 7));
        assert!((8..20).any(|seed| pick(&ways, 3, seed) != drawn));
        assert!(
            (drawn.iter()).all(|h| h.kind == Kind::Door && h.item.is_none() && h.hash.is_none())
        );
        assert_eq!(pick(&ways, 10, 7).len(), 8, "as many as there are");
        assert!(pick(&ways, 0, 7).is_empty());
    }

    #[test]
    fn no_way_is_told_with_none_asked_for_or_none_shuffled() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let told = |count: usize, dungeons: DungeonEntrances| {
            let game = NewGame {
                entrance_hints: count,
                dungeon_entrances: dungeons,
                ..NewGame::default()
            };
            let rng = &mut Rng::new(7);
            let rolled = Entrances::roll(&table, Shuffle::of(&game), &[], rng).unwrap();
            let names = |id: &str| id.to_owned();
            let hints = drawn(&romfs, &table, &game, &rolled, 7, names);
            hints.unwrap().len()
        };
        assert_eq!(told(2, DungeonEntrances::On), 2);
        assert_eq!(told(0, DungeonEntrances::On), 0);
        assert_eq!(told(2, DungeonEntrances::Off), 0);
    }

    #[test]
    fn a_coupled_pair_is_hinted_once() {
        let there = Way {
            back: Some(("fake-back".into(), "fake-there".into())),
            ..way("fake-there", "A")
        };
        let back = Way {
            back: Some(("fake-there".into(), "fake-back".into())),
            ..way("fake-back", "B")
        };
        for seed in 0..10 {
            assert_eq!(pick(&[there.clone(), back.clone()], 5, seed).len(), 1);
        }
    }

    #[test]
    fn a_decoupled_exit_each_direction_alone() {
        let ways = [way("fake-there", "A"), way("fake-back", "B")];
        let drawn = pick(&ways, 5, 7);
        let mut exits = exits(&drawn);
        exits.sort();
        assert_eq!(exits, ["fake-back", "fake-there"]);
        let decoupled = Shuffle {
            decoupled: true,
            ..BOTH
        };
        let Some((table, rolled, arrivals, names)) = rolled(decoupled, 3) else {
            return;
        };
        let ways = hintable(&table, &rolled, &decoupled, &arrivals, |a| names.area(a)).unwrap();
        assert!(!ways.is_empty() && ways.iter().all(|w| w.back.is_none()));
    }

    #[test]
    fn a_hinted_exit_is_shuffled_and_never_fixed() {
        let Some((table, rolled, arrivals, names)) = rolled(BOTH, 3) else {
            return;
        };
        let ways = hintable(&table, &rolled, &BOTH, &arrivals, |a| names.area(a)).unwrap();
        assert!(ways.len() > 30, "{}", ways.len());
        let shuffled = BOTH.shuffled(&table).unwrap();
        for w in &ways {
            let i = (shuffled.iter().copied())
                .find(|&i| table.exit(i).row() == w.exit)
                .unwrap_or_else(|| panic!("{} isn't shuffled", w.exit));
            let exit = table.exit(i);
            assert!(!matches!(
                exit.kind,
                ExitKind::Fixed | ExitKind::Dungeon(Role::OutOf(_))
            ));
            let target = table.exit(table.index(rolled.target(&exit.id)).unwrap());
            assert_eq!(target.row(), w.target);
            assert_ne!(w.exit, w.target);
            assert!(w.back.is_some(), "{} has a way back", w.exit);
        }
        // Nothing moved, nothing to tell.
        let still = Entrances::default();
        let none = hintable(&table, &still, &BOTH, &arrivals, |a| names.area(a)).unwrap();
        assert_eq!(none, []);
    }

    #[test]
    fn a_door_end_is_named_by_the_pause_map_area() {
        let Some(romfs) = dev_dump() else { return };
        let table = Table::read(&romfs).unwrap();
        let arrivals = Arrivals::read(&romfs).unwrap();
        assert_eq!(super::named(&table, &arrivals, true).len(), 60);
        let named = named(&table, &arrivals, false);
        assert_eq!(named.len(), 58);
        let of = |row: &str| {
            (named.iter())
                .find(|(i, _)| table.exit(*i).row() == row)
                .and_then(|(_, n)| n.clone())
                .unwrap_or_else(|| panic!("{row} has no areas"))
        };
        // Both stand in Hyrule Field's folder, at Lake Hylia.
        let temple = of("water-temple");
        assert_eq!(temple.from, "LakeHylia");
        assert_eq!(temple.vanilla, *area::WATER_TEMPLE.get());
        let domain = of("hyrule-field>zora-domain");
        assert_eq!(domain.from, "LakeHylia");
    }

    #[test]
    fn two_exits_with_one_name_pair_are_never_hinted() {
        let river = |w: &Way| w.from == "HyruleField" && w.vanilla == "ZoraRiver";
        let apart = Shuffle {
            water_apart: true,
            ..BOTH
        };
        // The river's water is its land's way in, or a second one by its name
        // in a layout that keeps it apart.
        for (shuffle, rivers) in [(BOTH, 1), (apart, 0)] {
            let Some((table, rolled, arrivals, names)) = rolled(shuffle, 3) else {
                return;
            };
            let hintable = |area_name: &dyn Fn(&str) -> String| {
                hintable(&table, &rolled, &shuffle, &arrivals, area_name).unwrap()
            };
            let ways = hintable(&|a| names.area(a));
            let pairs: BTreeSet<_> = ways.iter().map(|w| (&w.from, &w.vanilla)).collect();
            assert_eq!(pairs.len(), ways.len());
            assert_eq!(ways.iter().filter(|w| river(w)).count(), rivers);
            // One name for every area leaves nothing to tell two ways apart.
            assert_eq!(hintable(&|_| "Fake".into()), []);
        }
    }

    #[test]
    fn a_way_landing_in_its_own_area_is_never_hinted() {
        for seed in 0..20 {
            let Some((table, rolled, arrivals, names)) = rolled(BOTH, seed) else {
                return;
            };
            let ways = hintable(&table, &rolled, &BOTH, &arrivals, |a| names.area(a)).unwrap();
            for w in ways {
                assert_ne!(names.area(&w.to), names.area(&w.vanilla), "{w:?}");
            }
        }
    }

    #[test]
    fn a_door_with_different_landings_by_age_is_never_hinted() {
        for seed in 0..4 {
            let Some((table, rolled, arrivals, names)) = rolled(BOTH, seed) else {
                return;
            };
            let ways = hintable(&table, &rolled, &BOTH, &arrivals, |a| names.area(a)).unwrap();
            let split = |e: &Exit| lands(e, &arrivals, |t, era| t.lands_at(era, era)).is_none();
            let split: BTreeSet<&str> = (table.exits().iter())
                .filter(|e| split(e))
                .map(Exit::row)
                .collect();
            assert!(!split.is_empty());
            assert!(!ways.iter().any(|w| split.contains(w.target.as_str())));
            // The castle grounds are the child's, Ganon's Castle the adult's.
            let castle = ["castle-grounds>market", "market>castle-grounds"];
            assert!(!ways.iter().any(|w| castle.contains(&w.exit.as_str())));
        }
    }

    #[test]
    fn a_door_line_reads_as_a_sentence() {
        // "the Fire Temple" goes by the game's name for it.
        if dev_dump().is_none() {
            return;
        }
        let said = |to| {
            line(
                "Mals/USen.Product.110.sarc.zs",
                ("FakeHill", "Fake Hill"),
                (area::FIRE_TEMPLE.get(), "Fire Temple"),
                to,
            )
        };
        assert_eq!(
            said(("FakeLake", "Fake Lake")),
            "They say the way from Fake Hill\nto the Fire Temple\n\nnow leads to Fake Lake."
        );
        assert!(said(("FakeFish", "Inside Fake Fish")).ends_with("now leads into Fake Fish."));
        let out = line(
            "Mals/USen.Product.110.sarc.zs",
            ("FakeFish", "Inside Fake Fish"),
            ("FakeHill", "Fake Hill"),
            ("FakeLake", "Fake Lake"),
        );
        assert!(out.starts_with("They say the way from inside Fake Fish\n"));
    }

    #[test]
    fn every_door_line_fits_a_page_in_every_language() {
        let Some(romfs) = dev_dump() else { return };
        let table = Table::read(&romfs).unwrap();
        let named = named(&table, &Arrivals::read(&romfs).unwrap(), false);
        let ends: Vec<Named> = named.into_iter().filter_map(|(_, n)| n).collect();
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let sarc = roead::sarc::Sarc::new(&data).unwrap();
            let areas = ounce_formats::messages(sarc.get_data(AREAS).unwrap()).unwrap();
            let name = |a: &str| super::super::word(&areas, a).unwrap_or_else(|| a.to_owned());
            for n in &ends {
                for to in &ends {
                    let [from, vanilla, to_name] =
                        [&n.from, &n.vanilla, &to.vanilla].map(|a| name(a));
                    let said = line(
                        &rel,
                        (&n.from, &from),
                        (&n.vanilla, &vanilla),
                        (&to.vanilla, &to_name),
                    );
                    let pages: Vec<&str> = said.split("\n\n").collect();
                    assert_eq!(pages.len(), 2, "{said}");
                    for page in pages {
                        assert!(page.lines().count() <= super::super::PER_PAGE, "{said}");
                        for l in page.lines() {
                            let wide = l.chars().count();
                            assert!(wide <= super::super::WIDEST, "{rel}: {l} is {wide} wide");
                        }
                    }
                }
            }
        }
    }
}
