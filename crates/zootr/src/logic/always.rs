//! The always list (leak net spec): every check logic reaches holding
//! nothing, from every way into its dungeon or area, with the Randomizer
//! favorite and every ability shuffle on ([`super::nothing`]). Written to
//! [`FILE`] in the logic data folder, one line per check, so a PR that
//! makes a check always, or takes one away, shows it in its diff. The
//! ledger's `always` reads the same reach.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use ounce_formats::Romfs;

use super::World;
use super::nothing::{self, Bare};
use super::scope::{self, Scope};
use crate::rules::{Book, Have};
use crate::world::Era;

/// The list, in the logic data folder.
pub const FILE: &str = "always.tsv";

/// A check reached holding nothing.
#[derive(Debug, PartialEq)]
pub struct Row {
    /// Its place's folder under `areas/`, or the area's name where no
    /// folder holds its maps yet.
    pub area: String,
    pub check: String,
    pub hash: u64,
    pub eras: BTreeSet<Era>,
    /// Each room and part it's reached in, as room files write them.
    pub parts: BTreeSet<String>,
}

/// The locations of `world` reached from `from` among the places `inside`
/// keeps, holding `have`, by index.
fn reached(
    world: &World,
    from: &[usize],
    inside: &dyn Fn(usize) -> bool,
    have: &Have,
) -> Vec<usize> {
    let play = world.play_in(from, inside, &|_| true, have, &HashMap::new());
    (play.first.iter().enumerate())
        .filter(|(_, first)| first.is_some())
        .map(|(i, _)| i)
        .collect()
}

/// Every check reached holding nothing, sorted by area, then name.
pub fn rows(romfs: &Romfs, book: &Book) -> Result<Vec<Row>> {
    let bare = Bare::build(romfs, book)?;
    let world = &bare.world;
    let folders = nothing::folders(book);
    let mut by_hash: BTreeMap<u64, Row> = BTreeMap::new();
    for id in bare.ids() {
        let area = folders.get(&id).unwrap_or(&id);
        let scope = Scope::new(world, book, &bare.ctx, scope::dungeon(&id), &id)?;
        for era in Era::BOTH {
            let Some(have) = bare.at(&scope, era) else {
                continue;
            };
            let inside = |i| scope.inside(i, era);
            for i in reached(world, &scope.from[era as usize], &inside, &have) {
                let l = &world.locations[i];
                if !scope.kept[l.place] {
                    continue;
                }
                let row = by_hash.entry(l.hash).or_insert_with(|| Row {
                    area: area.clone(),
                    check: (scope.checks.get(&l.hash).filter(|n| !n.is_empty()))
                        .map(String::as_str)
                        .or_else(|| Book::name(l.hash))
                        .map_or_else(|| l.hash.to_string(), str::to_owned),
                    hash: l.hash,
                    eras: BTreeSet::new(),
                    parts: BTreeSet::new(),
                });
                row.eras.insert(world.places[l.place].1);
                row.parts.insert(bare.part(l.place, l.hash));
            }
        }
    }
    let mut rows: Vec<Row> = by_hash.into_values().collect();
    rows.sort_by(|a, b| (&a.area, &a.check, a.hash).cmp(&(&b.area, &b.check, b.hash)));
    Ok(rows)
}

/// The eras each check is reached at holding nothing, by hash.
pub fn eras(rows: &[Row]) -> HashMap<u64, &BTreeSet<Era>> {
    rows.iter().map(|r| (r.hash, &r.eras)).collect()
}

/// `rows` as [`FILE`] holds them: a header, then area, check, the ages and
/// the parts, tab apart.
pub fn text(rows: &[Row]) -> String {
    let mut out = "area\tcheck\tages\tpart\n".to_owned();
    for r in rows {
        let eras: Vec<String> = r.eras.iter().map(Era::to_string).collect();
        let parts: Vec<&str> = r.parts.iter().map(String::as_str).collect();
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            r.area,
            r.check,
            eras.join(","),
            parts.join(",")
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::{Edge, Location};
    use super::*;
    use crate::rules::Need;

    /// A vale with a chest that needs nothing and one past a rock.
    fn vale() -> World {
        let place = |name: &str| (name.to_owned(), Era::Child);
        let at = |hash, need| Location {
            hash,
            place: 1,
            need,
        };
        let rock = Need::Items {
            actors: vec!["Item_FakeHammer".into()],
            count: 1,
        };
        World {
            places: vec![place("FakeVale_Child"), place("FakeVale_Child#02")],
            edges: vec![Edge {
                from: Some(0),
                to: 1,
                need: Need::Always,
                words: None,
            }],
            vias: vec![],
            moved: Default::default(),
            starts: Default::default(),
            locations: vec![at(1, Need::Always), at(2, rock)],
            sources: vec![],
            obstacles: BTreeMap::new(),
            goal: vec![],
            start: 0,
        }
    }

    #[test]
    fn a_check_with_no_need_lands_in_the_list() {
        let world = vale();
        let got = reached(&world, &[0], &|_| true, &Have::default());
        assert_eq!(got, [0], "the chest, not the one past the rock");
        let row = Row {
            area: "fake-vale".into(),
            check: "Fake Chest".into(),
            hash: 1,
            eras: BTreeSet::from([Era::Child, Era::Adult]),
            parts: BTreeSet::from(["2".into(), "3b".into()]),
        };
        assert_eq!(
            text(&[row]),
            "area\tcheck\tages\tpart\nfake-vale\tFake Chest\tchild,adult\t2,3b\n"
        );
    }

    /// Fails when the committed list isn't what logic reaches now. Rewrite
    /// it with `ZOOTR_ALWAYS=update`.
    #[test]
    fn the_always_list_is_fresh() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let fresh = text(&rows(&romfs, &Book::load().unwrap()).unwrap());
        let path = Path::new(crate::rules::LOGIC_DIR).join(FILE);
        if std::env::var("ZOOTR_ALWAYS").as_deref() == Ok("update") {
            std::fs::write(&path, &fresh).unwrap();
        }
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        let lines = |t: &str| t.lines().map(str::to_owned).collect::<BTreeSet<_>>();
        let (old, new) = (lines(&committed), lines(&fresh));
        let gone: Vec<&String> = old.difference(&new).collect();
        let came: Vec<&String> = new.difference(&old).collect();
        assert!(
            committed == fresh,
            "{FILE} is stale: {} lines gone, {} new\n- {}\n+ {}\n\
             Rewrite it: ZOOTR_ALWAYS=update cargo test -p zootr --lib -- logic::always",
            gone.len(),
            came.len(),
            (gone.iter().map(|s| s.as_str()).collect::<Vec<_>>()).join("\n- "),
            (came.iter().map(|s| s.as_str()).collect::<Vec<_>>()).join("\n+ "),
        );
    }
}
